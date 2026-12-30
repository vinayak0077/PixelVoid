use super::*;
use crate::models::{self, Update, Work};
use iced::widget::column;
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};
pub fn home() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("PixelVoid")
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub keep_ai: bool,
    pub gpu_ai: bool,
    pub review_rate: u32,
    pub review_edge: u32,
    pub cache: usize,
    pub threads: usize,
    pub radius: u16,
    pub opacity: u8,
    pub panel: bool,
    pub list: bool,
    pub newest: bool,
    pub volume: u8,
    pub muted: bool,
    pub clean: bool,
    pub codec: usize,
    pub crf: u8,
    pub metadata: bool,
    pub audio: usize,
    pub fps: u32,
    pub keys: [char; 6],
    pub folder: String,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            keep_ai: false,
            gpu_ai: false,
            review_rate: 15,
            review_edge: 1280,
            cache: 48,
            threads: 2,
            radius: 12,
            opacity: 32,
            panel: true,
            list: false,
            newest: false,
            volume: 65,
            muted: true,
            clean: true,
            codec: 0,
            crf: 17,
            metadata: true,
            audio: 0,
            fps: 0,
            keys: ['b', 'e', 'v', 'r', 'p', 'k'],
            folder: String::new(),
        }
    }
}
impl Prefs {
    fn valid(&self) -> bool {
        [15, 24, 30].contains(&self.review_rate)
            && [720, 1280, 1920].contains(&self.review_edge)
            && [24, 48, 96, 192].contains(&self.cache)
            && (1..=8).contains(&self.threads)
            && (1..=180).contains(&self.radius)
            && self.opacity <= 80
            && self.volume <= 100
            && self.codec < 3
            && self.audio < 3
            && self.crf <= 51
            && [0, 24, 25, 30, 50, 60].contains(&self.fps)
            && self
                .keys
                .iter()
                .enumerate()
                .all(|(i, k)| k.is_ascii_lowercase() && *k != 'o' && !self.keys[..i].contains(k))
            && self.folder.len() < 32000
            && !self.folder.contains('\0')
            && models::folder(&self.folder).is_absolute()
    }
    pub(crate) fn read(p: &Path) -> Result<Self, String> {
        if !p.try_exists().map_err(|e| e.to_string())? {
            return Ok(Self::default());
        }
        let bad = "Invalid settings. Using defaults until saved.";
        if p.metadata().map_err(|e| e.to_string())?.len() > 128 * 1024 {
            return Err(bad.into());
        }
        let s: Self =
            serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?).map_err(|_| bad)?;
        if !s.valid() {
            return Err(bad.into());
        }
        Ok(s)
    }
    fn write(&self, p: &Path) -> Result<(), String> {
        if !self.valid() {
            return Err("Check the model folder and keyboard shortcuts.".into());
        }
        let root = p.parent().ok_or("Missing settings folder")?;
        fs::create_dir_all(root).map_err(|e| e.to_string())?;
        let temp = root.join(format!("prefs-{}.tmp", std::process::id()));
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let mut f = fs::File::create(&temp).map_err(|e| e.to_string())?;
        f.write_all(&data)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        drop(f);
        fs::rename(temp, p).map_err(|e| e.to_string())
    }
}
#[derive(Default)]
pub struct Settings {
    pub downloaded: bool,
    pub open: bool,
    pub closing: bool,
    pub saved: Prefs,
    draft: Prefs,
    tab: usize,
    notice: String,
    pub rx: Option<Receiver<Update>>,
    stop: Stop,
    progress: f32,
    work: Option<Work>,
    source: String,
    confirm: bool,
    resources: String,
    partial: u64,
    exists: bool,
}
#[derive(Debug, Clone)]
pub enum Change {
    Open,
    Back,
    Save,
    Reset,
    Tab(usize),
    ReviewRate(u32),
    ReviewEdge(u32),
    Cache(usize),
    Threads(usize),
    Radius(u16),
    Opacity(u8),
    Panel,
    List,
    Newest,
    Volume(u8),
    Mute,
    KeepAI,
    GpuAI,
    Clean,
    Codec(usize),
    Crf(u8),
    Audio(usize),
    Meta,
    Fps(u32),
    Key(usize, String),
    Folder(String),
    Source(String),
    Task(Work),
    Stop,
    Confirm,
}
fn btn(label: &str, c: Change, on: bool) -> Element<'static, Msg> {
    action(label, Msg::Settings(c), on)
}
impl Settings {
    #[cfg(windows)]
    pub(crate) fn keyboard_summary(&self) -> String {
        format!(
            "Settings. DirectML {}. Keep AI in memory {}. {}",
            if self.draft.gpu_ai { "on" } else { "off" },
            if self.draft.keep_ai { "on" } else { "off" },
            self.notice
        )
    }

    fn refresh(&mut self) {
        let dir = models::folder(&self.saved.folder);
        self.resources = models::resources(&dir);
        self.partial = models::partial(&dir);
        self.exists = models::path(&dir).is_file()
    }
    pub fn download_lama(&mut self) {
        self.tab = 4;
        self.refresh();
        self.start(Work::Download)
    }
    fn start(&mut self, work: Work) {
        self.downloaded = false;
        if matches!(work, Work::Remove | Work::Import | Work::Download) {
            ai::unload()
        }
        self.confirm = false;
        if !matches!(work, Work::Probe | Work::Backend) && self.draft.folder != self.saved.folder {
            self.notice = "Save the new folder before managing files.".into();
            return;
        }
        self.notice = "Working…".into();
        self.work = Some(work.clone());
        self.progress = 0.;
        self.stop = Default::default();
        let dir = models::folder(&self.saved.folder);
        let source = PathBuf::from(self.source.trim().trim_matches('"'));
        let stop = self.stop.clone();
        let (tx, rx) = sync_channel(3);
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = models::run(work, dir, source, &tx, &stop);
            let _ = tx.send(Update::Finished(result));
        });
    }
    pub fn tick(&mut self) {
        let Some(rx) = &self.rx else { return };
        loop {
            match rx.try_recv() {
                Ok(Update::Progress(label, p)) => {
                    self.progress = p;
                    self.notice = format!("{label}   {:.1}%", p * 100.)
                }
                Ok(Update::Finished(r)) => {
                    self.downloaded =
                        r.is_ok() && matches!(self.work, Some(Work::Import | Work::Download));
                    self.notice = r.unwrap_or_else(|e| e);
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.notice = "Worker stopped".into();
                    break;
                }
                Err(_) => return,
            }
        }
        self.rx = None;
        self.work = None;
        self.refresh()
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed)
    }
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }
    pub fn change(&mut self, c: Change) {
        use Change::*;
        if self.busy() {
            if matches!(c, Stop) {
                self.stop()
            }
            return;
        }
        let d = &mut self.draft;
        match c {
            Open => {
                self.open = true;
                self.tab = 0;
                self.notice.clear();
                self.confirm = false;
                self.draft = self.saved.clone()
            }
            Back => {
                self.open = false;
                self.source.clear()
            }
            Reset => {
                self.draft = Prefs::default();
                self.notice = "Defaults selected. Save to apply.".into();
                self.confirm = false
            }
            Tab(i) => {
                self.tab = i;
                self.notice.clear();
                self.confirm = false;
                if i == 3 || i == 4 {
                    self.refresh()
                }
                if i == 4 {
                    self.start(Work::Check)
                }
            }
            ReviewRate(v) => d.review_rate = v,
            ReviewEdge(v) => d.review_edge = v,
            Cache(v) => d.cache = v,
            Threads(v) => d.threads = v,
            Radius(v) => d.radius = v,
            Opacity(v) => d.opacity = v,
            Panel => d.panel = !d.panel,
            List => d.list = !d.list,
            Newest => d.newest = !d.newest,
            Volume(v) => d.volume = v,
            Mute => d.muted = !d.muted,
            GpuAI => d.gpu_ai = !d.gpu_ai,
            KeepAI => d.keep_ai = !d.keep_ai,
            Clean => d.clean = !d.clean,
            Codec(v) => d.codec = v,
            Crf(v) => d.crf = v,
            Meta => d.metadata = !d.metadata,
            Audio(v) => d.audio = v,
            Fps(v) => d.fps = v,
            Key(i, s) => {
                if let Some(k) = s
                    .chars()
                    .last()
                    .map(|k| k.to_ascii_lowercase())
                    .filter(|k| k.is_ascii_lowercase() && *k != 'o')
                {
                    if let Some(j) = d.keys.iter().position(|&n| n == k) {
                        d.keys.swap(i, j)
                    } else {
                        d.keys[i] = k
                    }
                    self.notice.clear()
                } else {
                    self.notice = "Type a letter other than O.".into()
                }
            }
            Folder(v) => {
                d.folder = v;
                self.confirm = false
            }
            Source(v) => self.source = v,
            Confirm => self.confirm = !self.confirm,
            Task(w) => self.start(w),
            _ => {}
        }
    }
    pub fn view(&self) -> Element<'_, Msg> {
        use controls::note as hint;
        use Change::*;
        let d = &self.draft;
        let mut menu = column![].spacing(4);
        for (i, name) in [
            "General",
            "Performance",
            "Export defaults",
            "Hardware",
            "AI models",
            "Shortcuts",
        ]
        .iter()
        .enumerate()
        {
            let selected = self.tab == i;
            menu = menu.push(
                row![
                    container(w::vertical_space())
                        .width(2)
                        .height(12)
                        .style(move |_| w::container::Style {
                            border: iced::border::rounded(1),
                            ..bg(if selected { CYAN } else { Color::TRANSPARENT })
                        }),
                    btn(name, Tab(i), selected)
                ]
                .spacing(4)
                .align_y(iced::Center),
            )
        }
        let line = |s: &str| {
            row![container(hint(s)).width(150)]
                .spacing(5)
                .align_y(iced::Center)
        };
        let toggle = |s: &str, c: Change, on: bool| controls::switch(s, on, Msg::Settings(c));
        let mut body = column![].spacing(12).width(Fill);
        match self.tab{
 0=>{
 body=body.push(heading("Editor and browser",16)).push(toggle("Show tools panel",Panel,d.panel)).push(toggle("Show files as a list",List,d.list)).push(toggle("Show newest first",Newest,d.newest)).push(toggle("Reduce noise",Clean,d.clean))

.push(rule()).push(heading("New selections",15))

.push(line("Brush radius").push(slider(1..=180,d.radius,|v|Msg::Settings(Radius(v)))).push(hint(&format!("{} px",d.radius))))

.push(line("Mask opacity").push(slider(0..=80,d.opacity,|v|Msg::Settings(Opacity(v)))).push(hint(&format!("{}%",d.opacity))))

.push(rule()).push(toggle("Mute preview",Mute,d.muted)).push(line("Preview volume").push(slider(0..=100,d.volume,|v|Msg::Settings(Volume(v)))).push(hint(&format!("{}%",d.volume))))
 }
 1=>{
 body=body.push(heading("Media processing",16)).push(line("Filter threads").push(slider(1..=8,d.threads as u8,|v|Msg::Settings(Threads(v as usize)))).push(hint(&d.threads.to_string()))).push(hint("More threads can speed up filters but use more CPU. Video decoding and encoding run separately.")).push(rule());
 let mut rates=line("Preview frame rate");
 for n in [15,24,30]{rates=rates.push(btn(&n.to_string(),ReviewRate(n),d.review_rate==n))}
 let mut edges=line("Preview size (px)");
 for n in [720,1280,1920]{edges=edges.push(btn(&n.to_string(),ReviewEdge(n),d.review_edge==n))}
 body=body.push(rates).push(edges).push(hint("Choose 720 px for smoother playback on slower PCs. This only affects playback and Compare.")).push(rule());
 let mut cache=line("Thumbnail cache");for n in [24,48,96,192]{cache=cache.push(btn(&n.to_string(),Cache(n),d.cache==n))}
 body=body.push(cache).push(hint("Visible rows stay loaded. A smaller cache keeps fewer previous thumbnails."))
 }
 2=>{
 let mut codecs=line("Preferred codec");for (i,n) in ["H.264","H.265","AV1"].iter().enumerate(){codecs=codecs.push(btn(n,Codec(i),d.codec==i))}
 let mut audio=line("Audio");for (i,n) in ["AAC","Copy","Mute"].iter().enumerate(){audio=audio.push(btn(n,Audio(i),d.audio==i))}
 let mut fps=line("Frame rate");for n in [0,24,25,30,50,60]{fps=fps.push(btn(&if n==0{"Source".into()}else{n.to_string()},Fps(n),d.fps==n))}
 body=body.push(heading("New exports",16)).push(codecs).push(line("Video quality (CPU)").push(slider(0..=51,51-d.crf,|v|Msg::Settings(Crf(51-v)))).push(hint(&format!("CRF {}",d.crf)))).push(fps).push(audio).push(toggle("Keep metadata",Meta,d.metadata)).push(hint("Unavailable codecs fall back to the first supported option. Trimmed clips use AAC if Copy is selected."))
 }
 3=>{
 body=body.push(heading("Local hardware",16)).push(hint(&format!("{}   /   {} logical processors available",std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_|std::env::consts::ARCH.into()),std::thread::available_parallelism().map_or(1,usize::from)))).push(hint(&self.resources)).push(rule()).push(btn("Test H.264 encoders",Task(Work::Probe),true)).push(hint("Runs a short local FFmpeg encode on NVIDIA, Intel and AMD backends. This tests video encoding only."))
 }
 4=>{
 body=body.push(text("LaMa FP32    /    208 MB").size(16)).push(hint("Optional image inpainting weights from Hugging Face. Carve/LaMa-ONNX • Apache 2.0 • Local image and frame-by-frame video repair. New downloads use 512 × 512. Older 1024 × 1024 files remain supported."))

.push(btn("Test CPU and DirectML",Task(Work::Backend),false))
.push(hint("Runs a small offline calculation. No model download or settings changes."))
.push(row![btn("Benchmark CPU",Task(Work::Benchmark(false)),false),btn("Benchmark DirectML",Task(Work::Benchmark(true)),false)].spacing(5))
.push(hint("Requires an installed model. Runs two synthetic repairs, releasing any retained model first. Peak RAM covers this app since launch, excluding VRAM. A DirectML session may use CPU operators."))
.push(toggle("Try DirectML",GpuAI,d.gpu_ai)).push(hint(if d.gpu_ai{ai::backend()}else{"CPU inference"})).push(toggle("Keep in memory",KeepAI,d.keep_ai)).push(hint("Model storage folder")).push(fields::field("Default local storage",&d.folder).on_input(|v|Msg::Settings(Folder(v))).padding(7).size(13))

.push(hint(&models::path(&models::folder(&d.folder)).display().to_string())).push(hint(&self.resources));
 if !self.busy()&&d.folder==self.saved.folder{
 let mut actions=row![btn(if self.partial>0{"Resume"}else if self.exists{"Update / repair"}else{"Download"},Task(Work::Download),true),btn("Verify",Task(Work::Check),false)].spacing(6);
 if self.exists||self.partial>0{actions=actions.push(btn(if self.confirm{"Keep files"}else{"Remove"},Confirm,false))}
 body=body.push(actions);
 if self.confirm{body=body.push(hint("Delete the managed model and any partial download?")).push(btn("Confirm removal",Task(Work::Remove),true))}
 body=body.push(rule()).push(hint("Offline import • drop the file here or paste its full path")).push(fields::field("lama_fp32.onnx",&self.source).on_input(|v|Msg::Settings(Source(v))).padding(7).size(13));
 if !self.source.trim().is_empty(){body=body.push(btn("Import and verify",Task(Work::Import),true))}
 }else if d.folder!=self.saved.folder{body=body.push(hint("Save the folder to inspect its contents. Existing files stay in their original location."))}
 }
 _=>{
 body=body.push(heading("Keyboard controls",16))
.push(hint("F2 Original   /   F3 Preview   /   F4 Compare   /   F6 Tools   /   F8 Export settings   /   F9 Windows keyboard editor"))
.push(hint("Tab / Shift+Tab moves between text fields. Ctrl+M toggles Motion for video."))
.push(hint("In Unblend with Motion open, Ctrl+Left or Right seeks opacity keys. Pause and use Ctrl+Up or Down to change opacity by one percentage point."))
.push(rule()).push(heading("Tool shortcuts",16)).push(hint("Type a letter to replace a shortcut. If already used, the two assignments swap. O is reserved for original preview."));
 for (i,label) in ["Brush","Eraser","Move","Rectangle","Polygon","Keyframe"].iter().enumerate(){
 body=body.push(line(label).push(fields::field("",&d.keys[i].to_ascii_uppercase().to_string()).width(52).size(13).padding(6).on_input(move|s|Msg::Settings(Key(i,s)))))}
 }
 }
        let mut foot = row![].spacing(6).align_y(iced::Center);
        if self.busy() {
            foot = foot
                .push(w::progress_bar(0.0..=1., self.progress).height(4))
                .push(btn(
                    if matches!(self.work, Some(Work::Download)) {
                        "Pause"
                    } else {
                        "Stop"
                    },
                    Stop,
                    true,
                ))
        } else {
            foot = foot
                .push(btn("Back", Back, false))
                .push(horizontal_space())
                .push(btn("Reset defaults", Reset, false))
                .push(btn("Save changes", Save, true))
        }
        let navigation =
            container(menu.padding([8, 6]))
                .width(154)
                .style(|_| w::container::Style {
                    border: iced::border::rounded(10),
                    ..bg(BAR)
                });
        let page = column![
            container(heading("Settings", 16))
                .width(Fill)
                .padding([12, 16])
                .style(|_| bg(BAR)),
            rule(),
            row![
                container(navigation).padding([12, 8]),
                w::scrollable(container(body.padding([16, 12])).width(Fill))
                    .style(fields::scroll)
                    .width(Fill)
                    .height(Fill)
            ]
            .height(Fill),
            rule(),
            container(column![hint(&self.notice), foot].spacing(5))
                .width(Fill)
                .padding([8, 14])
                .style(|_| bg(BAR))
        ];
        page.into()
    }
}
impl App {
    pub fn settings_change(&mut self, c: Change) {
        if matches!(c, Change::Open) {
            self.cancel();
            self.ed.abort()
        }
        if matches!(c, Change::Save) && !self.settings.busy() {
            let d = self.settings.draft.clone();
            match d.write(&home().join("settings.json")) {
                Ok(()) => {
                    self.settings.saved = d;
                    self.apply_prefs();
                    self.settings.notice = "Settings saved".into();
                    if self.settings.tab == 4 {
                        self.settings.refresh();
                        self.settings.start(Work::Check)
                    }
                }
                Err(e) => self.settings.notice = e,
            }
        } else {
            self.settings.change(c)
        }
    }
    #[cfg(not(test))]
    pub fn load_prefs(&mut self) {
        match Prefs::read(&home().join("settings.json")) {
            Ok(d) => {
                self.settings.saved = d;
                self.apply_prefs()
            }
            Err(e) => self.status = e,
        }
    }
    pub fn apply_prefs(&mut self) {
        let p = &self.settings.saved;
        ai::prefer_gpu(p.gpu_ai);
        ai::configure(p.folder.clone(), p.keep_ai);
        self.panel = p.panel;
        self.volume = p.volume;
        self.muted = p.muted;
        self.clean = p.clean;
        self.ed.opacity = p.opacity;
        self.ed.radius = p.radius;
        self.gallery.list = p.list;
        self.gallery.newest = p.newest;
        self.gallery.set_capacity(p.cache);
        media::FILTER_THREADS.store(p.threads, Ordering::Relaxed);
        if self.browse {
            self.refresh_items();
        }
    }
    pub fn shortcut(&mut self, c: char) {
        let Some(i) = self
            .settings
            .saved
            .keys
            .iter()
            .position(|&k| k == c.to_ascii_lowercase())
        else {
            return;
        };
        let t = match i {
            0 => Tool::Brush,
            1 => Tool::Erase,
            2 => Tool::Move,
            3 => Tool::Box,
            4 => Tool::Polygon,
            _ => {
                self.motion_action(motion_ui::Action::Add);
                return;
            }
        };
        self.update(Msg::Edit(Edit::Tool(t)))
    }
    pub fn settings_drop(&mut self, p: PathBuf) {
        if self.settings.tab == 4 && p.is_file() {
            self.settings
                .change(Change::Source(p.display().to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences() {
        let p = std::env::temp_dir()
            .join(format!("pv-settings-{}", std::process::id()))
            .join("prefs.json");
        let mut d = Prefs::default();
        d.fps = 24;
        d.review_rate = 30;
        d.review_edge = 720;
        d.cache = 96;
        d.folder = std::env::temp_dir()
            .join("Test folder")
            .display()
            .to_string();
        d.write(&p).unwrap();
        assert_eq!(Prefs::read(&p).unwrap(), d);
        d.keys[1] = d.keys[0];
        assert!(d.write(&p).is_err());
        assert_ne!(Prefs::read(&p).unwrap(), d);
        fs::write(&p, br#"{"codec":100}"#).unwrap();
        assert!(Prefs::read(&p).is_err());
        fs::write(&p, b"{").unwrap();
        assert!(Prefs::read(&p).is_err());
        fs::remove_dir_all(p.parent().unwrap()).unwrap()
    }
    #[test]
    fn review_preferences_migrate() {
        let p: Prefs = serde_json::from_str("{}").unwrap();
        assert_eq!((p.review_rate, p.review_edge), (15, 1280));
        assert!(!Prefs {
            review_rate: 0,
            ..p.clone()
        }
        .valid());
        assert!(!Prefs {
            review_edge: 9000,
            ..p
        }
        .valid());
    }
    #[test]
    fn remap() {
        let mut a = App::default();
        a.settings.change(Change::Key(0, "E".into()));
        assert_eq!(a.settings.draft.keys[1], 'b');
        a.settings.saved = a.settings.draft.clone();
        a.m = Some(Media {
            path: "fixture.png".into(),
            w: 100,
            h: 100,
            duration: 0.,
            still: true,
        });
        a.shortcut('e');
        assert!(matches!(a.ed.tool, Tool::Brush));
        a.settings.change(Change::Reset);
        assert_eq!(a.settings.draft, Prefs::default());
    }
}
