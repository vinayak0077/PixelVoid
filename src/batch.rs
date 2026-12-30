use super::*;
use iced::widget::column;
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
};
const LIMIT: usize = 256;
const PAGE: usize = 16;
#[derive(Debug, Clone)]
pub enum Action {
    Open,
    Add,
    Files,
    All,
    Done,
    Back,
    Start,
    Stop,
    Search(String),
    Filter(usize),
    RetryFailures,
    Page(usize),
    Drain,
    Limit(usize),
    Move(usize, bool),
    Remove(usize),
    Retry(usize),
    Clear,
    Cancel(usize),
}
#[derive(Clone)]
struct Recipe {
    id: u64,
    options: Options,
    clip: Option<(f64, f64)>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Waiting,
    Running,
    Saved,
    Failed,
    Interrupted,
}
use State::*;
struct Job {
    path: PathBuf,
    recipe: Recipe,
    state: State,
    note: String,
    dest: PathBuf,
    progress: f32,
    pace: export_ui::Pace,
    stats: String,
    rx: Option<Receiver<Event>>,
    stop: Stop,
}
impl Job {
    fn new(path: PathBuf, recipe: Recipe) -> Self {
        Self {
            path,
            recipe,
            state: Waiting,
            note: String::new(),
            dest: PathBuf::new(),
            progress: 0.,
            pace: Default::default(),
            stats: String::new(),
            rx: None,
            stop: Default::default(),
        }
    }
}
#[derive(Default)]
pub struct Queue {
    pub open: bool,
    pub picking: bool,
    pub closing: bool,
    root: PathBuf,
    lock: Option<File>,
    jobs: Vec<Job>,
    current: Option<Recipe>,
    limit: usize,
    running: bool,
    page: usize,
    query: String,
    filter: usize,
    notice: String,
}
fn profile_path(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("batch-{id}-Profile-1.pvoid"))
}
fn clean(s: &str) -> String {
    s.replace(['\r', '\n', '\t'], " ")
}
fn save_path(p: &Path) -> Result<&str, String> {
    let s = p.to_str().ok_or("Use Unicode paths for batches")?;
    if s.contains(['\r', '\n', '\t']) {
        return Err("Invalid path".into());
    }
    Ok(s)
}
fn clock_id() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}
impl Queue {
    #[cfg(windows)]
    pub(crate) fn accepts_files(&self) -> bool {
        self.current.is_some()
    }
    #[cfg(windows)]
    pub(crate) fn keyboard_summary(&self) -> String {
        let count = |s| self.jobs.iter().filter(|j| j.state == s).count();
        format!(
            "Batch. {} waiting, {} active, {} saved, {} failed, {} interrupted. {}",
            count(Waiting),
            count(Running),
            count(Saved),
            count(Failed),
            count(Interrupted),
            self.notice
        )
    }

    fn matching(&self) -> Vec<usize> {
        let needle = self.query.trim().to_lowercase();
        self.jobs
            .iter()
            .enumerate()
            .filter_map(|(i, j)| {
                let visible = match self.filter {
                    1 => j.state == Waiting,
                    2 => j.state == Running,
                    3 => matches!(j.state, Failed | Interrupted),
                    4 => j.state == Saved,
                    _ => true,
                };
                (visible
                    && (needle.is_empty()
                        || j.path.to_string_lossy().to_lowercase().contains(&needle)))
                .then_some(i)
            })
            .collect()
    }
    fn retry_failures(&mut self) -> usize {
        if self.busy() || self.running {
            return 0;
        }
        let mut count = 0;
        for i in self.matching() {
            let j = &mut self.jobs[i];
            if j.state == Failed && !j.stop.load(Ordering::Relaxed) {
                j.state = Waiting;
                j.progress = 0.;
                j.note.clear();
                j.dest.clear();
                count += 1;
            }
        }
        if count > 0 {
            self.filter = 1;
            self.page = 0;
        }
        count
    }

    pub fn busy(&self) -> bool {
        self.jobs.iter().any(|j| j.rx.is_some())
    }
    fn init(&mut self) -> Result<(), String> {
        if self.lock.is_some() {
            return Ok(());
        }
        if self.root.as_os_str().is_empty() {
            self.root = PathBuf::from(
                std::env::var_os("LOCALAPPDATA")
                    .or_else(|| std::env::var_os("HOME"))
                    .ok_or("No local data directory")?,
            )
            .join("PixelVoid")
            .join("Queue");
        }
        fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join("session.lock"))
            .map_err(|e| e.to_string())?;
        lock.try_lock()
            .map_err(|_| "Queue is open in another PixelVoid window")?;
        self.limit = 1;
        let p = self.root.join("queue.pvq");
        if p.try_exists().map_err(|e| e.to_string())? {
            if p.metadata().map_err(|e| e.to_string())?.len() > 64 * 1024 * 1024 {
                return Err("Queue file too large".into());
            }
            let text = fs::read_to_string(p).map_err(|e| e.to_string())?;
            let (limit, jobs) =
                Self::parse(&text).ok_or("Damaged queue. The saved file was left untouched.")?;
            self.jobs = jobs;
            self.limit = limit;
        }
        self.lock = Some(lock);
        Ok(())
    }
    fn parse(text: &str) -> Option<(usize, Vec<Job>)> {
        let mut lines = text.lines();
        let mut h = lines.next()?.split_whitespace();
        if h.next()? != "PVQ1" {
            return None;
        }
        let limit = h.next()?.parse().ok()?;
        let count: usize = h.next()?.parse().ok()?;
        if !(1..=3).contains(&limit) || count > LIMIT {
            return None;
        }
        let mut jobs = vec![];
        for line in lines {
            let parts: Vec<_> = line.split('\t').collect();
            let [fields, path, folder, dest, note] = parts.as_slice() else {
                return None;
            };
            let n: Vec<u64> = fields
                .split_whitespace()
                .map(str::parse)
                .collect::<Result<_, _>>()
                .ok()?;
            let &[id, state, long, fps, codec, device, crf, rate, audio, metadata, a, b] =
                n.as_slice()
            else {
                return None;
            };
            if codec > 3
                || (codec == 3 && (device != 0 || rate != 0))
                || device > 3
                || crf > 51
                || rate > 100000
                || audio > 2
                || metadata > 1
                || fps > 60
                || long > 16384
                || !Path::new(path).is_absolute()
                || !Path::new(folder).is_absolute()
            {
                return None;
            }
            let clip = if b == 0 {
                None
            } else {
                if a >= b || b > u32::MAX as u64 {
                    return None;
                }
                Some((a as f64 / 1000., b as f64 / 1000.))
            };
            let options = Options {
                folder: folder.to_string(),
                name: String::new(),
                long: long as _,
                fps: fps as _,
                codec: codec as _,
                device: device as _,
                crf: crf as _,
                bitrate: (rate > 0).then_some(rate as _),
                audio: audio as _,
                metadata: metadata == 1,
            };
            let mut j = Job::new(PathBuf::from(path), Recipe { id, options, clip });
            j.dest = PathBuf::from(dest);
            j.note = note.to_string();
            j.state = match state {
                0 => Waiting,
                1 | 4 => Interrupted,
                2 => Saved,
                3 if note.to_ascii_lowercase().contains("cancelled") => Interrupted,
                3 => Failed,
                _ => return None,
            };
            if j.state == Interrupted {
                j.note = if j.dest.exists() {
                    format!(
                        "Check existing output before retrying • {}",
                        j.dest.display()
                    )
                } else {
                    "Interrupted • Retry restarts this file".into()
                }
            }
            jobs.push(j);
        }
        (count == jobs.len()).then_some((limit, jobs))
    }
    fn persist(&self) -> Result<(), String> {
        let mut text = format!("PVQ1 {} {}\n", self.limit, self.jobs.len());
        for j in &self.jobs {
            let o = &j.recipe.options;
            let (a, b) = j.recipe.clip.unwrap_or_default();
            let state = match j.state {
                Waiting => 0,
                Running => 1,
                Saved => 2,
                Failed => 3,
                Interrupted => 4,
            };
            text += &format!(
                "{} {state} {} {} {} {} {} {} {} {} {} {}\t{}\t{}\t{}\t{}\n",
                j.recipe.id,
                o.long,
                o.fps,
                o.codec,
                o.device,
                o.crf,
                o.bitrate.unwrap_or(0),
                o.audio,
                o.metadata as u8,
                (a * 1000.).round() as u32,
                (b * 1000.).round() as u32,
                save_path(&j.path)?,
                save_path(Path::new(&o.folder))?,
                save_path(&j.dest)?,
                clean(&j.note)
            );
        }
        let tmp = self.root.join(format!("{}.tmp", clock_id()));
        let write = || -> std::io::Result<()> {
            let mut f = File::create_new(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, self.root.join("queue.pvq"))
        };
        write().map_err(|e| {
            let _ = fs::remove_file(tmp);
            format!("Cannot save queue • {e}")
        })
    }
    fn checkpoint(&mut self) -> bool {
        if let Err(e) = self.persist() {
            self.running = false;
            self.notice = e;
            return false;
        }
        true
    }
    fn prune(&self, id: u64) {
        if self.current.as_ref().is_none_or(|r| r.id != id)
            && !self.jobs.iter().any(|j| j.recipe.id == id)
        {
            let _ = fs::remove_file(profile_path(&self.root, id));
        }
    }
    fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        let Some(recipe) = self.current.clone() else {
            self.notice = "Choose Add to queue in Export settings to add a profile.".into();
            return;
        };
        let before = self.jobs.len();
        for path in paths {
            if self.jobs.len() >= LIMIT {
                break;
            }
            if profile::is_profile(&path)
                || !browser::visible(&path, false, 0, "")
                || !path.is_file()
            {
                continue;
            }
            let Ok(p) = std::path::absolute(path) else {
                continue;
            };
            if save_path(&p).is_err() || self.jobs.iter().any(|j| j.path == p && j.state != Saved) {
                continue;
            }
            self.jobs.push(Job::new(p, recipe.clone()))
        }
        if self.jobs.len() > before {
            self.page = (self.jobs.len() - 1) / PAGE
        }
        self.notice = format!(
            "Added {}   /   {} of {LIMIT} slots",
            self.jobs.len() - before,
            self.jobs.len()
        );
        if !self.checkpoint() {
            self.jobs.truncate(before)
        }
    }
    fn launch(&mut self, i: usize) -> Result<(), String> {
        let j = &self.jobs[i];
        let mut opt = j.recipe.options.clone();
        let path = j.path.clone();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let ext = if browser::visible(&path, false, 1, "") {
            "mp4"
        } else {
            "png"
        };
        let mut chosen = None;
        for n in 1..=9999 {
            let name = format!("{stem}-PixelVoid-{n}");
            let dest = Path::new(&opt.folder).join(format!("{name}.{ext}"));
            if !self.jobs.iter().any(|v| {
                v.rx.is_some()
                    && v.dest
                        .to_string_lossy()
                        .eq_ignore_ascii_case(&dest.to_string_lossy())
            }) && !dest.try_exists().map_err(|e| e.to_string())?
            {
                chosen = Some((name, dest));
                break;
            }
        }
        let (name, dest) = chosen.ok_or("No unused output filename")?;
        opt.name = name;
        let clip = j.recipe.clip;
        let profile = profile_path(&self.root, j.recipe.id);
        let j = &mut self.jobs[i];
        j.dest = dest;
        j.state = Running;
        j.note.clear();
        j.progress = 0.;
        j.pace = Default::default();
        j.stats.clear();
        if let Err(e) = self.persist() {
            self.running = false;
            return Err(e);
        }
        let j = &mut self.jobs[i];
        let (tx, rx) = sync_channel(4);
        j.rx = Some(rx);
        j.stop = Default::default();
        let stop = j.stop.clone();
        std::thread::spawn(move || {
            let result =
                process(path, profile, opt, clip, tx.clone(), stop).unwrap_or_else(Event::Error);
            let _ = tx.send(result);
        });
        Ok(())
    }
    fn tick(&mut self) {
        let mut changed = false;
        for j in &mut self.jobs {
            let Some(rx) = &j.rx else { continue };
            let event = match rx.try_recv() {
                Ok(e) => e,
                Err(std::sync::mpsc::TryRecvError::Empty) => continue,
                Err(_) => Event::Error("Worker stopped".into()),
            };
            match event {
                Event::Progress(p, _, elapsed, duration) => {
                    j.stats = j.pace.update(p, elapsed, duration);
                    j.progress = p;
                    continue;
                }
                Event::Saved(p) => {
                    j.state = Saved;
                    j.dest = p;
                    j.progress = 1.;
                    j.note.clear()
                }
                Event::Error(e) => {
                    j.state = if j.stop.load(Ordering::Relaxed) {
                        Interrupted
                    } else {
                        Failed
                    };
                    j.note = e
                }
                _ => continue,
            }
            j.rx = None;
            changed = true;
        }
        if changed {
            self.checkpoint();
        }
        while self.running && self.jobs.iter().filter(|j| j.rx.is_some()).count() < self.limit {
            let Some(i) = self.jobs.iter().position(|j| j.state == Waiting) else {
                if !self.busy() {
                    self.running = false;
                    self.notice = "Queue finished".into()
                }
                break;
            };
            if let Err(e) = self.launch(i) {
                self.jobs[i].state = Failed;
                self.jobs[i].note = e;
                self.checkpoint();
            }
        }
    }
    pub fn stop(&mut self) {
        self.running = false;
        for j in self.jobs.iter().filter(|j| j.rx.is_some()) {
            j.stop.store(true, Ordering::Relaxed)
        }
        self.notice = "Queue stopped. Retry cancelled files to run them again.".into();
    }
}
fn process(
    path: PathBuf,
    profile: PathBuf,
    opt: Options,
    clip: Option<(f64, f64)>,
    tx: Tx,
    stop: Stop,
) -> Result<Event, String> {
    if !path.is_file() {
        return Err("Source unavailable".into());
    }
    let Event::Loaded(m, _) = media::load(path)? else {
        return Err("Cannot open input".into());
    };
    if stop.load(Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    let Event::Profile(s) = profile::load(&m, &profile)? else {
        return Err("Profile unavailable".into());
    };
    let r = &s.regions[s.active];
    let t = r.treatment.unwrap();
    let base = Fix {
        area: area(r.bounds, &m),
        motion: r.motion.clone(),
        opacity: t.opacity,
        white: t.white,
        fill: t.fill,
        rgb: t.rgb,
        mask: None,
    };
    let plan = Plan {
        base,
        regions: s.regions,
        feather: t.feather as u32,
        compare: false,
    };
    ai::export(clip, m, plan, opt, tx, stop, Default::default())
}

impl App {
    fn attach_recipe(&mut self) -> Result<(), String> {
        let mut m = self.m.clone().ok_or("Open media first")?;
        let mut options = self.out.options.clone();
        let folder = if options.folder.trim().is_empty() {
            m.path.parent().ok_or("No source folder")?.to_owned()
        } else {
            PathBuf::from(options.folder.trim().trim_matches('"'))
        };
        if !folder.is_dir() {
            return Err("Choose an existing output folder".into());
        }
        options.folder =
            save_path(&std::path::absolute(folder).map_err(|e| e.to_string())?)?.to_owned();
        options.name.clear();
        let mut s = self.ed.hist.now.clone();
        if let Some(mask) = &self.mask {
            s.regions[0].pixels = Some(mask.bitmap()?);
        }
        for r in &mut s.regions {
            r.treatment.get_or_insert(self.treatment());
        }
        let id = clock_id();
        m.path = self.batch.root.join(format!("batch-{id}.png"));
        let Event::Saved(p) = profile::save(&m, &s)? else {
            return Err("Cannot save profile".into());
        };
        if p != profile_path(&self.batch.root, id) {
            let _ = fs::remove_file(p);
            return Err("Profile conflict. Try again.".into());
        }
        self.batch.current = Some(Recipe {
            id,
            options,
            clip: self.range,
        });
        self.batch.add([self.m.as_ref().unwrap().path.clone()]);
        Ok(())
    }
    pub fn batch_action(&mut self, a: Action) {
        use Action::*;
        if matches!(a, Open | Add) {
            if let Err(e) = self.batch.init() {
                self.status = e;
                return;
            }
            if matches!(a, Add) {
                if let Err(e) = self.attach_recipe() {
                    self.status = e;
                    self.batch = Default::default();
                    return;
                }
                self.out.open = false;
            }
            self.cancel();
            self.batch.open = true;
            self.browse = false;
            return;
        }
        let q = &mut self.batch;
        match a {
            Files => {
                q.picking = true;
                self.browse = true;
                self.filter = 0;
                let dir = self
                    .m
                    .as_ref()
                    .and_then(|m| m.path.parent())
                    .unwrap_or(Path::new("."))
                    .to_owned();
                self.update(Msg::Open(dir));
                return;
            }
            Done => {
                self.browse = false;
                q.picking = false;
                self.gallery.reset();
                return;
            }
            All => {
                q.add(
                    self.gallery
                        .entries
                        .iter()
                        .filter(|p| !self.dirs.contains(*p))
                        .cloned(),
                );
                return;
            }
            Back => {
                if q.busy() {
                    return;
                }
                if !q.checkpoint() {
                    return;
                }
                if let Some(r) = q.current.take() {
                    q.prune(r.id)
                }
                *q = Default::default();
                self.status = "Ready".into();
                return;
            }
            Start => {
                q.running = true;
                q.notice.clear();
                q.tick();
                return;
            }
            Stop => {
                q.stop();
                return;
            }
            Cancel(i) => {
                if let Some(j) = q.jobs.get(i) {
                    j.stop.store(true, Ordering::Relaxed);
                }
                return;
            }
            Search(text) => {
                q.query = text;
                q.page = 0;
                return;
            }
            Filter(i) => {
                q.filter = i;
                q.page = 0;
                return;
            }
            RetryFailures => {
                let n = q.retry_failures();
                q.notice = format!("{n} failed jobs queued. Start queue runs all waiting jobs.");
            }
            Page(i) => {
                q.page = i;
                return;
            }
            Drain => {
                q.running = false;
                q.notice = "Finishing active jobs. Waiting jobs will stay queued.".into();
                return;
            }
            Limit(n) => q.limit = n.clamp(1, 3),
            Move(i, up) => {
                if q.jobs.get(i).is_none_or(|j| j.state != Waiting) {
                    return;
                }
                let other = if up {
                    (0..i).rev().find(|&k| q.jobs[k].state == Waiting)
                } else {
                    (i + 1..q.jobs.len()).find(|&k| q.jobs[k].state == Waiting)
                };
                if let Some(k) = other {
                    q.jobs.swap(i, k);
                    q.page = q.matching().iter().position(|&v| v == k).unwrap_or(0) / PAGE
                }
            }
            Retry(i) => {
                if let Some(j) = q
                    .jobs
                    .get_mut(i)
                    .filter(|j| matches!(j.state, Failed | Interrupted))
                {
                    j.state = Waiting;
                    j.progress = 0.;
                    j.note.clear();
                    j.dest.clear();
                }
            }
            Remove(i) => {
                if q.jobs.get(i).is_some_and(|j| j.rx.is_none()) {
                    let removed = q.jobs.remove(i);
                    if q.checkpoint() {
                        q.prune(removed.recipe.id)
                    } else {
                        q.jobs.insert(i, removed)
                    }
                }
                return;
            }
            Clear => {
                let old = std::mem::take(&mut q.jobs);
                let (saved, rest): (Vec<_>, _) = old.into_iter().partition(|j| j.state == Saved);
                q.jobs = rest;
                if q.checkpoint() {
                    for j in saved {
                        q.prune(j.recipe.id)
                    }
                } else {
                    q.jobs.extend(saved)
                }
                return;
            }
            _ => return,
        }
        q.checkpoint();
    }
    pub fn batch_tick(&mut self) {
        self.batch.tick()
    }
    pub fn batch_drop(&mut self, p: PathBuf) {
        self.batch.add([p])
    }
}
fn btn(label: &str, a: Action, on: bool) -> Element<'static, Msg> {
    action(label, Msg::Batch(a), on)
}
impl Queue {
    #[cfg(test)]
    pub fn example(&mut self) {
        self.open = true;
        self.limit = 2;
        let recipe = Recipe {
            id: 12345,
            options: Options {
                folder: r"C:\Videos\Restored".into(),
                ..Default::default()
            },
            clip: None,
        };
        self.current = Some(recipe.clone());
        for i in 0..20 {
            let mut j = Job::new(
                format!(r"C:\Videos\Footage_{i:02}.mp4").into(),
                recipe.clone(),
            );
            j.state = match i {
                0 => Saved,
                1 => Failed,
                2 | 3 => Running,
                _ => Waiting,
            };
            if i == 1 {
                j.note = "Choose a profile made at this resolution".into()
            }
            if i == 2 || i == 3 {
                j.progress = 0.31;
                let (_, rx) = sync_channel(1);
                j.rx = Some(rx)
            }
            self.jobs.push(j);
        }
        self.running = true;
    }
    pub fn pick_bar(&self) -> Element<'static, Msg> {
        row![
            btn("Add all matches", Action::All, false),
            hint(&format!("{} total", self.jobs.len())),
            horizontal_space(),
            btn("Done", Action::Done, true)
        ]
        .width(iced::Length::FillPortion(3))
        .spacing(6)
        .align_y(iced::Center)
        .into()
    }
    pub fn view(&self) -> Element<'static, Msg> {
        use Action::*;
        let n = self.jobs.len();
        let saved = self.jobs.iter().filter(|j| j.state == Saved).count();
        let failed = self
            .jobs
            .iter()
            .filter(|j| matches!(j.state, Failed | Interrupted))
            .count();
        let waiting = self.jobs.iter().filter(|j| j.state == Waiting).count();
        let progress = self
            .jobs
            .iter()
            .map(|j| match j.state {
                Saved | Failed | Interrupted => 1.,
                _ => j.progress,
            })
            .sum::<f32>()
            / n.max(1) as f32;
        let mut top = row![
            heading("Export queue", 20),
            horizontal_space(),
            hint("Files at once")
        ]
        .align_y(iced::Center)
        .spacing(5);
        for i in 1..=3 {
            top = top.push(btn(&i.to_string(), Limit(i), self.limit == i))
        }
        if self.current.is_some() {
            top = top.push(btn("Add files", Files, true))
        }
        if !self.busy() {
            top = top.push(btn("Back", Back, false))
        }
        let mut body = column![].spacing(8).padding(16).width(Fill);
        if let Some(r) = &self.current {
            body = body.push(hint(&format!(
                "Drop files here to apply the current profile. Numbered copies go to {}",
                r.options.folder
            )));
        } else {
            body = body.push(hint(
                "Open a file and select the watermark. Choose Export copy, then Add to queue.",
            ))
        }
        let visible = self.matching();
        let count = visible.len();
        let retry = visible
            .iter()
            .filter(|&&i| {
                self.jobs[i].state == Failed && !self.jobs[i].stop.load(Ordering::Relaxed)
            })
            .count();
        let mut filters = row![].spacing(4);
        for (i, label) in ["All jobs", "Waiting", "Running", "Needs attention", "Saved"]
            .iter()
            .enumerate()
        {
            filters = filters.push(btn(label, Filter(i), self.filter == i));
        }
        let mut search = row![
            hint("Search"),
            fields::field("File or folder name", &self.query)
                .on_input(|v| Msg::Batch(Search(v)))
                .padding(7)
                .size(14),
            hint(&format!("{count} of {n}"))
        ]
        .spacing(8)
        .align_y(iced::Center);
        if !self.query.is_empty() {
            search = search.push(btn("Clear", Search(String::new()), false));
        }
        if retry > 0 && !self.busy() && !self.running {
            search = search.push(btn(
                &format!("Requeue {retry} failed"),
                RetryFailures,
                false,
            ));
        }
        body = body.push(search).push(filters);
        if count == 0 && n > 0 {
            body = body.push(hint("No matches. Queue actions still apply to all jobs."));
        }
        let page = self.page.min(count.saturating_sub(1) / PAGE);
        let pages = count.div_ceil(PAGE);
        if pages > 1 {
            let mut nav = row![
                hint(&format!("Page {} of {}", page + 1, pages)),
                horizontal_space()
            ]
            .align_y(iced::Center)
            .spacing(5);
            if page > 0 {
                nav = nav.push(btn("Previous", Page(page - 1), false))
            }
            if page + 1 < pages {
                nav = nav.push(btn("Next", Page(page + 1), false))
            }
            body = body.push(nav);
        }
        for i in visible.into_iter().skip(page * PAGE).take(PAGE) {
            let j = &self.jobs[i];
            let mut controls = row![].align_y(iced::Center).spacing(3);
            let status = match j.state {
                Waiting => {
                    if self.query.trim().is_empty()
                        && self.jobs[..i].iter().any(|j| j.state == Waiting)
                    {
                        controls = controls.push(btn("Up", Move(i, true), false))
                    }
                    if self.query.trim().is_empty()
                        && self.jobs[i + 1..].iter().any(|j| j.state == Waiting)
                    {
                        controls = controls.push(btn("Down", Move(i, false), false))
                    }
                    "Waiting"
                }
                Running => {
                    controls = controls.push(btn("Cancel", Cancel(i), false));
                    "Running"
                }
                Saved => "Saved",
                Failed | Interrupted => {
                    controls = controls.push(btn("Retry", Retry(i), true));
                    if j.state == Failed {
                        "Failed"
                    } else {
                        "Review"
                    }
                }
            };
            if j.rx.is_none() {
                controls = controls.push(btn("Remove", Remove(i), false))
            }
            let o = &j.recipe.options;
            let format = if browser::visible(&j.path, false, 1, "") {
                ["H.264", "H.265", "AV1", "RGB lossless"][o.codec]
            } else {
                "PNG"
            };
            let detail = if !j.note.is_empty() {
                j.note.clone()
            } else if !j.dest.as_os_str().is_empty() {
                j.dest.display().to_string()
            } else {
                o.folder.clone()
            };
            let mut item = column![
                text(j.path.display().to_string()).size(14),
                hint(&format!(
                    "{format}   /   Profile {}   /   {detail}",
                    j.recipe.id % 1000000
                ))
            ]
            .spacing(4)
            .width(Fill);
            if j.state == Running {
                item = item.push(w::progress_bar(0.0..=1., j.progress).height(4));
                if !j.stats.is_empty() {
                    item = item.push(hint(&j.stats));
                }
            }
            body = body.push(rule()).push(
                row![
                    container(
                        text(if j.state == Running {
                            format!("{:.0}%", 100. * j.progress)
                        } else {
                            status.to_string()
                        })
                        .size(14)
                        .color(
                            if matches!(j.state, Failed | Interrupted) {
                                color!(0xef7979)
                            } else {
                                CYAN
                            }
                        )
                    )
                    .width(84),
                    item,
                    controls
                ]
                .spacing(10)
                .align_y(iced::Center),
            );
        }
        let mut bar=row![hint(&format!("{saved} saved   /   {failed} need attention   /   {waiting} waiting   /   {n} total")),horizontal_space()].align_y(iced::Center).spacing(6);
        if saved > 0 {
            bar = bar.push(btn("Clear all saved", Clear, false))
        }
        if self.busy() {
            if self.running && waiting > 0 {
                bar = bar.push(btn("Finish active", Drain, false))
            }
            bar = bar.push(btn("Stop", Stop, true))
        } else if waiting > 0 {
            bar = bar.push(btn("Start all waiting", Start, true))
        }
        column![
            container(top).padding([10, 16]).style(|_| bg(BAR)),
            container(w::scrollable(body).style(fields::scroll))
                .padding(8)
                .height(Fill)
                .width(Fill),
            w::progress_bar(0.0..=1., progress).height(4),
            container(column![hint(&self.notice), bar].spacing(4))
                .padding([8, 16])
                .style(|_| bg(BAR))
        ]
        .spacing(6)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    fn dispatch(app: &mut App, a: Action) {
        app.update(Msg::Batch(a))
    }
    fn drain(app: &mut App) {
        let start = std::time::Instant::now();
        while app.batch.busy() {
            assert!(start.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(20));
            app.update(Msg::Tick);
        }
    }
    #[test]
    fn finish_active_preserves_waiting() {
        let mut app = App::default();
        app.batch.example();
        dispatch(&mut app, Drain);
        assert!(!app.batch.running);
        assert!(!app.batch.jobs[2].stop.load(Ordering::Relaxed));
        dispatch(&mut app, Stop);
        assert!(app.batch.jobs[2].stop.load(Ordering::Relaxed));
        assert_eq!(app.batch.jobs[4].state, Waiting);
    }
    #[test]
    fn damaged_manifest() {
        assert!(Queue::parse("PVQ1 1 1\n").is_none());
        assert!(Queue::parse("PVQ1 4 0\n").is_none());
        assert!(Queue::parse("PVQ1 2 0\n").is_some());
    }
    #[test]
    fn batch_round_trip() {
        let root = std::env::temp_dir().join(format!("pv-batch-{}", clock_id()));
        let dir = root.join("queue");
        let input = root.join("inputs");
        let output = root.join("saved");
        fs::create_dir_all(&input).unwrap();
        fs::create_dir_all(&output).unwrap();
        let first = input.join("frame.png");
        let second = root.join("frame.png");
        let mismatch = input.join("different.png");
        let video = input.join("sample.mp4");
        for (p, size) in [
            (&first, "320x180"),
            (&mismatch, "160x90"),
            (&video, "320x180"),
        ] {
            assert!(ff()
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("color=gray:s={size}:rate=12:duration=1"),
                    "-vf",
                    "format=rgb24,drawbox=x=80:y=45:w=160:h=90:color=white@0.25:t=fill",
                    "-frames:v",
                    if p == &video { "12" } else { "1" }
                ])
                .arg(p)
                .status()
                .unwrap()
                .success());
        }
        // Exercise the actual queue worker with a PV09 recipe and a trimmed clip.
        let Event::Loaded(media, _) = load(video.clone()).unwrap() else {
            panic!()
        };
        let mut motion = selection::Motion::default();
        assert!(motion.protect(500, 750));
        assert!(motion.set_level(250, 0));
        assert!(motion.set_level(333, 100));
        let region = selection::Region {
            bounds: [80, 45, 160, 90],
            pixels: None,
            motion,
            treatment: Some(selection::Treatment {
                fill: false,
                white: true,
                opacity: 25,
                feather: 0,
                rgb: None,
                ai: false,
            }),
        };
        let Event::Saved(recipe) = profile::save(
            &media,
            &selection::Scene {
                regions: vec![region],
                active: 0,
            },
        )
        .unwrap() else {
            panic!()
        };
        let (tx, _rx) = sync_channel(100);
        let Event::Saved(dest) = process(
            video.clone(),
            recipe.clone(),
            Options::default(),
            Some((0.25, 1.)),
            tx,
            Default::default(),
        )
        .unwrap() else {
            panic!()
        };
        let frames = ff()
            .args(["-v", "error", "-i"])
            .arg(&dest)
            .args(["-pix_fmt", "gray", "-f", "rawvideo", "-"])
            .output()
            .unwrap();
        assert!(frames.status.success());
        assert_eq!(frames.stdout.len(), 9 * 320 * 180);
        for (i, f) in frames.stdout.chunks_exact(320 * 180).enumerate() {
            assert_eq!(
                f[90 * 320 + 160].abs_diff(f[0]) > 15,
                i == 0 || (3..6).contains(&i),
                "batch frame {i}"
            );
        }
        fs::remove_file(dest).unwrap();
        fs::remove_file(recipe).unwrap();
        fs::copy(&first, &second).unwrap();
        let mut a = App::default();
        a.batch.root = dir.clone();
        let Event::Loaded(m, _) = load(first.clone()).unwrap() else {
            panic!()
        };
        a.m = Some(m);
        a.opacity = 25;
        a.white = true;
        a.edit(Edit::Down([80., 45.], false));
        a.edit(Edit::Drag([240., 135.], [0.; 2]));
        a.edit(Edit::Up);
        a.update(Msg::Export);
        a.out.options.folder = output.display().to_string();
        dispatch(&mut a, Add);
        assert_eq!(a.batch.jobs.len(), 1, "{}", a.status);
        let id = a.batch.current.as_ref().unwrap().id;
        let mut other = Queue {
            root: dir.clone(),
            ..Default::default()
        };
        assert!(other.init().is_err());
        dispatch(&mut a, Files);
        assert!(a.browse);
        a.update(Msg::Find("different".into()));
        dispatch(&mut a, All);
        dispatch(&mut a, Done);
        a.update(Msg::Open(second.clone()));
        a.update(Msg::Open(second));
        a.update(Msg::Open(video));
        assert_eq!(a.batch.jobs.len(), 4);
        dispatch(&mut a, Move(2, true));
        assert_eq!(a.batch.jobs[2].path, mismatch);
        dispatch(&mut a, Limit(2));
        dispatch(&mut a, Start);
        assert_eq!(a.batch.jobs.iter().filter(|j| j.rx.is_some()).count(), 2);
        assert_ne!(a.batch.jobs[0].dest, a.batch.jobs[1].dest);
        let snapshot = fs::read_to_string(dir.join("queue.pvq")).unwrap();
        let (_, restored) = Queue::parse(&snapshot).unwrap();
        assert_eq!(restored[0].state, Interrupted);
        assert_eq!(restored[2].state, Waiting);
        drain(&mut a);
        for (i, j) in a.batch.jobs.iter().enumerate() {
            assert_eq!(j.state, if i == 2 { Failed } else { Saved }, "{}", j.note);
        }
        let Event::Loaded(_, Frame(w, _, pixels)) = load(a.batch.jobs[0].dest.clone()).unwrap()
        else {
            panic!()
        };
        assert!(pixels[3 * (90 * w as usize + 160)].abs_diff(pixels[0]) < 5);
        let mut captured = fs::read_to_string(dir.join("queue.pvq")).unwrap();
        let line = captured.lines().nth(1).unwrap().to_owned();
        captured = captured.replacen(
            &line,
            &line.replacen(&format!("{id} 2 "), &format!("{id} 1 "), 1),
            1,
        );
        dispatch(&mut a, Back);
        fs::write(dir.join("queue.pvq"), captured).unwrap();
        a.batch.root = dir.clone();
        dispatch(&mut a, Open);
        assert_eq!(a.batch.limit, 2);
        assert_eq!(a.batch.jobs[0].state, Interrupted);
        assert!(a.batch.jobs[0].note.contains("existing output"));
        assert!(!a.batch.busy());
        let original = a.batch.jobs[0].dest.clone();
        fs::copy(first, mismatch).unwrap();
        dispatch(&mut a, Retry(2));
        dispatch(&mut a, Start);
        drain(&mut a);
        assert_eq!(a.batch.jobs[2].state, Saved);
        dispatch(&mut a, Retry(0));
        dispatch(&mut a, Start);
        drain(&mut a);
        assert_ne!(original, a.batch.jobs[0].dest);
        assert!(original.exists());
        dispatch(&mut a, Clear);
        assert!(a.batch.jobs.is_empty());
        assert!(!profile_path(&dir, id).exists());
        assert_eq!(fs::read_dir(output).unwrap().count(), 5);
        drop(a);
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn batch_filtered_retry() {
    let mut q = Queue::default();
    for (i, state) in [Saved, Failed, Interrupted, Waiting, Failed, Failed]
        .into_iter()
        .enumerate()
    {
        let mut j = Job::new(
            format!("{}/clip{i}.mp4", if i == 4 { "other" } else { "Shots" }).into(),
            Recipe {
                id: i as u64,
                options: Default::default(),
                clip: None,
            },
        );
        j.state = state;
        if i == 5 {
            j.stop.store(true, Ordering::Relaxed);
        }
        q.jobs.push(j);
    }
    q.query = " shots ".into();
    q.filter = 3;
    assert_eq!(q.matching(), vec![1, 2, 5]);
    q.running = true;
    assert_eq!(q.retry_failures(), 0);
    q.stop();
    assert_eq!(q.retry_failures(), 1);
    assert_eq!(q.matching(), vec![1, 3]);
    assert_eq!(q.jobs[4].state, Failed);
    assert_eq!(q.jobs[2].state, Interrupted);
    assert_eq!(q.jobs[0].state, Saved);
}
