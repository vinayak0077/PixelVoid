use super::*;
use iced::widget::column;
#[derive(Debug, Clone)]
pub enum Change {
    Preset(usize),
    Target(String),
    Fit,
    Close,
    Pick,
    Use(bool),
    Folder(String),
    Name(String),
    Size(u32),
    Fps(u32),
    Codec(usize),
    Device(usize),
    Quality(u8),
    Rate(Option<u32>),
    Audio(usize),
    Metadata(bool),
    Sample(u32),
    Start,
    Pause,
}
#[derive(Default)]
pub struct Panel {
    pub open: bool,
    pub sample: Option<String>,
    pub pace: Pace,
    target: String,
    last: Option<Options>,
    pub options: Options,
    pub pause: Stop,
    pub encoders: Vec<String>,
    pub closing: bool,
}
const CODECS: [&str; 4] = ["H.264", "H.265", "AV1", "RGB lossless"];
const DEVICES: [&str; 4] = ["CPU", "NVIDIA", "Intel", "AMD"];
fn choice(label: &str, c: Change, on: bool) -> Element<'static, Msg> {
    if matches!(c, Change::Start | Change::Pause | Change::Close) {
        return action(label, Msg::Output(c), on);
    }

    let link = matches!(c, Change::Pick | Change::Fit);
    let selected = on && !link;
    // Measure the line against the label and reserve the same height in both states.
    let caption = container(text(label.to_owned()).size(14)).padding(iced::Padding {
        top: 5.,
        bottom: 7.,
        left: 0.,
        right: 0.,
    });
    let underline = container(horizontal_space())
        .height(1)
        .style(move |_| bg(if selected { CYAN } else { Color::TRANSPARENT }));
    button(w::stack![
        caption,
        column![w::vertical_space(), underline].height(Fill)
    ])
    .padding([0, 8])
    .style(move |_, state| button::Style {
        background: None,
        text_color: if matches!(state, button::Status::Hovered | button::Status::Pressed) {
            TEXT
        } else if selected || link {
            CYAN
        } else {
            color!(0xbcbec1)
        },
        ..Default::default()
    })
    .on_press(Msg::Output(c))
    .into()
}
fn video_budget(value: &str, seconds: f64) -> Result<u32, &'static str> {
    let mb = value
        .trim()
        .parse::<f64>()
        .map_err(|_| "Enter a video size in MB.")?;
    if !seconds.is_finite() || seconds <= 0. || !mb.is_finite() || mb <= 0. {
        return Err("Choose a positive size and duration.");
    }
    let rate = (mb * 8000. / seconds).floor();
    if !(100.0..=100000.0).contains(&rate) {
        return Err("This size needs a bitrate outside 100 to 100000 kb/s.");
    }
    Ok(rate as u32)
}
fn sample_window((a, b): (f64, f64), at: f64, seconds: u32) -> Result<(f64, f64), String> {
    if !a.is_finite()
        || !b.is_finite()
        || !at.is_finite()
        || a < 0.
        || b - a < 0.1 - 1e-9
        || seconds == 0
    {
        return Err("Choose at least 0.1 seconds of video.".into());
    }
    let start = at.clamp(a, (b - seconds as f64).max(a));
    Ok((start, (start + seconds as f64).min(b)))
}
fn sample_export(
    m: Media,
    plan: Plan,
    mut options: Options,
    window: (f64, f64),
    total: f64,
    tx: Tx,
    stop: Stop,
    pause: Stop,
) -> Result<Event, String> {
    let copy = options.audio == 1;
    if copy {
        options.audio = 0;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    options.name = format!("PixelVoid-Sample-{stamp}");
    let event = ai::export(Some(window), m, plan, options, tx, stop, pause)?;
    let Event::Saved(path) = event else {
        return Ok(event);
    };
    let length = window.1 - window.0;
    let details = match path.metadata() {
        Ok(meta) => {
            let size = meta.len() as f64 / 1e6;
            format!(
                "{length:.2} s sample   {size:.2} MB    /    Selected duration ≈ {:.2} MB",
                size * (total / length)
            )
        }
        Err(_) => "Size unavailable".into(),
    };
    let note = if copy {
        "   •   Sample uses AAC in place of audio copy"
    } else {
        ""
    };
    Ok(Event::Sampled(format!(
        "{details}{note}\n{}",
        path.display()
    )))
}
impl Panel {
    fn preset(&mut self, kind: usize, ai: bool, trim: bool) {
        let o = &mut self.options;
        if kind == 3 {
            if let Some(prev) = &self.last {
                o.device = prev.device;
                o.codec = prev.codec;
                o.long = prev.long;
                o.fps = prev.fps;
                o.crf = prev.crf;
                o.bitrate = prev.bitrate;
                o.audio = prev.audio;
                if trim && o.audio == 1 {
                    o.audio = 0;
                }
            }
        } else {
            o.codec = if kind == 2 { 3 } else { 0 };
            o.device = 0;
            o.bitrate = None;
            o.long = if kind == 0 { 1280 } else { 0 };
            o.crf = if kind == 0 { 24 } else { 17 };
            o.fps = 0;
        }
        if ai && o.fps == 0 {
            o.fps = 24;
        }
        self.target.clear();
    }

    pub fn has_selected(&self) -> bool {
        self.has(self.options.codec, self.options.device)
    }
    fn has(&self, i: usize, d: usize) -> bool {
        if i == 3 {
            return d == 0 && self.encoders.iter().any(|e| e == "libx264rgb");
        }
        let id = if d == 0 {
            ["libx264", "libx265", "libaom-av1"][i].to_owned()
        } else {
            format!(
                "{}_{}",
                ["h264", "hevc", "av1"][i],
                ["", "nvenc", "qsv", "amf"][d]
            )
        };
        self.encoders.contains(&id)
    }
    fn device(&mut self, d: usize) {
        self.options.device = d;
        if d != 0 && self.options.bitrate.is_none() {
            self.options.bitrate = Some(8000)
        }
    }
    pub fn available(&mut self, names: Vec<String>) {
        self.encoders = names;
        if self.has(self.options.codec, 0) {
            return;
        }
        for i in 0..CODECS.len() {
            if let Some(d) = (0..4).find(|&d| self.has(i, d)) {
                self.options.codec = i;
                if i == 3 {
                    self.options.bitrate = None;
                }
                self.device(d);
                return;
            }
        }
    }
}
impl App {
    pub fn open_export(&mut self) {
        if self.plan().is_none() {
            self.status = "Select a region first".into();
            return;
        }
        self.cancel();
        self.ed.abort();
        let m = self.m.as_ref().unwrap();
        let ai_video = !m.still && self.plan().as_ref().is_some_and(ai::uses);
        let encoders = std::mem::take(&mut self.out.encoders);
        let last = self.out.last.take();
        self.out = Panel {
            last,
            ..Default::default()
        };
        self.out.open = true;
        let d = &self.settings.saved;
        let opt = &mut self.out.options;
        opt.codec = d.codec;
        opt.crf = d.crf;
        opt.audio = if d.audio == 1 && self.range.is_some() {
            0
        } else {
            d.audio
        };
        opt.metadata = d.metadata;
        opt.fps = if ai_video && d.fps == 0 { 24 } else { d.fps };
        self.out.options.folder = m
            .path
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .display()
            .to_string();
        self.status = String::new();
        if m.still {
            self.out.encoders = encoders;
        } else {
            if !encoders.is_empty() {
                self.out.available(encoders);
                self.status = "Existing files are never replaced.".into();
                return;
            }
            self.status = "Checking installed FFmpeg encoders…".into();
            self.job(|_, _| {
                let data = ff().arg("-encoders").output().map_err(|e| e.to_string())?;
                let list = String::from_utf8_lossy(&data.stdout)
                    .lines()
                    .filter_map(|line| {
                        let mut row = line.split_whitespace();
                        row.next()?
                            .starts_with('V')
                            .then(|| row.next().map(str::to_string))
                            .flatten()
                    })
                    .collect();
                Ok(Event::Encoders(list))
            });
        }
    }
    pub fn change_output(&mut self, c: Change) {
        use Change::*;
        if !matches!(c, Pause | Target(_) | Name(_) | Folder(_) | Pick | Use(_)) {
            if self.out.sample.take().is_some() {
                self.status.clear();
            }
        }
        let o = &mut self.out.options;
        match c {
            Preset(i) => {
                let ai = self.plan().as_ref().is_some_and(ai::uses);
                self.out.preset(i, ai, self.range.is_some());
                self.status.clear()
            }
            Target(s) => {
                self.out.target = s.chars().take(14).collect();
                self.status.clear()
            }
            Fit => {
                let duration = self
                    .range
                    .map(|(a, b)| b - a)
                    .unwrap_or_else(|| self.m.as_ref().map_or(0., |m| m.duration as f64));
                match video_budget(&self.out.target, duration) {
                    Ok(rate) => {
                        o.bitrate = Some(rate);
                        self.status =
                            "Approximate video size only. Audio and container data add space."
                                .into()
                    }
                    Err(e) => self.status = e.into(),
                }
            }
            Close => {
                self.cancel();
                self.out.open = false;
                self.status.clear()
            }
            Pick => {
                let mut p = PathBuf::from(o.folder.trim().trim_matches('"'));
                if !p.is_dir() {
                    p = self
                        .m
                        .as_ref()
                        .unwrap()
                        .path
                        .parent()
                        .unwrap_or(std::path::Path::new("."))
                        .to_owned()
                }
                self.browse = true;
                self.update(Msg::Open(p))
            }
            Use(yes) => {
                if yes {
                    if !self.current.is_dir() {
                        self.status = "Choose a valid folder".into();
                        return;
                    }
                    o.folder = self.current.display().to_string()
                }
                self.browse = false;
                self.gallery.reset();
                self.status.clear()
            }
            Folder(v) => o.folder = v,
            Name(v) => o.name = v,
            Size(v) => o.long = v,
            Fps(v) => o.fps = v,
            Codec(i) => {
                o.codec = i;
                if i == 3 {
                    o.bitrate = None;
                }
                let d = o.device;
                if !self.out.has(i, d) {
                    if let Some(d) = (0..4).find(|&d| self.out.has(i, d)) {
                        self.out.device(d)
                    }
                }
            }
            Device(d) => self.out.device(d),
            Quality(v) => o.crf = v,
            Rate(v) => o.bitrate = v,
            Audio(v) => o.audio = v,
            Metadata(v) => o.metadata = v,
            Sample(seconds) => {
                let options = o.clone();
                let Some(m) = self.m.clone() else { return };
                if m.still || !self.out.has_selected() {
                    return;
                }
                let Some(plan) = self.plan() else { return };
                let bounds = self.range.unwrap_or((0., m.duration as f64));
                let window = match sample_window(bounds, self.cursor(self.at), seconds) {
                    Ok(w) => w,
                    Err(e) => {
                        self.status = e;
                        return;
                    }
                };
                self.out.pace = Default::default();
                self.progress = Some(0.);
                self.status = "Rendering sample…".into();
                self.out.pause = Default::default();
                let pause = self.out.pause.clone();
                self.job(move |tx, stop| {
                    sample_export(
                        m,
                        plan,
                        options,
                        window,
                        bounds.1 - bounds.0,
                        tx,
                        stop,
                        pause,
                    )
                });
            }
            Start => {
                let opt = o.clone();
                let m = self.m.clone().unwrap();
                if !m.still && !self.out.has(opt.codec, opt.device) {
                    self.status = "No supported FFmpeg encoder available".into();
                    return;
                }
                let Some(plan) = self.plan() else { return };
                if !m.still {
                    self.out.last = Some(opt.clone());
                }
                self.out.pace = Default::default();
                self.progress = Some(0.);
                self.status = "Starting export…".into();
                self.out.pause = Default::default();
                let pause = self.out.pause.clone();
                let range = self.range;
                if ai::uses(&plan) {
                    self.status = "LaMa restoration…".into()
                }
                self.job(move |tx, s| ai::export(range, m, plan, opt, tx, s, pause));
            }
            Pause => {
                self.out.pause.fetch_xor(true, Ordering::Relaxed);
            }
        }
    }
    pub fn output_view(&self) -> Element<'_, Msg> {
        use Change::*;
        let m = self.m.as_ref().unwrap();
        let o = &self.out.options;
        let (w, h) = o.size(m);
        let (a, b) = self.range.unwrap_or((0., m.duration as f64));
        let mut summary = if m.still {
            format!("PNG    /    {w} × {h}")
        } else {
            format!(
                "MP4    /    {w} × {h}    /    {} – {}",
                source_clock(a),
                source_clock(b)
            )
        };
        if let Some(k) = o.bitrate {
            if !m.still {
                summary += &format!("    /    ~{:.1} MB video", (b - a) * k as f64 / 8000.)
            }
        }
        let export_header = container(
            row![
                heading("Export a copy", 20),
                horizontal_space(),
                hint(&summary)
            ]
            .align_y(iced::Center),
        )
        .padding([14, 20])
        .style(|_| bg(BAR));
        if let Some(p) = self.progress {
            let paused = self.out.pause.load(Ordering::Relaxed);
            let mut buttons = row![horizontal_space()].spacing(8);
            if !m.still {
                buttons = buttons.push(choice(if paused { "Resume" } else { "Pause" }, Pause, true))
            }
            buttons = buttons.push(action("Cancel export", Msg::Cancel, false));
            return column![
                export_header,
                rule(),
                container(
                    column![
                        text(format!("{:.1}%", p * 100.)).size(28),
                        w::progress_bar(0.0..=1., p).height(5),
                        hint(&self.status),
                        buttons
                    ]
                    .spacing(16)
                    .max_width(570)
                )
                .center(Fill)
            ]
            .into();
        }
        let mut sizes = row![choice("Original", Size(0), o.long == 0)].spacing(5);
        for n in [3840, 2560, 1920, 1280, 854, 640, 320, 160] {
            if n < m.w.max(m.h) {
                sizes = sizes.push(choice(&n.to_string(), Size(n), o.long == n));
            }
        }
        let mut fields = column![
            row![
                heading("Save to", 17),
                hint("Defaults to the original folder")
            ]
            .spacing(12)
            .align_y(iced::Center),
            row![
                fields::field("", &o.folder)
                    .on_input(|s| Msg::Output(Folder(s)))
                    .padding(8)
                    .size(14),
                choice("Browse", Pick, true)
            ]
            .spacing(6)
            .align_y(iced::Center),
            row![
                heading("File name", 15),
                hint("Leave blank for automatic naming")
            ]
            .spacing(12)
            .align_y(iced::Center),
            row![
                fields::field("", &o.name)
                    .on_input(|s| Msg::Output(Name(s)))
                    .padding(8)
                    .size(14),
                hint(if m.still { ".png" } else { ".mp4" })
            ]
            .spacing(8)
            .align_y(iced::Center),
            rule(),
            heading("Size in pixels (longest side)", 16),
            sizes
        ]
        .spacing(9)
        .width(Fill);
        let line = |s: &str| {
            row![container(hint(s)).width(110)]
                .align_y(iced::Center)
                .spacing(4)
        };
        if !m.still {
            if self.out.has_selected() {
                let mut samples = line("Test export").push(choice("3 seconds", Sample(3), false));
                if b - a > 3. {
                    samples = samples.push(choice("10 seconds", Sample(10), false));
                }
                fields = fields.push(samples).push(hint(
                    "Save a short MP4 near the current frame to check the result.",
                ));
                if o.audio == 1 {
                    fields = fields.push(hint("Samples use AAC. Full export keeps audio copy."));
                }
                if let Some(result) = &self.out.sample {
                    fields = fields.push(text(result.clone()).size(14).color(CYAN));
                }
            }
            let video_ai = self.plan().as_ref().is_some_and(ai::uses);
            let preset_matches = |kind| {
                let mut candidate = Panel::default();
                candidate.preset(kind, video_ai, self.range.is_some());
                let p = &candidate.options;
                o.codec == p.codec
                    && o.device == p.device
                    && o.long == p.long
                    && o.fps == p.fps
                    && o.bitrate == p.bitrate
                    && (o.codec == 3 || o.crf == p.crf)
            };
            let mut quick = line("Presets");
            if self.out.has(0, 0) {
                quick = quick
                    .push(choice("Smaller file", Preset(0), preset_matches(0)))
                    .push(choice("High quality", Preset(1), preset_matches(1)));
            }
            if self.out.has(3, 0) {
                quick = quick.push(choice("Master", Preset(2), preset_matches(2)));
            }
            if self
                .out
                .last
                .as_ref()
                .is_some_and(|p| self.out.has(p.codec, p.device))
            {
                quick = quick.push(choice("Reuse last", Preset(3), false));
            }
            if self.out.has(0, 0) || self.out.has(3, 0) || self.out.last.is_some() {
                fields = fields.push(rule()).push(quick);
            }
            if video_ai {
                fields=fields.push(hint("Source timing uses CPU H.264, H.265 or RGB lossless. Choose a fixed rate for hardware or AV1."));
            }
            let mut fps = line("Frame rate");
            for n in [0, 24, 25, 30, 50, 60] {
                fps = fps.push(choice(
                    &if n == 0 {
                        "Original".into()
                    } else {
                        n.to_string()
                    },
                    Fps(n),
                    o.fps == n,
                ));
            }
            let mut codecs = line("Codec");
            for (i, label) in CODECS.iter().enumerate() {
                if (0..4).any(|d| self.out.has(i, d)) {
                    codecs = codecs.push(choice(label, Codec(i), o.codec == i))
                }
            }
            let mut devices = line("Encoder");
            for (d, label) in DEVICES.iter().enumerate() {
                if self.out.has(o.codec, d) {
                    devices = devices.push(choice(label, Device(d), o.device == d))
                }
            }
            fields = fields.push(fps).push(rule()).push(codecs).push(devices);
            if o.device != 0 {
                fields=fields.push(hint("FFmpeg includes this encoder. Export requires compatible hardware and drivers."))
            }
            if o.codec == 3 {
                fields=fields.push(hint("Lossless 8-bit RGB video. Large MP4 files. Some players cannot open this format. Audio settings apply separately."));
            } else {
                if o.device == 0 {
                    fields = fields.push(
                        line("Rate control")
                            .push(choice("Quality", Rate(None), o.bitrate.is_none()))
                            .push(choice(
                                "Bitrate",
                                Rate(Some(o.bitrate.unwrap_or(8000))),
                                o.bitrate.is_some(),
                            )),
                    )
                }
                if let Some(k) = o.bitrate {
                    fields = fields.push(
                        line("Video bitrate")
                            .push(
                                slider(100..=100000, k, |v| Msg::Output(Rate(Some(v))))
                                    .step(100u32),
                            )
                            .push(container(hint(&format!(" {k} kb/s"))).width(105)),
                    )
                } else {
                    fields = fields.push(
                        line("Quality")
                            .push(slider(0..=51, 51 - o.crf, |v| Msg::Output(Quality(51 - v))))
                            .push(container(hint(&format!("  CRF {}", o.crf))).width(90)),
                    )
                }
            }
            if o.codec != 3 {
                fields = fields.push(
                    line("Target size")
                        .push(
                            fields::field("Target MB", &self.out.target)
                                .on_input(|s| Msg::Output(Target(s)))
                                .on_submit(Msg::Output(Fit))
                                .width(125)
                                .padding(7)
                                .size(14),
                        )
                        .push(choice("Set bitrate", Fit, false))
                        .push(hint("Estimate excludes audio")),
                );
            }
            let mut audio = line("Audio").push(choice("AAC 192k", Audio(0), o.audio == 0));
            if self.range.is_none() {
                audio = audio.push(choice("Copy", Audio(1), o.audio == 1))
            }
            fields = fields
                .push(rule())
                .push(audio.push(choice("Mute", Audio(2), o.audio == 2)));
            if self.range.is_some() {
                fields = fields.push(hint("Audio copy is available for full videos only."))
            }
        }
        fields = fields.push(controls::switch(
            "Keep metadata",
            o.metadata,
            Msg::Output(Metadata(!o.metadata)),
        ));
        let mut footer =
            row![choice("Back", Close, false), horizontal_space()].align_y(iced::Center);
        if m.still || self.out.has(o.codec, o.device) {
            footer = footer
                .push(action(
                    "Add to queue",
                    Msg::Batch(batch::Action::Add),
                    false,
                ))
                .push(choice("Save copy", Start, true))
        }
        column![
            export_header,
            rule(),
            container(
                w::scrollable(container(fields.padding(12).max_width(690)).center_x(Fill))
                    .style(fields::scroll)
            )
            .padding(8)
            .width(Fill)
            .height(Fill)
            .style(|_| bg(BG)),
            rule(),
            container(column![hint(&self.status), footer].spacing(5))
                .padding([8, 18])
                .style(|_| bg(BAR))
        ]
        .into()
    }
}

#[test]
fn lossless_rgb_capability() {
    let mut panel = Panel::default();
    panel.available(vec!["libx264".into()]);
    assert!(!panel.has(3, 0));
    panel.options.bitrate = Some(5000);
    panel.available(vec!["libx264rgb".into()]);
    assert_eq!(panel.options.codec, 3);
    assert!(panel.has_selected());
    assert_eq!(panel.options.bitrate, None);
    assert!(!(1..4).any(|device| panel.has(3, device)));
}

#[test]
fn export_budget_checks_bounds() {
    assert_eq!(video_budget("1.5", 12.), Ok(1000));
    assert_eq!(video_budget("1.5", 6.), Ok(2000));
    for bad in ["NaN", "inf", "-1", "0", "0.01", "999999"] {
        assert!(video_budget(bad, 12.).is_err());
    }
    assert!(video_budget("1", 0.).is_err());
}
#[test]
fn export_presets_keep_destination() {
    let mut p = Panel::default();
    p.options.name = "next".into();
    p.options.folder = "here".into();
    p.options.metadata = false;
    p.last = Some(Options {
        audio: 1,
        device: 1,
        bitrate: Some(9000),
        ..Default::default()
    });
    p.preset(3, true, true);
    assert_eq!(
        (p.options.audio, p.options.fps, p.options.bitrate),
        (0, 24, Some(9000))
    );
    p.preset(2, false, false);
    assert_eq!(
        (p.options.device, p.options.codec, p.options.bitrate),
        (0, 3, None)
    );
    p.preset(0, false, false);
    assert_eq!((p.options.long, p.options.crf), (1280, 24));
    p.preset(1, false, false);
    assert_eq!(p.options.long, 0);
    assert_eq!(p.options.name, "next");
    assert_eq!(p.options.folder, "here");
    assert!(!p.options.metadata);
}

#[test]
fn sample_windows_stay_in_trim() {
    assert_eq!(sample_window((2., 9.), 1., 3).unwrap(), (2., 5.));
    assert_eq!(sample_window((2., 9.), 8., 3).unwrap(), (6., 9.));
    assert_eq!(sample_window((2., 9.), 4., 3).unwrap(), (4., 7.));
    assert_eq!(sample_window((2., 9.), 3., 10).unwrap(), (2., 9.));
    assert!(sample_window((1., 1.), 1., 3).is_err());
}
#[test]
fn sample_export_round_trip() {
    let root = std::env::temp_dir().join(format!("pv-sample-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("source.mp4");
    assert!(ff()
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=160x120:r=24:d=4",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=4",
            "-c:v",
            "libx264",
            "-c:a",
            "aac"
        ])
        .arg(&path)
        .status()
        .unwrap()
        .success());
    let m = Media {
        w: 160,
        h: 120,
        duration: 4.,
        still: false,
        path,
    };
    let fix = Fix {
        area: [0.25, 0.25, 0.75, 0.75],
        motion: Default::default(),
        fill: false,
        mask: None,
        white: true,
        rgb: None,
        opacity: 25,
    };
    let (tx, _rx) = sync_channel(128);
    let o = Options {
        name: "reserved".into(),
        audio: 1,
        ..Default::default()
    };
    let Event::Sampled(report) = sample_export(
        m,
        fix.into(),
        o,
        (1., 4.),
        4.,
        tx,
        Default::default(),
        Default::default(),
    )
    .unwrap() else {
        panic!()
    };
    assert!(report.contains("AAC") && report.contains("3.00 s"));
    let dest = PathBuf::from(report.lines().last().unwrap());
    assert!(dest.is_file() && !root.join("reserved.mp4").exists());
    let Event::Loaded(media, _) = load(dest.clone()).unwrap() else {
        panic!()
    };
    assert!((media.duration - 3.).abs() < 0.1);
    let expected = dest.metadata().unwrap().len() as f64 / 1e6 * 4. / 3.;
    assert!(report.contains(&format!("≈ {expected:.2} MB")));
    std::fs::remove_dir_all(root).unwrap();
}

// Progress is a fraction of this job's output duration. The worker clock
// advances only while the encoder is active. Keep one rolling rate per job.
#[derive(Default)]
pub struct Pace {
    at: f32,
    fraction: f32,
    rate: f32,
}
fn span(seconds: f32) -> String {
    let t = seconds.ceil() as u64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{:02}:{:02}", t / 60, t % 60)
    }
}
impl Pace {
    pub fn update(&mut self, p: f32, elapsed: f32, duration: f32) -> String {
        if !p.is_finite()
            || !elapsed.is_finite()
            || !duration.is_finite()
            || duration <= 0.
            || elapsed <= 0.
        {
            return "Starting export…".into();
        }
        if p >= 1. {
            return format!("Finalizing…    /    {} active", span(elapsed));
        }
        let dt = elapsed - self.at;
        if dt >= 1. && p > self.fraction {
            let recent = (p - self.fraction) / dt;
            self.rate = if self.rate > 0. {
                self.rate * 0.6 + recent * 0.4
            } else {
                recent
            };
            self.at = elapsed;
            self.fraction = p;
        }
        let active = format!("{} active", span(elapsed));
        if self.rate <= 0. {
            return format!("{active}    /    Measuring speed…");
        }
        if elapsed - self.at >= 5. {
            return format!("{active}    /    Waiting for the next frame…");
        }
        let speed = self.rate * duration;
        let label = if speed < 0.01 {
            "<0.01×".to_owned()
        } else {
            format!("{speed:.2}×")
        };
        let remaining = (1. - p) / self.rate;
        format!(
            "{label} speed    /    {active}    /    ~{} left",
            span(remaining)
        )
    }
}
#[test]
fn pace_handles_slow_frames_and_resets() {
    let mut x = Pace::default();
    assert!(x.update(0., 0.5, 100.).contains("Measuring"));
    let s = x.update(0.25, 10., 100.);
    assert!(s.contains("2.50×") && s.contains("00:30 left"));
    assert!(x.update(0.25, 16., 100.).contains("Waiting"));
    assert!(x.update(0.50, 20., 100.).contains("00:20 left"));
    assert!(x.update(0.55, 30., 100.).contains("1.70×"));
    assert!(x.update(1., 40., 100.).contains("Finalizing"));
    assert_eq!(span(3661.), "1:01:01");
    assert!(Pace::default().update(0.25, 10., 4.).contains("0.10×"));
}
