#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#[cfg(windows)]
mod access;
mod ai;
mod audio;
mod batch;
mod browser;
mod commands;
mod controls;
mod diagnostics;
mod eco;
mod editor;
mod export_ui;
mod fields;
mod gallery;
mod halo;
mod media;
mod models;
mod motion_ui;
mod opacity_graph;
mod profile;
mod selection;
mod settings;
mod tracking;
use editor::{Edit, Editor, Surface, Tool};
use iced::{
    color, mouse,
    widget::{self as w, button, canvas, column, container, horizontal_space, row, text},
    Color, Element, Fill, Point, Rectangle, Size, Subscription, Theme,
};
use media::*;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{sync_channel, Receiver, SyncSender},
        Arc,
    },
    time::Duration,
};
// Surface colours sampled from the FileCrawler theme reference.
const BG: Color = color!(0x0a0a0c);
const BAR: Color = color!(0x111113);
const ROW: Color = color!(0x1d1c21);
const INK: Color = BG;
const CYAN: Color = color!(0x38eaff);
const TEXT: Color = color!(0xe8e8eb);
const DIM: Color = color!(0xa1a1aa);
const LINE: Color = color!(0x26262b);
const fn cyan_tint(a: f32) -> Color {
    Color { a, ..CYAN }
}
const ACTIVE: Color = ROW;
const HOVER: Color = ROW;

fn workspace_theme() -> Theme {
    Theme::custom(
        "PixelVoid".into(),
        iced::theme::Palette {
            background: BG,
            text: TEXT,
            primary: CYAN,
            success: CYAN,
            danger: color!(0xff8585),
        },
    )
}
fn slider<'a, T: Copy + From<u8> + PartialOrd>(
    range: std::ops::RangeInclusive<T>,
    value: T,
    on_change: impl Fn(T) -> Msg + 'a,
) -> w::Slider<'a, T, Msg> {
    w::slider(range, value, on_change).style(|theme, status| {
        let active = matches!(status, w::slider::Status::Active);
        let mut style =
            w::slider::default(theme, status).with_circular_handle(if active { 5.5 } else { 7. });
        style.rail.backgrounds = (CYAN.into(), color!(0x424248).into());
        style.rail.width = 3.;
        style.handle.background = if active { CYAN } else { TEXT }.into();
        style.handle.border_width = 0.;
        style
    })
}
fn main() -> iced::Result {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == "--diagnostics")
    {
        if diagnostics::run().is_err() {
            std::process::exit(1)
        }
        return Ok(());
    }
    iced::application("PixelVoid", App::dispatch, App::framed)
        .theme(|_| workspace_theme())
        .window(iced::window::Settings {
            icon: iced::window::icon::from_rgba(
                include_bytes!("../packaging/icon.rgba").to_vec(),
                64,
                64,
            )
            .ok(),
            size: Size::new(1160., 730.),
            exit_on_close_request: false,
            min_size: Some(Size::new(820., 520.)),
            ..Default::default()
        })
        .default_font(if cfg!(windows) {
            iced::Font::with_name("Segoe UI")
        } else {
            iced::Font::DEFAULT
        })
        .subscription(App::subscription)
        .run()
}
#[derive(Debug, Clone)]
enum Msg {
    CommandMenu(commands::Action),
    Lama,
    GetLama,
    SkipLama,
    CancelLama,
    Settings(settings::Change),
    Shortcut(char),
    FocusField(bool),
    Batch(batch::Action),
    Output(export_ui::Change),
    Quit,
    Motion(motion_ui::Action),
    DetectHalo,
    Estimate(eco::Mode),
    Clean,
    Heat,
    Channel(usize, u8),
    Custom,
    SaveProfile,
    LoadProfile,
    StopEstimate,
    Mute,
    Volume(u8),
    Screen,
    Step(bool),
    Strip,
    GoTime(f32),
    Speed,
    ImportMask,
    SaveMask,
    Resize(f32, f32),
    Blur,
    RetrySound,
    Sort,
    Layout(bool),
    GalleryScroll(u64, f32, f32),
    SetIn,
    SetOut,
    Full,
    Find(String),
    Filter(u8),
    Previous,
    MoveBox(i32, i32),
    Learn,
    Open(PathBuf),
    Browse,
    Path(String),
    Go,
    Edit(Edit),
    ResizeCorner(selection::Pos),
    Clear,
    Mode(bool),
    White(bool),
    Alpha(u8),
    Show(bool),
    Play,
    Seek(f64),
    Jump,
    Export,
    Cancel,
    Tick,
    Panel,
    Fold(Section),
    Undo,
}
#[derive(Debug, Clone, Copy)]
enum Section {
    Mask,
    Files,
    Repair,
    Trim,
    Detection,
    Timing,
}
struct App {
    sections: [bool; 6],
    commands: commands::Commands,
    frame_index: FrameIndex,
    ask_lama: bool,
    resume_preview: bool,
    pending_lama: bool,
    inference: bool,
    settings: settings::Settings,
    batch: batch::Queue,
    out: export_ui::Panel,
    motion_panel: bool,
    graph_view: opacity_graph::View,
    tracking: bool,
    estimate_index: usize,
    clean: bool,
    heat: bool,
    confidence: Option<(usize, String, w::image::Handle)>,
    audio: audio::Monitor,
    muted: bool,
    volume: u8,
    fullscreen: bool,
    strip: bool,
    strip_stop: Stop,
    strip_rx: Option<Receiver<(f32, Frame)>>,
    tiles: Vec<(f32, w::image::Handle)>,
    learning: bool,
    importing: bool,
    gallery: gallery::Gallery,
    columns: usize,
    narrow: bool,
    precise: Option<f64>,
    range: Option<(f64, f64)>,
    dirs: std::collections::HashSet<PathBuf>,
    query: String,
    filter: u8,
    current: PathBuf,
    history: Vec<PathBuf>,
    drives: Vec<PathBuf>,
    mask: Option<Arc<Mask>>,
    m: Option<Media>,
    img: Option<w::image::Handle>,
    ed: Editor,
    white: bool,
    fill: bool,
    opacity: u8,
    after: bool,
    displayed_repair: bool,
    auto_still: bool,
    rendering: bool,
    play: bool,
    speed: usize,
    at: f32,
    rx: Option<Receiver<Event>>,
    stop: Arc<AtomicBool>,
    status: String,
    browse: bool,
    path: String,
    files: Vec<PathBuf>,
    progress: Option<f32>,
    panel: bool,
}
impl Default for App {
    fn default() -> Self {
        #[cfg_attr(test, allow(unused_mut))]
        let mut a = Self {
            commands: Default::default(),
            frame_index: Default::default(),
            motion_panel: false,
            sections: [false, false, true, false, false, false],
            graph_view: Default::default(),
            ask_lama: false,
            resume_preview: false,
            pending_lama: false,
            inference: false,
            settings: Default::default(),
            out: Default::default(),
            batch: Default::default(),
            tracking: false,
            estimate_index: 0,
            clean: true,
            heat: false,
            confidence: None,
            audio: Default::default(),
            muted: true,
            volume: 65,
            fullscreen: false,
            strip: false,
            strip_stop: Default::default(),
            strip_rx: None,
            tiles: vec![],
            learning: false,
            importing: false,
            gallery: Default::default(),
            columns: 4,
            narrow: false,
            precise: None,
            range: None,
            dirs: Default::default(),
            query: String::new(),
            filter: 0,
            current: PathBuf::new(),
            history: vec![],
            drives: vec![],
            mask: None,
            m: None,
            img: None,
            ed: Editor::default(),
            white: true,
            fill: false,
            opacity: 25,
            after: false,
            displayed_repair: false,
            auto_still: false,
            rendering: false,
            play: false,
            speed: 1,
            at: 0.,
            rx: None,
            stop: Default::default(),
            status: "Ready".into(),
            browse: false,
            path: std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOME"))
                .unwrap_or_default(),
            files: vec![],
            progress: None,
            panel: true,
        };
        #[cfg(not(test))]
        a.load_prefs();
        #[cfg(not(test))]
        if let Some(path) = std::env::args_os().nth(1) {
            a.update(Msg::Open(path.into()))
        }
        a
    }
}
type Tx = SyncSender<Event>;
type Stop = Arc<AtomicBool>;
impl App {
    fn dispatch(&mut self, msg: Msg) -> iced::Task<Msg> {
        let epoch = self.gallery.epoch;
        let task = self.handle_message(msg);
        if self.gallery.epoch != epoch {
            iced::Task::batch([
                task,
                w::scrollable::scroll_to(gallery::scroll_id(), Default::default()),
            ])
        } else {
            task
        }
    }
    fn handle_message(&mut self, msg: Msg) -> iced::Task<Msg> {
        #[cfg(windows)]
        if self.commands.native
            && !matches!(
                msg,
                Msg::CommandMenu(commands::Action::Returned(_))
                    | Msg::Resize(..)
                    | Msg::Blur
                    | Msg::Tick
                    | Msg::Quit
            )
        {
            return iced::Task::none();
        }
        if let Msg::CommandMenu(a) = msg {
            return self.command_action(a);
        }
        if self.commands.open && matches!(msg, Msg::Open(_)) {
            self.commands.open = false;
        }
        if let Msg::FocusField(back) = msg {
            return if back {
                w::focus_previous()
            } else {
                w::focus_next()
            };
        }
        if self.settings.open {
            if matches!(msg, Msg::Quit) {
                self.settings.closing = true;
                self.settings.stop()
            } else {
                self.update(msg)
            }
            if self.settings.closing && !self.settings.busy() {
                return iced::exit();
            }
            return iced::Task::none();
        }
        if self.batch.open {
            if matches!(msg, Msg::Quit) {
                if !self.batch.busy() {
                    return iced::exit();
                }
                self.batch.closing = true;
                self.batch.stop();
            } else {
                self.update(msg)
            }
            if self.batch.closing && !self.batch.busy() {
                return iced::exit();
            }
            return iced::Task::none();
        }
        if matches!(msg, Msg::Quit) {
            if self.progress.is_none() {
                return iced::exit();
            }
            self.out.closing = true;
            self.update(Msg::Cancel);
            return iced::Task::none();
        }
        if self.out.open {
            self.update(msg);
            if self.out.closing && self.progress.is_none() {
                return iced::exit();
            }
            return iced::Task::none();
        }
        if matches!(msg, Msg::Screen)
            || self.fullscreen
                && matches!(msg, Msg::Edit(Edit::Escape) | Msg::Browse | Msg::Open(_))
        {
            self.fullscreen = !self.fullscreen;
            let mode = if self.fullscreen {
                iced::window::Mode::Fullscreen
            } else {
                iced::window::Mode::Windowed
            };
            if matches!(msg, Msg::Browse | Msg::Open(_)) {
                self.update(msg)
            }
            return iced::window::get_latest()
                .and_then(move |id| iced::window::change_mode(id, mode));
        }
        self.update(msg);
        iced::Task::none()
    }
    fn subscription(&self) -> Subscription<Msg> {
        let drops = iced::event::listen_with(|e, _, _| match e {
            #[cfg(windows)]
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::F9),
                ..
            }) => Some(Msg::CommandMenu(commands::Action::Native)),
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),
                modifiers,
                ..
            }) if !modifiers.command() && !modifiers.alt() => {
                Some(Msg::FocusField(modifiers.shift()))
            }
            iced::Event::Window(iced::window::Event::CloseRequested) => Some(Msg::Quit),
            iced::Event::Window(iced::window::Event::Resized(size)) => {
                Some(Msg::Resize(size.width, size.height))
            }
            iced::Event::Window(iced::window::Event::FileDropped(p)) => Some(Msg::Open(p)),
            _ => None,
        });
        let drops = if self.commands.open {
            return Subscription::batch([
                drops,
                iced::event::listen_with(|e, _, _| {
                    use iced::keyboard::{key::Named, Event as K, Key};
                    if let iced::Event::Keyboard(K::KeyPressed {
                        key: Key::Named(k), ..
                    }) = e
                    {
                        return Some(Msg::CommandMenu(match k {
                            Named::Escape | Named::F1 => commands::Action::Toggle,
                            Named::ArrowUp => commands::Action::Cycle(false),
                            Named::ArrowDown => commands::Action::Cycle(true),
                            _ => return None,
                        }));
                    }
                    None
                }),
            ]);
        } else if self.settings.open || self.batch.open || self.browse || self.out.open {
            drops
        } else {
            Subscription::batch([
                drops,
                iced::event::listen_with(|e, _, _| {
                    use iced::keyboard::{key::Named, Event as K, Key};
                    match e {
                        iced::Event::Keyboard(K::KeyPressed { key, modifiers, .. }) => {
                            match key.as_ref() {
                                Key::Character("z") if modifiers.command() => {
                                    Some(if modifiers.shift() {
                                        Msg::Edit(Edit::Redo)
                                    } else {
                                        Msg::Undo
                                    })
                                }
                                Key::Character("y") if modifiers.command() => {
                                    Some(Msg::Edit(Edit::Redo))
                                }
                                Key::Character("m") if modifiers.command() => {
                                    Some(Msg::Motion(motion_ui::Action::Toggle))
                                }
                                Key::Named(Named::ArrowLeft) if modifiers.command() => {
                                    Some(Msg::Motion(motion_ui::Action::JumpLevel(false)))
                                }
                                Key::Named(Named::ArrowRight) if modifiers.command() => {
                                    Some(Msg::Motion(motion_ui::Action::JumpLevel(true)))
                                }
                                Key::Named(Named::ArrowUp) if modifiers.command() => {
                                    Some(Msg::Motion(motion_ui::Action::NudgeLevel(true)))
                                }
                                Key::Named(Named::ArrowDown) if modifiers.command() => {
                                    Some(Msg::Motion(motion_ui::Action::NudgeLevel(false)))
                                }
                                Key::Named(Named::F1) => {
                                    Some(Msg::CommandMenu(commands::Action::Toggle))
                                }
                                Key::Named(Named::F10) if !modifiers.shift() => {
                                    Some(Msg::CommandMenu(commands::Action::Frame))
                                }
                                Key::Named(Named::F2) => Some(Msg::Show(false)),
                                Key::Named(Named::F3) => Some(Msg::Show(true)),
                                Key::Named(Named::F4) if !modifiers.alt() => {
                                    Some(Msg::Edit(Edit::Compare))
                                }
                                Key::Named(Named::F6) => Some(Msg::Panel),
                                Key::Named(Named::F8) => Some(Msg::Export),
                                Key::Named(Named::F11) => Some(Msg::Screen),
                                Key::Named(Named::Space) => Some(Msg::Play),
                                Key::Character(",") => Some(Msg::Step(false)),
                                Key::Character(".") => Some(Msg::Step(true)),
                                Key::Character("0") => Some(Msg::Edit(Edit::Fit)),
                                Key::Character("o") => Some(Msg::Edit(Edit::Peek(true))),
                                Key::Character(c)
                                    if !modifiers.command() && !modifiers.alt() && c.len() == 1 =>
                                {
                                    Some(Msg::Shortcut(c.chars().next()?))
                                }
                                Key::Named(Named::Delete) => Some(Msg::Edit(Edit::Delete)),
                                Key::Named(Named::Escape) => Some(Msg::Edit(Edit::Escape)),
                                Key::Named(Named::Enter) => Some(Msg::Edit(Edit::Finish)),
                                Key::Named(Named::ArrowLeft) => Some(Msg::MoveBox(-1, 0)),
                                Key::Named(Named::ArrowRight) => Some(Msg::MoveBox(1, 0)),
                                Key::Named(Named::ArrowUp) => Some(Msg::MoveBox(0, -1)),
                                Key::Named(Named::ArrowDown) => Some(Msg::MoveBox(0, 1)),
                                _ => None,
                            }
                        }
                        iced::Event::Keyboard(K::KeyReleased { key, .. })
                            if matches!(key.as_ref(), Key::Character("o")) =>
                        {
                            Some(Msg::Edit(Edit::Peek(false)))
                        }
                        iced::Event::Window(iced::window::Event::Unfocused) => Some(Msg::Blur),
                        _ => None,
                    }
                }),
            ])
        };
        if self.settings.busy()
            || (!self.settings.open
                && (self.batch.busy()
                    || self.rx.is_some()
                    || self.gallery.rx.is_some()
                    || self.strip_rx.is_some()))
        {
            Subscription::batch([
                drops,
                iced::time::every(Duration::from_millis(if self.play {
                    (500.
                        / (self.settings.saved.review_rate as f32 * [0.5, 1., 1.5, 2.][self.speed]))
                        .clamp(8., 24.) as u64
                } else {
                    75
                }))
                .map(|_| Msg::Tick),
            ])
        } else {
            drops
        }
    }
    fn cancel(&mut self) {
        self.audio = Default::default();
        self.rendering = false;
        self.learning = false;
        self.inference = false;
        self.tracking = false;
        self.stop.store(true, Ordering::Relaxed);
        self.rx = None;
        self.play = false
    }
    fn job(&mut self, work: impl FnOnce(Tx, Stop) -> Result<Event, String> + Send + 'static) {
        self.cancel();
        self.stop = Default::default();
        let stop = self.stop.clone();
        let (tx, rx) = sync_channel(2);
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = work(tx.clone(), stop).unwrap_or_else(Event::Error);
            let _ = tx.send(result);
        });
    }
    fn treatment(&self) -> selection::Treatment {
        self.ed
            .current()
            .and_then(|r| r.treatment)
            .unwrap_or(selection::Treatment {
                ai: false,
                rgb: None,
                white: self.white,
                fill: self.fill,
                opacity: self.opacity,
                feather: self.ed.feather,
            })
    }
    fn fix(&self) -> Option<Fix> {
        Some(Fix {
            motion: self.ed.current()?.motion.clone(),
            rgb: self.treatment().rgb,
            area: area(self.ed.current()?.at(self.at), self.m.as_ref()?),
            mask: self.mask.clone(),
            opacity: self.treatment().opacity,
            white: self.treatment().white,
            fill: self.treatment().fill,
        })
    }
    fn can_learn(&self) -> bool {
        self.ed.hist.now.regions.len() == 1
            && self
                .ed
                .current()
                .is_some_and(|r| r.pixels.is_none() && !r.motion.timed())
            && self.treatment().feather == 0
    }
    fn plan(&self) -> Option<Plan> {
        Some(Plan {
            base: self.fix()?,
            regions: self.ed.hist.now.regions.clone(),
            feather: self.treatment().feather as u32,
            compare: self.ed.compare,
        })
    }
    fn cursor(&self, t: f32) -> f64 {
        self.precise.filter(|&p| p as f32 == t).unwrap_or(t as f64)
    }
    fn render(&mut self, play: bool) {
        if let Some(m) = self.m.clone() {
            let f = if self.after { self.plan() } else { None };
            let t = if self.at >= m.duration && self.precise.is_none() {
                (m.duration - 0.05).max(0.)
            } else {
                self.at
            };
            if let Some(plan) = f.as_ref().filter(|p| ai::uses(p)) {
                if !models::path(&models::folder(&self.settings.saved.folder)).is_file() {
                    self.resume_preview = true;
                    self.ask_lama = true;
                    self.after = false;
                    self.ed.compare = false;
                    return;
                }
                let plan = plan.clone();
                self.status = "Restoring with LaMa…".into();
                if play && !m.still {
                    self.status =
                        "LaMa preview is frame by frame. Play Original or export the clip.".into();
                    return;
                }
                let t = self.cursor(t);
                self.job(move |tx, stop| ai::still_at(m, plan, t, tx, stop));
                self.inference = true;
                self.rendering = true;
                return;
            }
            self.status = "Rendering preview…".into();
            let speed = [0.5, 1., 1.5, 2.][self.speed];
            let t = self.cursor(t);
            let prefs = &self.settings.saved;
            let (fps, edge) = (prefs.review_rate, prefs.review_edge);
            self.job(move |tx, stop| review(m, f, t, play, speed, fps, edge, tx, stop));
            self.rendering = true;
            self.play = play;
        }
    }
    fn sound(&mut self, t: f64) {
        if self.play && (!self.muted || self.audio.started) {
            if let Some(m) = &self.m {
                self.audio
                    .volume
                    .store(if self.muted { 0 } else { self.volume }, Ordering::Relaxed);
                self.audio.frame(
                    m,
                    t,
                    [0.5, 1., 1.5, 2.][self.speed],
                    self.settings.saved.review_rate,
                    self.stop.clone(),
                )
            }
        }
    }
    fn handle(f: Frame) -> w::image::Handle {
        let mut rgba = Vec::with_capacity(f.2.len() / 3 * 4);
        for p in f.2.chunks_exact(3) {
            rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
        w::image::Handle::from_rgba(f.0, f.1, rgba)
    }
    fn update(&mut self, msg: Msg) {
        use Msg::*;
        if let Resize(w, h) = msg {
            let cols = (((w - 210.) / 205.) as usize).clamp(2, 6);
            let changed = cols != self.columns;
            self.columns = cols;
            self.gallery.resize(cols, h, changed, &self.dirs);
            self.narrow = w < 960.;
        }
        if matches!(msg, Blur) {
            self.ed.leave_window();
            if self.play {
                self.cancel();
                self.status = "Paused while PixelVoid is in the background".into();
            }
            return;
        }
        if self.progress.is_some()
            && !matches!(msg, Tick | Cancel | Output(export_ui::Change::Pause))
        {
            return;
        }
        if self.settings.open {
            match msg {
                Tick => {
                    self.settings.tick();
                    if self.pending_lama
                        && !self.settings.busy()
                        && !self.settings.closing
                        && self.settings.downloaded
                    {
                        self.pending_lama = false;
                        self.settings.open = false;
                        if self.resume_preview {
                            self.resume_preview = false;
                            self.update(Show(true))
                        } else {
                            self.update(Lama)
                        }
                    }
                }
                Settings(c) => {
                    if matches!(c, settings::Change::Back) {
                        self.resume_preview = false;
                        self.pending_lama = false;
                    }
                    self.settings_change(c)
                }
                Open(p) => self.settings_drop(p),
                _ => {}
            }
            return;
        }
        if self.ask_lama && !matches!(msg, GetLama | SkipLama | CancelLama | Tick) {
            return;
        }
        if self.batch.open {
            match &msg {
                Tick => {
                    self.batch_tick();
                    self.gallery.receive();
                    return;
                }
                Open(p) if !p.is_dir() => {
                    self.batch_drop(p.clone());
                    return;
                }
                Batch(_) | Resize(..) => {}
                Open(_) | Find(_) | Path(_) | Go | Previous | Sort | Layout(_)
                | GalleryScroll(..)
                    if self.batch.picking => {}
                _ => return,
            }
        }
        if self.out.open && !matches!(msg, Batch(_) | Output(_) | Tick | Cancel | Resize(..)) {
            if !self.browse
                || !matches!(
                    msg,
                    Previous
                        | Find(_)
                        | Path(_)
                        | Go
                        | Open(_)
                        | Sort
                        | Layout(_)
                        | GalleryScroll(..)
                )
            {
                return;
            }
            if let Open(ref p) = msg {
                if !p.is_dir() {
                    self.status = "Select a folder".into();
                    return;
                }
            }
        }
        match msg {
            CommandMenu(_) | Quit | Blur => {}
            RetrySound => {
                if self.play {
                    self.muted = false;
                    self.render(true);
                }
            }
            GetLama => {
                self.ask_lama = false;
                self.pending_lama = true;
                self.settings_change(settings::Change::Open);
                self.settings.download_lama()
            }
            SkipLama => {
                self.ask_lama = false;
                if self.resume_preview {
                    let mut scene = self.ed.hist.now.clone();
                    for r in &mut scene.regions {
                        if let Some(t) = r.treatment.as_mut().filter(|t| t.ai) {
                            r.motion.poses = Default::default();
                            r.motion.temporal = false;
                            t.ai = false;
                            t.fill = true;
                        }
                    }
                    self.ed.hist.commit(scene);
                    self.resume_preview = false;
                    self.edited();
                } else {
                    self.update(Mode(true))
                }
            }
            CancelLama => {
                self.resume_preview = false;
                self.ask_lama = false;
            }
            Lama => {
                self.resume_preview = false;
                if self.m.is_none() || self.ed.current().is_none() {
                    self.status = "Select part of the image or video first".into();
                    return;
                }
                if !models::path(&models::folder(&self.settings.saved.folder)).is_file() {
                    self.ask_lama = true;
                    return;
                }
                let mut scene = self.ed.hist.now.clone();
                let mut t = self.treatment();
                t.ai = true;
                t.fill = false;
                let selected = &mut scene.regions[scene.active];
                selected.treatment = Some(t);
                selected.motion.reference = None;
                selected.motion.clear_alignment();
                selected.motion.temporal = false;
                self.ed.hist.commit(scene);
                self.mask = None;
                self.confidence = None;
                self.heat = false;
                self.update(Show(true))
            }
            Settings(c) => self.settings_change(c),
            FocusField(_) => {}
            Shortcut(c) => self.shortcut(c),
            Batch(a) => self.batch_action(a),
            Output(c) => self.change_output(c),
            Motion(action) => self.motion_action(action),
            Mute => {
                self.muted = !self.muted;
                if self.muted {
                    self.audio.volume.store(0, Ordering::Relaxed)
                }
            }
            Volume(v) => {
                self.volume = v;
                self.muted = false;
                self.audio.volume.store(v, Ordering::Relaxed)
            }
            Screen => {}
            GoTime(t) => {
                self.precise = None;
                self.at = t;
                self.render(false)
            }
            Step(forward) => {
                if let Some(m) = self.m.clone().filter(|m| !m.still) {
                    let at = self.cursor(self.at);
                    let plan = if self.after { self.plan() } else { None };
                    let index = self.frame_index.clone();
                    self.status = "Seeking source frame…".into();
                    self.job(move |tx, stop| {
                        let t = index.step(&m, at, forward, &stop)?;
                        if stop.load(Ordering::Relaxed) {
                            return Ok(Event::End);
                        }
                        if plan.as_ref().is_some_and(ai::uses) {
                            ai::still_at(m, plan.unwrap(), t, tx, stop)
                        } else {
                            preview_at(m, plan, t, false, 1., tx, stop)
                        }
                    });
                }
            }
            Strip => {
                self.strip = !self.strip;
                if self.strip && self.tiles.is_empty() && self.strip_rx.is_none() {
                    if let Some(m) = self.m.clone() {
                        let (tx, rx) = sync_channel(2);
                        self.strip_rx = Some(rx);
                        self.strip_stop = Default::default();
                        let stop = self.strip_stop.clone();
                        std::thread::spawn(move || timeline(m, tx, stop));
                    }
                }
            }
            StopEstimate => {
                if self.learning {
                    self.cancel();
                    self.status = "Scan cancelled".into()
                }
            }
            LoadProfile => {
                self.filter = 3;
                self.update(Browse);
                self.status = "Choose a matching .pvoid profile".into()
            }
            SaveProfile => {
                if let Some(m) = self.m.clone() {
                    let mut scene = self.ed.hist.now.clone();
                    let legacy = self.mask.clone();
                    self.status = "Saving profile…".into();
                    self.job(move |_, _| {
                        if let Some(mask) = legacy {
                            scene.regions[0].pixels = Some(mask.bitmap()?);
                        }
                        profile::save(&m, &scene)
                    });
                }
            }
            DetectHalo => {
                if let (Some(m), Some(mut r)) = (self.m.clone(), self.ed.current().cloned()) {
                    if r.motion.timed() || !r.motion.source_keys.is_empty() {
                        self.status = "Detect edges before tracking or setting timing.".into();
                        return;
                    }
                    let at = self.cursor(self.at);
                    r.treatment = Some(self.treatment());
                    self.estimate_index = self.ed.hist.now.active;
                    self.status = "Looking for shadows and outlines…".into();
                    self.job(move |_, stop| halo::scan(&m, at, r, stop));
                    self.learning = true;
                }
            }
            Estimate(mode) => {
                if let (Some(m), Some(region)) = (self.m.clone(), self.ed.current().cloned()) {
                    if region.motion.timed() {
                        self.status =
                            "Estimate on a fixed region before setting motion or timing".into();
                        return;
                    }
                    if mode == eco::Mode::Pair && self.ed.hist.now.regions.len() >= 24 {
                        self.status = "Two-colour detection needs one free region.".into();
                        return;
                    }
                    let clean = self.clean;
                    self.estimate_index = self.ed.hist.now.active;
                    self.status = "Estimating overlay from the selection and its border…".into();
                    self.heat = false;
                    self.job(move |tx, stop| {
                        eco::estimate(&m, region, mode, clean, &stop, Some(&tx))
                    });
                    self.learning = true;
                }
            }
            Clean => self.clean = !self.clean,
            Heat => {
                self.heat = !self.heat;
                if self.heat && self.after {
                    self.update(Show(false))
                }
            }
            ImportMask => {
                self.update(Browse);
                self.importing = true;
                self.filter = 2;
                self.refresh_items();
                self.status = "Choose a same-size PNG mask (white selects)".into()
            }
            SaveMask => {
                if let Some(m) = self.m.clone() {
                    let mut r = self.ed.hist.now.regions.clone();
                    for a in &mut r {
                        a.bounds = a.at(self.at)
                    }
                    if !r.is_empty() {
                        self.status = "Saving selection mask…".into();
                        self.job(move |_, _| save_selection(&m, &r));
                    }
                }
            }
            Edit(e) => self.edit(e),
            ResizeCorner(anchor) => self.ed.resize(anchor),
            Learn => {
                if !self.can_learn() {
                    self.status = "Learning needs one plain rectangle without feathering".into();
                    return;
                }
                self.ed.compare = false;
                self.ed.original = None;
                if self.mask.take().is_some() {
                    self.after = false;
                    self.render(false);
                    return;
                }
                if let (Some(m), Some(f)) = (self.m.clone(), self.fix()) {
                    self.status = "Estimating logo shape from 12 frames…".into();
                    self.job(move |_, stop| learn(m, f, stop));
                    self.learning = true;
                } else {
                    self.status = "Draw a box around the logo first".into()
                }
            }
            Resize(..) => {}
            Sort => {
                self.gallery.newest = !self.gallery.newest;
                self.refresh_items()
            }
            Layout(list) => {
                self.gallery.list = list;
                self.gallery.rewind(self.columns, &self.dirs);
            }
            GalleryScroll(epoch, y, h) => {
                self.gallery.scroll(epoch, y, h, self.columns, &self.dirs)
            }
            SetIn | SetOut => {
                if let Some(m) = &self.m {
                    let (a, b) = self.range.unwrap_or((0., m.duration as f64));
                    let at = self.cursor(self.at).clamp(0., m.duration as f64);
                    let clip = if matches!(msg, SetIn) {
                        (at, b)
                    } else {
                        (a, at)
                    };
                    if clip.1 - clip.0 >= 0.1 - 1e-9 {
                        self.range = Some(clip);
                        self.status = "Export range updated".into()
                    } else {
                        self.status = "Set the end at least 0.1 seconds after the start".into()
                    }
                }
            }
            Full => {
                self.range = None;
                self.status = "Full video selected".into()
            }
            Find(q) => {
                self.query = q;
                self.refresh_items()
            }
            Filter(n) => {
                self.filter = n;
                self.refresh_items()
            }
            Previous => {
                if let Some(p) = self.history.pop() {
                    let len = self.history.len();
                    self.update(Open(p));
                    self.history.truncate(len);
                }
            }
            MoveBox(horizontal, vertical) => {
                let mut next = self.ed.hist.now.clone();
                if let (Some(m), Some(r)) = (&self.m, next.regions.get_mut(next.active)) {
                    let mut f = self.fix().unwrap();
                    f.area = browser::nudge(f.area, m.w, m.h, horizontal, vertical);
                    let b = f.bounds(m);
                    if b != r.at(self.at) {
                        if !r.relocate(self.at, b) {
                            self.status = "Remove a keyframe before adding another.".into();
                            return;
                        }
                        self.ed.hist.commit(next);
                        self.edited()
                    }
                }
            }
            Fold(group) => {
                let open = &mut self.sections[group as usize];
                *open = !*open;
            }
            Panel => self.panel = !self.panel,
            Browse => {
                self.cancel();
                self.browse = !self.browse;
                if !self.browse && self.filter == 3 {
                    self.filter = 0;
                }
                self.importing = false;
                self.ed.abort();
                self.gallery.reset();
                if self.browse {
                    if !std::path::Path::new(&self.path).is_dir() {
                        self.path = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into())
                    }
                    self.update(Go)
                }
            }
            Path(p) => self.path = p,
            Go => self.update(Open(self.path.trim().trim_matches('"').into())),
            Open(p) => {
                if p.is_dir() {
                    self.gallery.reset();
                    if self.current != p && !self.current.as_os_str().is_empty() {
                        self.history.push(self.current.clone());
                    }
                    if self.drives.is_empty() {
                        self.drives = ('C'..='Z')
                            .map(|d| PathBuf::from(format!("{d}:\\")))
                            .filter(|p| p.is_dir())
                            .collect();
                    }
                    self.query.clear();
                    self.current = p.clone();
                    self.path = p.display().to_string();
                    self.browse = true;
                    let Ok(list) = std::fs::read_dir(p) else {
                        self.files.clear();
                        self.dirs.clear();
                        self.status = "Cannot read this folder".into();
                        return;
                    };
                    self.dirs.clear();
                    self.files.clear();
                    for entry in list.flatten() {
                        let path = entry.path();
                        let directory = entry
                            .file_type()
                            .map(|ft| ft.is_dir() || (ft.is_symlink() && path.is_dir()))
                            .unwrap_or(false);
                        if directory {
                            self.dirs.insert(path.clone());
                        }
                        if directory || browser::visible(&path, false, 0, "") {
                            self.files.push(path);
                        }
                    }
                    self.files.sort_by_cached_key(|p| {
                        (
                            !self.dirs.contains(p),
                            p.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_lowercase(),
                        )
                    });
                    self.refresh_items();
                    self.status = if self.out.open {
                        "Choose an output folder"
                    } else if self.filter == 3 {
                        "Choose a profile for the open media"
                    } else if self.importing {
                        "Choose a same-size PNG mask (white selects)"
                    } else {
                        "Choose a file or paste a path"
                    }
                    .into();
                } else if p.is_file() {
                    self.browse = false;
                    self.gallery.reset();
                    if profile::is_profile(&p) && !self.importing {
                        self.filter = 0;
                        if let Some(m) = self.m.clone() {
                            self.status = "Reading profile…".into();
                            self.job(move |_, _| profile::load(&m, &p));
                        } else {
                            self.status = "Open media before loading a profile".into()
                        }
                        return;
                    }
                    if self.filter == 3 {
                        self.filter = 0
                    }
                    if self.importing {
                        self.importing = false;
                        if let Some(m) = self.m.clone() {
                            self.status = "Reading mask…".into();
                            self.job(move |_, _| read_selection(&m, p));
                        }
                        return;
                    }
                    self.status = "Opening media…".into();
                    self.path = p.parent().unwrap().display().to_string();
                    self.job(move |_, _| load(p));
                } else {
                    self.status = "File or folder not found".into()
                }
            }
            Tick => {
                self.gallery.receive();
                if let Some(rx) = &self.strip_rx {
                    match rx.try_recv() {
                        Ok((t, f)) => self.tiles.push((t, Self::handle(f))),
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            self.strip_rx = None;
                            if self.tiles.is_empty() {
                                self.status = "Timeline thumbnails unavailable".into()
                            }
                        }
                        _ => {}
                    }
                }
                let Some(rx) = &self.rx else { return };
                let ev = match rx.try_recv() {
                    Ok(e) => e,
                    Err(std::sync::mpsc::TryRecvError::Empty) => return,
                    Err(_) => Event::Error("Processing stopped".into()),
                };
                if matches!(ev, Event::Frame(..) | Event::Pair(..)) && !self.play {
                    if let Some(m) = self.m.as_mut() {
                        self.frame_index.extend_duration(m);
                    }
                }
                match ev {
                    Event::Tracking(t) => {
                        self.status = format!("Tracking   /   {:.2} s", t as f32 / 1000.)
                    }
                    Event::VisibilityProgress(n) => {
                        self.status = format!("Checking visibility   /   {n} frames")
                    }
                    Event::Halo(r, n) => {
                        self.cancel();
                        let mut next = self.ed.hist.now.clone();
                        let i = self.estimate_index;
                        if i < next.regions.len() {
                            next.regions[i] = r;
                            next.active = i;
                            if next
                                .regions
                                .iter()
                                .filter_map(|r| r.pixels.as_ref())
                                .map(|b| b.data.len())
                                .sum::<usize>()
                                > 16_000_000
                            {
                                self.status = "Mask budget exceeded (16 MP)".into();
                                return;
                            }
                            self.ed.hist.commit(next);
                            self.edited();
                            self.status = format!(
                                "Added {n} edge pixels. Check the mask and undo if needed."
                            );
                        }
                    }
                    Event::Hidden(gaps) => {
                        let mut next = self.ed.hist.now.clone();
                        let i = self.estimate_index;
                        self.cancel();
                        if let Some(r) = next.regions.get_mut(i) {
                            r.motion.gaps = gaps;
                            next.active = i;
                            self.ed.hist.commit(next);
                            self.edited();
                            self.motion_panel = true;
                            self.status =
                                "Hidden intervals skipped. Review in Compare or undo the scan."
                                    .into()
                        }
                    }
                    Event::Fades(_) | Event::Mixed(_, _) => {
                        let (gaps, keys) = match ev {
                            Event::Fades(keys) => (None, keys),
                            Event::Mixed(gaps, keys) => (Some(gaps), keys),
                            _ => unreachable!(),
                        };
                        let mut next = self.ed.hist.now.clone();
                        let i = self.estimate_index;
                        self.cancel();
                        if let Some(r) = next.regions.get_mut(i) {
                            if !r.motion.levels.is_empty() {
                                self.status = "Existing opacity keys kept.".into();
                                return;
                            }
                            let count = keys.len();
                            let mixed = gaps.is_some();
                            if let Some(spans) = gaps {
                                r.motion.gaps = spans;
                            }
                            r.motion.levels = Arc::new(keys);
                            r.motion.temporal = false;
                            next.active = i;
                            self.ed.hist.commit(next);
                            self.edited();
                            self.motion_panel = true;
                            self.status = if mixed {
                                format!("Added {count} opacity keys and updated skips. Review in Compare.")
                            } else {
                                format!("Added {count} opacity keys. Review in Compare or undo the scan.")
                            };
                        }
                    }
                    Event::Tracked(motion, why) => {
                        let mut next = self.ed.hist.now.clone();
                        let i = self.estimate_index;
                        if let Some(r) = next.regions.get_mut(i) {
                            next.active = i;
                            r.motion = motion;
                            let count = if r.motion.source_keys.is_empty() {
                                r.motion.keys.len()
                            } else {
                                r.motion.source_keys.len()
                            };
                            self.ed.hist.commit(next);
                            self.edited();
                            self.motion_panel = true;
                            self.ed.tool = Tool::Move;
                            self.status =
                                format!("{why}   /   {count} keys. Review the path before export.");
                        } else {
                            self.cancel()
                        }
                    }
                    Event::Sampling(i, n) => {
                        self.status = format!("Estimating overlay   /   Sample {i} of {n}")
                    }
                    Event::Profile(scene) => {
                        self.graph_view = Default::default();
                        self.motion_panel = scene.regions.iter().any(|r| r.motion.timed());
                        self.ed.hist.commit(scene);
                        self.edited();
                        self.status =
                            "Profile applied. Undo restores the previous selection.".into()
                    }
                    Event::Estimated(e) => {
                        let i = self.estimate_index;
                        let mut scene = self.ed.hist.now.clone();
                        if i >= scene.regions.len() {
                            self.cancel();
                            return;
                        }
                        let bmp = e.region.pixels.as_ref().unwrap();
                        let total: usize = scene
                            .regions
                            .iter()
                            .enumerate()
                            .filter(|(j, _)| *j != i)
                            .filter_map(|(_, r)| r.pixels.as_ref())
                            .map(|b| b.data.len())
                            .sum();
                        let extra = e.second.as_ref().and_then(|r| r.pixels.as_ref());
                        if total + bmp.data.len() + extra.map_or(0, |b| b.data.len()) > 16_000_000 {
                            self.cancel();
                            self.status = "Estimated mask exceeds the 16 MP budget".into();
                            return;
                        }
                        let mut rgba = Vec::with_capacity(bmp.data.len() * 4);
                        for (j, (&v, &q)) in bmp.data.iter().zip(&e.confidence).enumerate() {
                            let v = v.max(extra.map_or(0, |b| b.data[j]));
                            rgba.extend_from_slice(&[255 - q, q, 72, if v == 0 { 0 } else { 205 }]);
                        }
                        let map = w::image::Handle::from_rgba(bmp.w, bmp.h, rgba);
                        let mut summary = format!(
                            "Fit {}%   /   {} sample{}",
                            e.score,
                            e.samples,
                            if e.samples == 1 { "" } else { "s" }
                        );
                        scene.active = i;
                        scene.regions[i] = e.region;
                        if let Some(second) = e.second {
                            scene.regions.insert(i + 1, second);
                            summary.push_str(" · Two masks. Use Next to edit the second.");
                        }
                        self.after = false;
                        self.ed.hist.commit(scene);
                        self.edited();
                        self.confidence = Some((i, summary, map));
                        self.update(Show(true))
                    }
                    Event::Imported(r) => {
                        self.cancel();
                        self.edit(editor::Edit::Imported(r))
                    }
                    Event::Learned(mask) => {
                        self.mask = Some(mask);
                        self.after = true;
                        self.render(false)
                    }
                    Event::Loaded(m, f) => {
                        self.displayed_repair = false;
                        self.frame_index = Default::default();
                        self.strip_stop.store(true, Ordering::Relaxed);
                        self.tiles.clear();
                        self.strip = false;
                        self.strip_rx = None;
                        self.ed.abort();
                        self.range = None;
                        self.mask = None;
                        self.img = Some(Self::handle(f));
                        // A fresh still has no measured alpha or colour. Applying
                        // inverse blending to its whole box crushes dark detail.
                        self.fill = m.still;
                        self.auto_still = m.still;
                        self.m = Some(m);
                        self.precise = None;
                        self.at = 0.;
                        self.ed = Editor::default();
                        self.ed.opacity = self.settings.saved.opacity;
                        self.ed.radius = self.settings.saved.radius;
                        self.motion_panel = false;
                        self.graph_view = Default::default();
                        self.confidence = None;
                        self.heat = false;
                        self.after = false;
                        self.rx = None;
                        self.status = "Drag on the image to select a region".into()
                    }
                    Event::Pair(a, b, t) => {
                        self.displayed_repair = true;
                        self.precise = Some(t);
                        self.sound(t);
                        self.ed.original = Some(Self::handle(a));
                        self.img = Some(Self::handle(b));
                        self.at = t as f32;
                        self.status = if self.ed.split {
                            "Original left   /   Restored right   /   Drag to pan"
                        } else {
                            "Original left   /   Restored right   /   Drag to compare"
                        }
                        .into()
                    }
                    Event::Frame(f, t) => {
                        self.displayed_repair = self.after;
                        self.precise = Some(t);
                        self.sound(t);
                        self.img = Some(Self::handle(f));
                        self.at = t as f32;
                        self.status = if self.play {
                            if self.muted {
                                "Playing muted"
                            } else {
                                "Playing"
                            }
                        } else if self.after {
                            "Preview ready. Choose Export copy to save, or Original to edit."
                        } else {
                            "Drag over the watermark, then choose Remove."
                        }
                        .into()
                    }
                    Event::End => {
                        if self.play {
                            self.status = "Playback finished".into();
                            if let Some(m) = &self.m {
                                self.precise = None;
                                self.at = m.duration;
                            }
                        }
                        self.cancel()
                    }
                    Event::Sampled(report) => {
                        self.progress = None;
                        self.cancel();
                        self.out.sample = Some(report);
                        self.status = "Sample saved. Full export settings are unchanged.".into();
                    }
                    Event::Saved(p) => {
                        self.out.open = false;
                        self.progress = None;
                        self.cancel();
                        self.status = format!("Saved   {}", p.display())
                    }
                    Event::Encoders(names) => {
                        self.cancel();
                        self.out.available(names);
                        self.status = if self.out.has_selected() {
                            "Existing files are never replaced."
                        } else {
                            "No supported video encoder found in FFmpeg."
                        }
                        .into()
                    }
                    Event::Paused(held) => {
                        self.status = if held {
                            "Export paused"
                        } else {
                            "Resuming export…"
                        }
                        .into()
                    }
                    Event::Progress(p, bytes, elapsed, duration) => {
                        self.progress = Some(p);
                        if !self.out.pause.load(Ordering::Relaxed)
                            && !self.stop.load(Ordering::Relaxed)
                        {
                            self.status = self.out.pace.update(p, elapsed, duration);
                            if p >= 0.02 && p < 1. {
                                if bytes > 0 {
                                    self.status +=
                                        &format!("    /    ~{:.1} MB total", bytes as f32 / 1e6 / p)
                                }
                            }
                        }
                    }
                    Event::Error(e) => {
                        if self.rendering || self.inference {
                            self.after = self.displayed_repair;
                            self.ed.compare = false;
                            self.ed.original = None;
                            self.ed.abort();
                        }
                        self.cancel();
                        self.progress = None;
                        self.status = e
                    }
                }
            }
            Undo => {
                if self.ed.hist.travel(false) {
                    self.edited()
                }
            }
            Clear => {
                if self.ed.current().is_some() {
                    self.ed.hist.commit(Default::default());
                    self.edited()
                }
            }
            Mode(_) | White(_) | Alpha(_) | Custom | Channel(_, _) => {
                self.auto_still = false;
                self.heat = false;
                self.confidence = None;
                if self.learning {
                    self.cancel();
                    self.status = "Learning cancelled after settings change".into()
                }
                self.ed.compare = false;
                self.ed.original = None;
                let mut new = self.treatment();
                match msg {
                    Custom => {
                        self.mask = None;
                        new.rgb = if new.rgb.is_none() {
                            Some(new.color())
                        } else {
                            None
                        };
                    }
                    Channel(i, x) => {
                        self.mask = None;
                        let mut c = new.color();
                        c[i] = x;
                        new.rgb = Some(c);
                        new.white = c == [255; 3];
                    }
                    Mode(x) => {
                        new.ai = false;
                        self.mask = None;
                        new.fill = x
                    }
                    White(x) => {
                        self.mask = None;
                        new.rgb = None;
                        new.white = x
                    }
                    Alpha(x) => new.opacity = x,
                    _ => {}
                }
                let idx = self.ed.hist.now.active;
                if matches!(msg, Mode(_))
                    && self.ed.current().is_some_and(|r| {
                        r.motion.reference.is_some()
                            || !r.motion.poses.is_empty()
                            || r.treatment.is_some_and(|t| t.ai)
                    })
                {
                    let mut next = self.ed.hist.now.clone();
                    if self.treatment().ai {
                        next.regions[idx].motion.temporal = false;
                    }
                    next.regions[idx].motion.poses = Default::default();
                    next.regions[idx].motion.reference = None;
                    next.regions[idx].motion.clear_alignment();
                    next.regions[idx].treatment = Some(new);
                    self.ed.hist.commit(next);
                } else if let Some(r) = self.ed.hist.now.regions.get_mut(idx) {
                    if !new.fill && (new.feather > 0 || r.pixels.is_some()) {
                        r.motion.temporal = false;
                    }
                    r.treatment = Some(new)
                } else {
                    self.white = new.white;
                    self.fill = new.fill;
                    self.opacity = new.opacity
                }
                if self.after {
                    self.after = false;
                    self.render(false);
                    self.status = "Settings changed. Select Remove to update the preview.".into()
                }
            }
            Show(x) => {
                if x && self.ed.current().is_none() {
                    self.status = "Select a region first".into();
                    return;
                }
                self.ed.abort();
                self.ed.compare = false;
                self.ed.original = None;
                self.after = x;
                if x {
                    self.heat = false;
                }
                self.render(false)
            }
            Speed => {
                self.speed = (self.speed + 1) % 4;
                if self.play {
                    self.render(true)
                }
            }
            Play => {
                if self.m.as_ref().is_none_or(|m| m.still) {
                    return;
                }
                if self.play {
                    self.cancel();
                    self.status = "Paused".into()
                } else {
                    if self.m.as_ref().is_some_and(|m| self.at >= m.duration) {
                        self.precise = None;
                        self.at = 0.
                    }
                    self.render(true)
                }
            }
            Seek(t) => {
                self.precise = self.m.as_ref().filter(|m| t < m.duration as f64).map(|_| t);
                self.cancel();
                self.at = t as f32
            }
            Jump => self.render(false),
            Export => {
                if self.plan().is_some_and(|p| ai::uses(&p))
                    && !models::path(&models::folder(&self.settings.saved.folder)).is_file()
                {
                    self.resume_preview = true;
                    self.ask_lama = true;
                } else {
                    self.open_export()
                }
            }
            Cancel => {
                self.stop.store(true, Ordering::Relaxed);
                self.status = "Cancelling export…".into()
            }
        }
    }
}
fn bg(c: Color) -> w::container::Style {
    w::container::Style {
        background: Some(c.into()),
        ..Default::default()
    }
}
fn action(label: &str, m: Msg, on: bool) -> Element<'static, Msg> {
    let primary = matches!(
        &m,
        Msg::Export
            | Msg::Output(export_ui::Change::Start)
            | Msg::Settings(settings::Change::Save)
            | Msg::GetLama
    ) || matches!(&m, Msg::Browse) && on
        || label == "Remove"
        || label == "Remove watermark";
    let nav = matches!(&m, Msg::Settings(settings::Change::Tab(_)));
    let danger = matches!(&m, Msg::Cancel | Msg::StopEstimate);
    let (label, tip) = controls::content(label, &m, on, primary);
    let close = matches!(m, Msg::Quit);
    let above = matches!(m, Msg::Play | Msg::Step(_) | Msg::Mute | Msg::Strip)
        || tip == Some("Exit fullscreen   F11");
    let compact = !matches!(m, Msg::Edit(editor::Edit::Redo))
        && matches!(
            m,
            Msg::Edit(_)
                | Msg::Motion(_)
                | Msg::Settings(_)
                | Msg::MoveBox(..)
                | Msg::ImportMask
                | Msg::SaveMask
                | Msg::LoadProfile
                | Msg::SaveProfile
                | Msg::Mode(_)
                | Msg::White(_)
                | Msg::Custom
                | Msg::Lama
                | Msg::Open(_)
        );
    let mut control = button(label).padding(if nav {
        [6, 7]
    } else if compact && !primary {
        [5, 6]
    } else if tip.is_some() {
        [5, 8]
    } else if primary {
        [6, 14]
    } else {
        [6, 8]
    });
    if nav {
        control = control.width(Fill);
    }
    let control = control
        .style(move |_, state| {
            let hover = matches!(state, button::Status::Hovered);
            let pressed = matches!(state, button::Status::Pressed);
            let (surface, fg, edge) = if nav && on {
                (ROW, TEXT, Color::TRANSPARENT)
            } else if close && (hover || pressed) {
                (color!(0x9f303e), TEXT, Color::TRANSPARENT)
            } else if primary {
                (
                    if pressed {
                        color!(0x27bccc)
                    } else if hover {
                        color!(0x95f4ff)
                    } else {
                        CYAN
                    },
                    INK,
                    Color::TRANSPARENT,
                )
            } else if danger {
                (
                    if hover || pressed {
                        color!(0x411f29)
                    } else {
                        BG
                    },
                    color!(0xff9292),
                    color!(0x713a43),
                )
            } else if on {
                (
                    if pressed || hover { LINE } else { ACTIVE },
                    CYAN,
                    Color::TRANSPARENT,
                )
            } else {
                (
                    if pressed {
                        LINE
                    } else if hover {
                        HOVER
                    } else {
                        Color::TRANSPARENT
                    },
                    if hover {
                        Color::WHITE
                    } else {
                        color!(0xd5d5da)
                    },
                    Color::TRANSPARENT,
                )
            };
            button::Style {
                background: Some(surface.into()),
                text_color: fg,
                border: iced::border::rounded(5).width(1).color(edge),
                ..Default::default()
            }
        })
        .on_press(m);
    if let Some(tip) = tip {
        w::tooltip(
            control,
            text(tip).size(14).color(TEXT),
            if above {
                w::tooltip::Position::Top
            } else {
                w::tooltip::Position::Bottom
            },
        )
        .gap(6)
        .padding(9)
        .snap_within_viewport(true)
        .style(|_| w::container::Style {
            border: iced::border::rounded(5).width(1.).color(cyan_tint(0.35)),
            ..bg(ROW)
        })
        .into()
    } else {
        control.into()
    }
}
fn mark() -> Element<'static, Msg> {
    let tile = |c| {
        container(horizontal_space())
            .width(7)
            .height(7)
            .style(move |_| w::container::Style {
                border: iced::border::rounded(2),
                ..bg(c)
            })
    };
    column![
        row![tile(iced::Color::from_rgb8(112, 113, 118)), tile(iced::Color::from_rgb8(57, 58, 63))].spacing(3),
        row![tile(iced::Color::from_rgb8(57, 58, 63)), tile(iced::Color::from_rgb8(112, 113, 118))].spacing(3)
    ]
    .spacing(3)
    .into()
}
fn heading(label: &str, size: u16) -> w::Text<'static> {
    let mut font = if cfg!(windows) {
        iced::Font::with_name("Segoe UI")
    } else {
        iced::Font::with_name("DejaVu Sans")
    };
    font.weight = if cfg!(windows) {
        iced::font::Weight::Semibold
    } else {
        iced::font::Weight::Normal
    };
    text(label.to_owned()).font(font).size(size).color(TEXT)
}
fn hint(s: &str) -> Element<'static, Msg> {
    text(s.to_string())
        .size(14)
        .line_height(1.4)
        .color(DIM)
        .into()
}
fn short_filename(name: &str, limit: usize) -> String {
    let n = name.chars().count();
    if n <= limit {
        return name.to_owned();
    }
    let tail = limit / 3;
    name.chars()
        .take(limit - tail - 1)
        .chain(['…'])
        .chain(name.chars().skip(n - tail))
        .collect()
}
fn clock(t: f32) -> String {
    source_clock(t as f64)
}
fn source_clock(t: f64) -> String {
    let ms = (t * 1000.).round() as u64;
    let (s, f) = ((ms / 1000) % 60, ms % 1000);
    let minutes = ms / 60000;
    if minutes >= 60 {
        format!("{}:{:02}:{s:02}.{f:03}", minutes / 60, minutes % 60)
    } else {
        format!("{minutes:02}:{s:02}.{f:03}")
    }
}
fn rule() -> Element<'static, Msg> {
    container(horizontal_space())
        .height(1)
        .style(|_| bg(LINE))
        .into()
}
impl App {
    fn view(&self) -> Element<'_, Msg> {
        use Msg::*;
        if self.ask_lama {
            return container(column![text("LaMa model required").size(20).color(CYAN),hint("Download the optional 208 MB FP32 model from Hugging Face to restore this image locally. Your image stays on this device."),row![action("Download and continue",GetLama,true),action("Use Fill",SkipLama,false),action("Cancel",CancelLama,false)].spacing(6)].spacing(16).max_width(500)).center(Fill).into();
        }
        if self.settings.open {
            return self.settings.view();
        }
        if self.batch.open && !self.browse {
            return self.batch.view();
        }
        if self.out.open && !self.browse {
            return self.output_view();
        }
        // Windows provides the title bar. Keep all editor commands on a
        // single line and let the canvas take the remaining height.
        let mut tools = row![]
            .spacing(if self.narrow { 2 } else { 4 })
            .height(36)
            .align_y(iced::Center);
        if self.browse {
            tools = tools.push(action(
                if self.importing {
                    "Cancel mask import"
                } else {
                    "Back to editor"
                },
                Browse,
                true,
            ));
        } else if self.m.is_some() {
            tools = tools
                .push(action(
                    if self.narrow { "Open" } else { "Open file" },
                    Browse,
                    false,
                ))
                .push(action("Undo", Undo, false))
                .push(action("Redo", Edit(editor::Edit::Redo), false))
                .push(action("Clear", Clear, false))
                .push(w::vertical_rule(1))
                .push(action(
                    "Original",
                    Show(false),
                    !self.after && !self.ed.compare,
                ))
                .push(
                    if self.ed.current().is_some() && !self.after && !self.ed.compare {
                        action(
                            if self.narrow {
                                "Remove"
                            } else {
                                "Remove watermark"
                            },
                            Show(true),
                            false,
                        )
                    } else {
                        action("Preview", Show(true), self.after && !self.ed.compare)
                    },
                )
                .push(action(
                    "Compare",
                    Edit(editor::Edit::Compare),
                    self.ed.compare,
                ));
            if self.inference {
                tools = tools.push(action("Stop LaMa", Show(false), true));
            } else if self.learning {
                tools = tools.push(action(
                    if self.tracking {
                        "Stop tracking"
                    } else {
                        "Cancel scan"
                    },
                    StopEstimate,
                    true,
                ));
            } else if self.ed.current().is_some()
                && !self.treatment().ai
                && !self.treatment().fill
                && self.progress.is_none()
            {
                tools = tools.push(action(
                    "Detect watermark",
                    Estimate(eco::Mode::Single),
                    false,
                ));
            }
        }
        tools = tools.push(horizontal_space());
        if !self.browse && !self.learning {
            tools = tools
                .push(action(
                    "Commands",
                    CommandMenu(commands::Action::Toggle),
                    false,
                ))
                .push(action("Queue", Batch(batch::Action::Open), false));
        }
        if !self.learning {
            tools = tools.push(action("Settings", Settings(settings::Change::Open), false));
        }
        tools = tools.push(action("Fullscreen", Screen, false));
        if !self.browse && self.m.is_some() {
            tools = tools
                .push(w::vertical_rule(1))
                .push(action("Tools", Panel, self.panel))
                .push(if self.progress.is_some() {
                    action("Cancel export", Cancel, true)
                } else {
                    action(
                        if self.range.is_some() {
                            "Export clip"
                        } else {
                            "Export copy"
                        },
                        Export,
                        true,
                    )
                });
        }
        let bar = container(tools)
            .padding([6, 10])
            .width(Fill)
            .style(|_| bg(BAR));
        let mut body = row![].width(Fill).height(Fill);
        if self.browse {
            let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
            let mut quick = column![
                hint("Quick access"),
                action("Home", Open(home.clone()), self.current == home)
            ]
            .spacing(4);
            for name in ["Desktop", "Downloads", "Videos", "Pictures", "Documents"] {
                let local = home.join(name);
                let dir = if local.is_dir() {
                    local
                } else {
                    std::env::var_os("OneDrive")
                        .map(PathBuf::from)
                        .unwrap_or_else(|| home.join("OneDrive"))
                        .join(name)
                };
                if dir.is_dir() {
                    quick = quick.push(action(name, Open(dir.clone()), self.current == dir));
                }
            }
            quick = quick.push(rule()).push(hint("Drives"));
            for root in &self.drives {
                quick = quick.push(action(
                    &root.display().to_string(),
                    Open(root.to_path_buf()),
                    &self.current == root,
                ));
            }
            let mut nav = row![action("Back", Previous, false)]
                .spacing(6)
                .align_y(iced::Center);
            if let Some(dir) = self.current.parent() {
                nav = nav.push(action("Up", Open(dir.to_owned()), false));
            }
            nav = nav
                .push(
                    fields::field("Folder or file path", &self.path)
                        .on_input(Path)
                        .on_submit(Go)
                        .padding(9),
                )
                .push(action("Go", Go, true));
            let filters = row![
                fields::field("Search this folder", &self.query)
                    .on_input(Find)
                    .padding(9),
                action("All", Filter(0), self.filter == 0),
                action("Videos", Filter(1), self.filter == 1),
                action("Images", Filter(2), self.filter == 2),
                action("Profiles", Filter(3), self.filter == 3)
            ]
            .spacing(5)
            .align_y(iced::Center);
            let filters = if self.batch.picking {
                row![
                    fields::field("Search media", &self.query)
                        .width(iced::Length::FillPortion(2))
                        .on_input(Find)
                        .padding(8),
                    self.batch.pick_bar()
                ]
                .align_y(iced::Center)
            } else if self.out.open {
                row![
                    fields::field("Search folders", &self.query)
                        .on_input(Find)
                        .padding(9),
                    action(
                        "Use this folder",
                        Output(export_ui::Change::Use(true)),
                        true
                    ),
                    action("Cancel", Output(export_ui::Change::Use(false)), false)
                ]
            } else {
                filters
            };
            let content = column![nav, filters, self.gallery_view()]
                .width(Fill)
                .height(Fill)
                .padding(14)
                .spacing(10);
            body = body
                .push(
                    container(w::scrollable(quick.padding(5)).style(fields::scroll))
                        .padding(6)
                        .style(|_| bg(BAR))
                        .width(150)
                        .height(Fill),
                )
                .spacing(8)
                .push(content);
        } else {
            let stage: Element<'_, Msg> = if let (Some(m), Some(img)) = (&self.m, &self.img) {
                let _ = img;
                let base: Element<'_, Msg> = Element::new(Surface(self, m));
                w::stack![base, canvas(Surface(self, m)).width(Fill).height(Fill)]
                    .width(Fill)
                    .height(Fill)
                    .into()
            } else {
                container(
                    container(
                        column![
                            mark(),
                            heading("Remove a watermark", 26),
                            text("Drop an image or video here to start.")
                                .size(16)
                                .color(TEXT),
                            action("Choose a file", Browse, true),
                            hint("PNG, JPEG, MP4, MOV, MKV and more")
                        ]
                        .spacing(18)
                        .align_x(iced::Center),
                    )
                    .padding([24, 32]),
                )
                .center(Fill)
                .into()
            };
            let mut stage =
                column![container(stage).padding(10).width(Fill).height(Fill)].width(Fill);
            if let Some(m) = &self.m {
                if !m.still {
                    if cfg!(any(windows, test)) {
                        stage = stage.push(
                            row![
                                action(
                                    if self.muted { "Unmute" } else { "Mute" },
                                    Mute,
                                    !self.muted
                                ),
                                slider(0..=100, self.volume, Volume).width(if self.narrow {
                                    62
                                } else {
                                    90
                                }),
                                hint(&format!("{}%", self.volume)),
                                horizontal_space(),
                                if self.play && self.audio.failed.load(Ordering::Relaxed) {
                                    action("Retry audio", RetrySound, false)
                                } else if self.play {
                                    action("Reconnect audio", RetrySound, false)
                                } else {
                                    hint("Preview audio")
                                }
                            ]
                            .spacing(8)
                            .padding([0, 8])
                            .align_y(iced::Center),
                        );
                    }
                    if self.strip {
                        let mut strip = row![].spacing(3).padding([0, 10]);
                        for (t, img) in &self.tiles {
                            strip = strip.push(
                                button(w::image(img.clone()).width(Fill).height(40))
                                    .width(Fill)
                                    .padding(0)
                                    .style(button::text)
                                    .on_press(GoTime(*t)),
                            );
                        }
                        stage = stage.push(strip);
                    }
                    let transport = row![
                        action(if self.play { "Pause" } else { "Play" }, Play, true),
                        hint(&format!(
                            "{} / {}",
                            source_clock(self.cursor(self.at)),
                            clock(m.duration)
                        )),
                        horizontal_space(),
                        action(["0.5x", "1x", "1.5x", "2x"][self.speed], Speed, false),
                        action("Prev", Step(false), false),
                        action("Next", Step(true), false),
                        action("Filmstrip", Strip, self.strip)
                    ]
                    .spacing(5)
                    .padding([3, 8])
                    .align_y(iced::Center);
                    let timeline = row![slider(
                        0.0..=m.duration.max(0.001) as f64,
                        self.cursor(self.at),
                        Seek
                    )
                    .step(0.001_f64)
                    .on_release(Jump),]
                    .padding([2, 8])
                    .align_y(iced::Center);
                    stage = stage.push(rule()).push(timeline).push(transport);
                }
            }
            body = body.push(stage);
            if self.panel && !self.fullscreen && self.m.is_some() {
                use editor::Edit as E;
                let ed = &self.ed;
                let tool =
                    |name: &str, t| action(name, Edit(E::Tool(t)), ed.tool == t && !self.after);
                use controls::note as hint;
                let open = |group: Section| self.sections[group as usize];
                let group = |name: &str, g: Section| controls::section(name, open(g), Fold(g));
                let tool_name = match ed.tool {
                    Tool::Box => "Rectangle",
                    Tool::Brush => "Brush",
                    Tool::Erase => "Eraser",
                    Tool::Polygon => "Polygon",
                    Tool::Move => "Move",
                    Tool::Pan => "Pan",
                };
                let toolbar = column![
                    row![
                        heading("Tools", 15),
                        hint(if ed.compare { "Compare" } else { tool_name }),
                        horizontal_space(),
                        hint(&format!("{:.0}%", ed.zoom * 100.)),
                        action("Fit view", Edit(E::Fit), false)
                    ]
                    .align_y(iced::Center)
                    .spacing(5),
                    row![
                        tool("Box", Tool::Box),
                        tool("Brush", Tool::Brush),
                        tool("Erase", Tool::Erase),
                        tool("Polygon", Tool::Polygon),
                        tool("Move", Tool::Move),
                        tool("Pan", Tool::Pan)
                    ]
                    .spacing(5),
                ]
                .spacing(5)
                .padding([3, 7]);
                let mut side = column![].spacing(5);
                if ed.compare {
                    side = side
                        .push(action(
                            if ed.split {
                                "Switch to wipe"
                            } else {
                                "Show side by side"
                            },
                            Edit(E::Split),
                            true,
                        ))
                        .push(hint("Original  /  Restored"));
                    if !ed.split {
                        side = side.push(
                            slider(0.0..=1., ed.divider, |v| Edit(E::Divider(v))).step(0.001),
                        );
                    }
                } else if matches!(ed.tool, Tool::Brush | Tool::Erase) {
                    if ed.tool == Tool::Brush {
                        side = side.push(controls::switch(
                            "Add to selected region",
                            ed.join,
                            Edit(E::Join),
                        ));
                    }
                    side = side
                        .push(hint(&format!("Radius   {} px", ed.radius)))
                        .push(slider(1..=180, ed.radius, |v| Edit(E::Radius(v))));
                } else if ed.tool == Tool::Polygon {
                    side = side.push(row![
                        action("Close path", Edit(E::Finish), true),
                        action("Discard", Edit(E::Escape), false)
                    ]);
                }
                if ed.current().is_some() {
                    side = side.push(
                        row![
                            hint(&format!(
                                "Region {} of {}",
                                ed.hist.now.active + 1,
                                ed.hist.now.regions.len()
                            )),
                            horizontal_space(),
                            action("Next", Edit(E::Next), false),
                            action("Delete", Edit(E::Delete), false)
                        ]
                        .align_y(iced::Center),
                    );
                }
                if self.m.as_ref().is_some_and(|m| !m.still && m.duration > 0.)
                    && ed.current().is_some()
                {
                    side = side.push(rule()).push(self.motion_view());
                }
                if ed.current().is_some() {
                    side = side
                        .push(rule())
                        .push(group("Selection & mask", Section::Mask));
                }
                if open(Section::Mask) && ed.current().is_some() {
                    side = side
                        .push(hint(&format!("Selection opacity   {}%", ed.opacity)))
                        .push(slider(0..=80, ed.opacity, |v| Edit(E::Opacity(v))));
                    if self.mask.is_none() {
                        side = side
                            .push(hint(&format!("Feather   {} px", self.treatment().feather)))
                            .push(slider(0..=32, self.treatment().feather, |v| {
                                Edit(E::Feather(v))
                            }));
                    }
                }
                if open(Section::Mask) && ed.current().is_some() {
                    if let (Some(m), Some(f)) = (&self.m, self.fix()) {
                        let [x, y, w, h] = f.bounds(m);
                        side = side.push(text(format!("{w} × {h} px   ·   {x}, {y}")).size(13));
                    } else {
                        side = side.push(hint("Drag a rectangle on the original frame."));
                    }
                    if self.ed.current().is_some() {
                        side = side.push(hint("Move by one pixel")).push(row![
                            action("Left", MoveBox(-1, 0), false),
                            action("Right", MoveBox(1, 0), false),
                            action("Up", MoveBox(0, -1), false),
                            action("Down", MoveBox(0, 1), false)
                        ]);
                    }

                    let region = ed.current().unwrap();
                    let [_, _, rw, rh] = region.bounds;
                    side = side
                        .push(rule())
                        .push(hint(&format!("Mask   {rw} × {rh} px")))
                        .push(
                            row![
                                action("Grow +1", Edit(E::Morph(true)), false),
                                action("Shrink −1", Edit(E::Morph(false)), false)
                            ]
                            .spacing(5),
                        );
                    if !region.motion.keys.is_empty() || !region.motion.source_keys.is_empty() {
                        side = side.push(hint("Clear tracking before reshaping."));
                    } else if self.mask.is_none() && (self.treatment().ai || self.treatment().fill)
                    {
                        side = side
                            .push(if self.learning {
                                action("Cancel detection", StopEstimate, true)
                            } else {
                                action("Detect shadow / outline", DetectHalo, false)
                            })
                            .push(hint("Extend shadow   •   2 px"))
                            .push(
                                row![
                                    action("↖", Edit(E::Shadow(-2, -2)), false),
                                    action("↗", Edit(E::Shadow(2, -2)), false),
                                    action("↙", Edit(E::Shadow(-2, 2)), false),
                                    action("↘", Edit(E::Shadow(2, 2)), false)
                                ]
                                .spacing(6),
                            )
                            .push(hint("Repeat to extend. Undo to step back."));
                    }
                }
                side = side
                    .push(rule())
                    .push(group("Repair method", Section::Repair));
                if open(Section::Repair) {
                    side = side.push(
                        column![row![
                            action(
                                "Unblend",
                                Mode(false),
                                !self.treatment().ai && !self.treatment().fill
                            ),
                            action(
                                "Fill",
                                Mode(true),
                                self.treatment().fill
                                    && !ed.current().is_some_and(|r| r.motion.reference.is_some())
                            ),
                            if ed.current().is_some_and(|r| r.motion.reference.is_some()) {
                                action("Clean frame", Msg::Motion(motion_ui::Action::Toggle), true)
                            } else if ed.current().is_some() {
                                action("AI fill", Lama, self.treatment().ai)
                            } else {
                                hint("")
                            }
                        ]
                        .spacing(4)]
                        .spacing(8),
                    );
                    if self.treatment().ai {
                        side = side.push(hint(if self.m.as_ref().is_some_and(|m| m.still) {
                        "LaMa fills the selected area on this device."
                    } else {
                        "Use Motion if the watermark moves. Check a few frames before exporting."
                    }));
                    } else if !self.treatment().fill {
                        side = side
                            .push(hint("Unblend affects every selected pixel. Use a mask for shaped logos, or choose Fill."))
                            .push(heading("Watermark colour", 13))
                            .push(
                                row![
                                    action(
                                        "White",
                                        White(true),
                                        self.treatment().rgb.is_none() && self.treatment().white
                                    ),
                                    action(
                                        "Black",
                                        White(false),
                                        self.treatment().rgb.is_none() && !self.treatment().white
                                    ),
                                    if ed.current().is_some() {
                                        action("RGB", Custom, self.treatment().rgb.is_some())
                                    } else {
                                        hint("")
                                    }
                                ]
                                .spacing(4),
                            )
                            .push(row![
                                hint("Opacity"),
                                horizontal_space(),
                                text(format!("{}%", self.treatment().opacity))
                                    .size(14)
                                    .color(CYAN)
                            ])
                            .push(slider(1..=90, self.treatment().opacity, Alpha));
                        if let Some(c) = self.treatment().rgb {
                            side =
                                side.push(hint(&format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])));
                            for (i, v) in c.into_iter().enumerate() {
                                side = side.push(
                                    row![
                                        hint(["R", "G", "B"][i]),
                                        slider(0..=255, v, move |n| Channel(i, n)),
                                        text(v.to_string()).width(30).size(13)
                                    ]
                                    .spacing(6)
                                    .align_y(iced::Center),
                                )
                            }
                        }
                        if ed.current().is_some() {
                            side = side
                                .push(rule())
                                .push(group("Automatic detection", Section::Detection));
                            if open(Section::Detection) || self.learning {
                                if self.learning {
                                    side =
                                        side.push(action("Cancel estimation", StopEstimate, true))
                                } else {
                                    side = side.push(controls::switch(
                                        "Noise guard",
                                        self.clean,
                                        Clean,
                                    ));
                                    side = side.push(action(
                                        "Detect colour and mask",
                                        Estimate(eco::Mode::Single),
                                        true,
                                    ));
                                    if self.m.as_ref().is_some_and(|m| !m.still) {
                                        side = side.push(action(
                                            "Detect two colours",
                                            Estimate(eco::Mode::Pair),
                                            false,
                                        ));
                                    }
                                    side = side
                                .push(action("Estimate mask", Estimate(eco::Mode::Manual), false))
                                .push(hint(
                                    "Leave a clean margin around the watermark. Estimate mask uses the colour you picked.",
                                ));
                                }
                                if let Some((i, summary, _)) = &self.confidence {
                                    if *i == ed.hist.now.active {
                                        side = side.push(hint(summary)).push(action(
                                            "Confidence map",
                                            Heat,
                                            self.heat && !self.after,
                                        ));
                                        if self.heat && !self.after {
                                            side = side.push(hint(
                                        "Green shows a stronger fit. Red shows uncertainty.",
                                    ))
                                        }
                                    }
                                }
                            }
                        }
                        if open(Section::Detection)
                            && self.can_learn()
                            && self.m.as_ref().is_some_and(|m| !m.still)
                            && self.treatment().rgb.is_none()
                        {
                            side = side
                                .push(action(
                                    if self.mask.is_some() {
                                        "Clear learned mask"
                                    } else {
                                        "Learn logo shape"
                                    },
                                    Learn,
                                    self.mask.is_some(),
                                ))
                                .push(hint(if self.mask.is_some() {
                                    "Adjust peak opacity and preview the mask."
                                } else {
                                    "Use for fixed lettering over moving scenes."
                                }));
                        }
                    } else {
                        side=side.push(hint("Fill uses nearby pixels to cover small logos or text. Leave a little space around the mark."));
                    }
                }
                side = side
                    .push(rule())
                    .push(group("Masks & profiles", Section::Files));
                if open(Section::Files) {
                    let mut masks = row![
                        hint("Mask"),
                        horizontal_space(),
                        action("Import mask", ImportMask, false)
                    ]
                    .align_y(iced::Center);
                    let mut profiles = row![
                        hint("Profile"),
                        horizontal_space(),
                        action("Load profile", LoadProfile, false)
                    ]
                    .align_y(iced::Center);
                    if ed.current().is_some() {
                        masks = masks.push(action("Save mask", SaveMask, false));
                        profiles = profiles.push(action("Save profile", SaveProfile, false));
                    }
                    side = side.push(masks).push(profiles);
                }
                if let Some(m) = self.m.as_ref().filter(|m| !m.still && m.duration >= 0.1) {
                    side = side.push(rule()).push(group("Export range", Section::Trim));
                    if open(Section::Trim) {
                        let (a, b) = self.range.unwrap_or((0., m.duration as f64));
                        side = side
                            .push(
                                text(format!("{} – {}", source_clock(a), source_clock(b)))
                                    .size(14)
                                    .color(CYAN),
                            )
                            .push(row![
                                action("Set start", SetIn, false),
                                action("Set end", SetOut, false)
                            ]);
                        if self.range.is_some() {
                            side = side.push(action("Reset to full video", Full, false));
                        }
                    }
                }
                body = body
                    .push(container(w::vertical_space()).width(1).style(|_| bg(LINE)))
                    .push(
                        container(
                            column![
                                toolbar,
                                rule(),
                                w::scrollable(side.padding(7).width(Fill))
                                    .height(Fill)
                                    .style(fields::scroll)
                            ]
                            .spacing(4),
                        )
                        .height(Fill)
                        .padding(8)
                        .width(if self.narrow { 242 } else { 252 })
                        .style(|_| bg(BAR)),
                    );
            }
        }
        let mut ui = if (self.fullscreen && !self.browse && self.progress.is_none())
            || (self.browse && (self.out.open || self.batch.picking))
        {
            column![body]
        } else {
            column![bar, rule(), body, rule()]
        };
        if let Some(p) = self.progress {
            ui = ui.push(w::progress_bar(0.0..=1., p).height(3))
        }
        let mut footer = row![container(hint(&self.status)).width(Fill).clip(true)]
            .spacing(12)
            .align_y(iced::Center);
        if self.fullscreen {
            footer = footer.push(action("Exit fullscreen", Screen, false));
        } else if let Some(m) = self.m.as_ref().filter(|_| !self.browse) {
            let name = m.path.file_name().unwrap_or_default().to_string_lossy();
            let limit = if self.narrow { 22 } else { 38 };
            let label = short_filename(&name, limit);
            let filename = container(text(label).size(13).color(DIM))
                .max_width(if self.narrow { 165 } else { 290 })
                .height(18)
                .clip(true);
            footer = footer
                .push(
                    w::tooltip(
                        filename,
                        text(name.into_owned()).size(14),
                        w::tooltip::Position::Top,
                    )
                    .padding(6)
                    .snap_within_viewport(true)
                    .style(|_| bg(ROW)),
                )
                .push(container(w::vertical_rule(1)).height(16))
                .push(hint(&format!("{} × {}", m.w, m.h)));
        }
        ui.push(
            container(footer)
                .padding([8, 16])
                .width(Fill)
                .style(|_| bg(BAR)),
        )
        .into()
    }
}
#[cfg(test)]
mod ui_tests;
