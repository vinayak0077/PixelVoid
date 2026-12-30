use super::*;
use iced::widget::column;
use std::collections::VecDeque;
use std::time::SystemTime;
// The software renderer samples a few texels per output pixel. A 128 px
// outline can disappear between samples at sidebar size. Each role uses
// the matching stroke weight from the supplied FileCrawler PNG set.
#[derive(Clone, Copy)]
pub(super) enum IconSize {
    Sidebar,
    List,
    Grid,
}
pub(super) fn folder_icon(name: &str, size: IconSize, active: bool) -> Element<'static, Msg> {
    use std::sync::OnceLock;
    const COUNT: usize = 8;
    const SMALL: usize = 24 * 24 * COUNT;
    const MEDIUM: usize = 40 * 40 * COUNT;
    const MASKS: &[u8; SMALL + MEDIUM + 72 * 72 * COUNT] = include_bytes!("browser-icons.bin");
    static ICONS: [OnceLock<w::image::Handle>; 3 * COUNT * 2] =
        [const { OnceLock::new() }; 3 * COUNT * 2];
    let (side, source, offset) = match size {
        IconSize::Sidebar => (18u16, 24usize, 0),
        IconSize::List => (36, 40, SMALL),
        IconSize::Grid => (68, 72, SMALL + MEDIUM),
    };
    let index = match name.to_ascii_lowercase().as_str() {
        "desktop" => 1,
        "downloads" => 2,
        "videos" => 3,
        "pictures" => 4,
        "documents" => 5,
        n if n.ends_with(r":\") => 6,
        "onedrive" => 7,
        _ => 0,
    };
    let img = ICONS[(size as usize * COUNT + index) * 2 + active as usize].get_or_init(|| {
        let [r, g, b, _] = if active { CYAN } else { DIM }.into_rgba8();
        let start = offset + index * source * source;
        let rgba = MASKS[start..start + source * source]
            .iter()
            .flat_map(|&a| [r, g, b, a])
            .collect::<Vec<_>>();
        w::image::Handle::from_rgba(source as u32, source as u32, rgba)
    });
    w::image(img.clone()).width(side).height(side).into()
}
pub fn scroll_id() -> w::scrollable::Id {
    w::scrollable::Id::new("media-browser")
}
type Dirs = std::collections::HashSet<PathBuf>;
const CACHE: usize = 48;
type Thumb = (PathBuf, Option<w::image::Handle>);
#[derive(Default)]
pub struct Gallery {
    capacity: usize,
    pub list: bool,
    pub newest: bool,
    pub epoch: u64,
    offset: f32,
    columns: usize,
    height: f32,
    window_height: f32,
    range: std::ops::Range<usize>,
    decoder: std::sync::Arc<std::sync::Mutex<()>>,
    pub entries: Vec<PathBuf>,
    pub rx: Option<Receiver<Thumb>>,
    pub dates: std::collections::HashMap<PathBuf, Option<SystemTime>>,
    cache: VecDeque<Thumb>,
    stop: Stop,
}
impl Drop for Gallery {
    fn drop(&mut self) {
        self.cancel()
    }
}
impl Gallery {
    pub fn set_capacity(&mut self, n: usize) {
        self.capacity = n;
        self.trim();
    }
    fn trim(&mut self) {
        let limit = if self.capacity == 0 {
            CACHE
        } else {
            self.capacity
        };
        while self.cache.len() > limit {
            let Some(i) = self
                .cache
                .iter()
                .position(|(p, _)| !self.entries[self.range.clone()].contains(p))
            else {
                break;
            };
            self.cache.remove(i);
        }
    }
    pub fn cancel(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.rx = None;
    }
    pub fn reset(&mut self) {
        self.cancel();
        self.cache.clear();
        self.dates.clear();
        self.entries.clear();
        self.offset = 0.;
        self.range = 0..0;
        self.epoch += 1;
    }
    pub fn receive(&mut self) {
        loop {
            if let Some(rx) = &self.rx {
                match rx.try_recv() {
                    Ok(t) => {
                        self.cache.push_back(t);
                        self.trim();
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        self.rx = None;
                        break;
                    }
                }
            } else {
                break;
            }
        }
    }
    fn pitch(&self) -> f32 {
        if self.list {
            70.
        } else {
            178.
        }
    }
    fn cols(&self, cols: usize) -> usize {
        if self.list {
            1
        } else {
            cols.max(1)
        }
    }
    fn window(&self, cols: usize) -> std::ops::Range<usize> {
        let cols = self.cols(cols);
        let n = self.entries.len();
        let rows = n.div_ceil(cols);
        let pitch = self.pitch();
        let h = if self.height > 0. { self.height } else { 900. };
        let y = self.offset.clamp(0., (rows as f32 * pitch - h).max(0.));
        let start = (y / pitch).floor() as usize;
        let end = ((y + h) / pitch).ceil() as usize;
        start.saturating_sub(1) * cols..((end + 1) * cols).min(n)
    }
    pub fn rewind(&mut self, cols: usize, dirs: &Dirs) {
        self.epoch += 1;
        self.offset = 0.;
        self.columns = cols;
        self.range = self.window(cols);
        self.start(dirs);
    }
    pub fn resize(&mut self, cols: usize, h: f32, changed: bool, dirs: &Dirs) {
        if h == self.window_height && !changed {
            return;
        }
        self.window_height = h;
        self.height = h;
        if changed && !self.list {
            self.rewind(cols, dirs);
        } else {
            self.scroll(self.epoch, self.offset, h, cols, dirs);
        }
    }
    pub fn scroll(&mut self, epoch: u64, y: f32, h: f32, cols: usize, dirs: &Dirs) {
        if epoch != self.epoch {
            return;
        }
        self.height = h;
        self.offset = y;
        self.columns = cols;
        let range = self.window(cols);
        if range != self.range {
            self.range = range;
            self.start(dirs);
        }
    }
    fn get(&self, path: &PathBuf) -> Option<&Thumb> {
        self.cache.iter().find(|(p, _)| p == path)
    }
    fn start(&mut self, dirs: &std::collections::HashSet<PathBuf>) {
        self.cancel();
        self.trim();
        let mut visible = self.entries[self.range.clone()].to_vec();
        // Decode the overscan above the viewport last.
        if self.range.start > 0 && !visible.is_empty() {
            let k = if self.list { 1 } else { self.columns };
            let shift = k.min(visible.len());
            visible.rotate_left(shift);
        }
        // Keep thumbnails for the current viewport ahead of older cached entries.
        for p in &visible {
            if let Some(i) = self.cache.iter().position(|(k, _)| k == p) {
                let t = self.cache.remove(i).unwrap();
                self.cache.push_back(t);
            }
        }
        let jobs: Vec<_> = visible
            .into_iter()
            .filter(|p| !dirs.contains(p) && !profile::is_profile(p) && self.get(p).is_none())
            .collect();
        if jobs.is_empty() {
            return;
        }
        self.stop = Default::default();
        let stop = self.stop.clone();
        let (tx, rx) = sync_channel(3);
        self.rx = Some(rx);
        let decoder = self.decoder.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(120));
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let Ok(_guard) = decoder.lock() else { return };
            for path in jobs {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let video = browser::visible(&path, false, 1, "");
                let result = media::thumbnail(&path, video, &stop)
                    .map(|data| w::image::Handle::from_rgba(TILE_W, TILE_H, data));
                if stop.load(Ordering::Relaxed) || tx.send((path, result)).is_err() {
                    break;
                }
            }
        });
    }
}
impl App {
    pub fn refresh_items(&mut self) {
        let needle = self.query.trim().to_lowercase();
        let g = &mut self.gallery;

        g.entries = self
            .files
            .iter()
            .filter(|p| !self.batch.picking || !profile::is_profile(p))
            .filter(|p| !self.out.open || self.dirs.contains(*p))
            .filter(|p| browser::visible(p, self.dirs.contains(*p), self.filter, &needle))
            .cloned()
            .collect();
        if g.newest {
            for p in &g.entries {
                if !self.dirs.contains(p) {
                    g.dates
                        .entry(p.clone())
                        .or_insert_with(|| p.metadata().ok()?.modified().ok());
                }
            }
            g.entries.sort_by_key(|p| {
                (
                    !self.dirs.contains(p),
                    std::cmp::Reverse(g.dates.get(p).copied().flatten()),
                )
            });
        }
        g.rewind(self.columns, &self.dirs);
    }
    pub fn gallery_view(&self) -> Element<'_, Msg> {
        let g = &self.gallery;
        let n = g.entries.len();
        let epoch = g.epoch;
        let tools = row![
            hint(&format!("{n} items")),
            horizontal_space(),
            action(if g.newest { "Newest" } else { "A–Z" }, Msg::Sort, g.newest),
            action("Grid", Msg::Layout(false), !g.list),
            action("List", Msg::Layout(true), g.list)
        ]
        .align_y(iced::Center)
        .spacing(3);
        let columns = g.cols(self.columns);
        let pitch = g.pitch();
        let before = g.range.start / columns;
        let after = n.div_ceil(columns) - g.range.end.div_ceil(columns);
        let mut content = column![].width(Fill);
        if n == 0 {
            content = content.push(hint("No matches. Try a different folder or filter."));
        }
        if before > 0 {
            content = content.push(w::vertical_space().height(before as f32 * pitch));
        }
        for paths in g.entries[g.range.clone()].chunks(columns) {
            let mut line = row![].spacing(8).width(Fill);
            for path in paths {
                let folder = self.dirs.contains(path);
                let movie = !folder && browser::visible(path, false, 1, "");
                let kind = if profile::is_profile(path) {
                    "Profile"
                } else if movie {
                    "Video"
                } else {
                    "Image"
                };
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let cached = g.get(path);
                let thumb: Element<'_, Msg> = match cached {
                    Some((_, Some(img))) => w::image(img.clone())
                        .width(Fill)
                        .height(Fill)
                        .content_fit(iced::ContentFit::Contain)
                        .into(),
                    _ if !folder && profile::is_profile(path) => {
                        container(text("PV").color(CYAN)).center(Fill).into()
                    }
                    _ if folder => container(folder_icon(
                        &name,
                        if g.list {
                            IconSize::List
                        } else {
                            IconSize::Grid
                        },
                        false,
                    ))
                    .center(Fill)
                    .into(),
                    _ => container(text(if cached.is_some() { "—" } else { "…" }).color(DIM))
                        .center(Fill)
                        .into(),
                };
                let preview = container(thumb)
                    .width(if g.list {
                        iced::Length::Fixed(80.)
                    } else {
                        Fill
                    })
                    .height(if g.list { 45 } else { 106 })
                    .style(|_| bg(BG));
                let title = text(name.to_string()).size(14).width(Fill);
                let title = if folder && !g.list {
                    title.align_x(iced::Center)
                } else {
                    title
                };
                let mut caption = column![container(title).height(18).clip(true)]
                    .spacing(4)
                    .width(Fill);
                if !folder {
                    caption = caption.push(
                        text(if cached.is_some_and(|(_, img)| img.is_none()) {
                            "Preview unavailable"
                        } else {
                            kind
                        })
                        .size(12)
                        .color(if movie { CYAN } else { DIM }),
                    );
                }
                let item: Element<'_, Msg> = if g.list {
                    row![preview, caption]
                        .spacing(14)
                        .align_y(iced::Center)
                        .into()
                } else {
                    column![preview, caption].spacing(7).into()
                };
                line = line.push(
                    button(item)
                        .height(pitch - 8.)
                        .width(Fill)
                        .padding(8)
                        .style(|_, state| button::Style {
                            background: Some(
                                if matches!(
                                    state,
                                    button::Status::Hovered | button::Status::Pressed
                                ) {
                                    HOVER
                                } else {
                                    BG
                                }
                                .into(),
                            ),
                            text_color: TEXT,
                            border: iced::border::rounded(5),
                            ..Default::default()
                        })
                        .on_press(Msg::Open(path.clone())),
                );
            }
            for _ in paths.len()..columns {
                line = line.push(horizontal_space());
            }
            content = content.push(container(line).width(Fill).height(pitch));
        }
        if after > 0 {
            content = content.push(w::vertical_space().height(after as f32 * pitch));
        }
        column![
            tools,
            rule(),
            w::scrollable(content)
                .id(scroll_id())
                .on_scroll(move |v| Msg::GalleryScroll(
                    epoch,
                    v.absolute_offset().y,
                    v.bounds().height
                ))
                .style(fields::scroll)
                .height(Fill)
        ]
        .spacing(8)
        .height(Fill)
        .into()
    }
}

#[cfg(test)]
#[test]
fn virtual_scroll_grid_list_end_and_reset() {
    let mut app = App::default();
    app.browse = true;
    app.update(Msg::Resize(1160., 730.));
    app.files = (0..100003)
        .map(|i| PathBuf::from(format!("Folder-{i:06}")))
        .collect();
    app.dirs = app.files.iter().cloned().collect();
    app.refresh_items();
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    for list in [false, true] {
        app.update(Msg::Layout(list));
        let epoch = app.gallery.epoch;
        let cols = app.gallery.cols(app.columns);
        let mut cache = Default::default();
        for dy in [-2000., -40000000., 40000000.] {
            let mut ui = iced_runtime::UserInterface::build(
                app.gallery_view(),
                Size::new(930., 540.),
                cache,
                &mut renderer,
            );
            let mut messages = vec![];
            let _ = ui.update(
                &[iced::Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Pixels { x: 0., y: dy },
                })],
                mouse::Cursor::Available(Point::new(350., 300.)),
                &mut renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            cache = ui.into_cache();
            assert!(!messages.is_empty());
            for msg in messages {
                app.update(msg);
            }
            let g = &app.gallery;
            assert!(g.range.len() <= cols * ((540. / g.pitch()).ceil() as usize + 3));
            if dy == -2000. {
                assert!(g.range.start > 0 && g.range.end < 200);
            }
            if dy < -2000. {
                assert_eq!(g.range.end, 100003);
                assert!(g.range.start > 99900);
            }
            if dy > 0. {
                assert_eq!(g.range.start, 0);
            }
        }
        app.update(Msg::Sort);
        app.update(Msg::GalleryScroll(epoch, 1000., 500.));
        assert_eq!(app.gallery.range.start, 0);
    }
    app.update(Msg::Find("099999".into()));
    assert_eq!(app.gallery.range, 0..1);
}

#[cfg(test)]
#[test]
fn cache_retains_only_visible_when_over_budget() {
    let mut g = Gallery::default();
    g.entries = (0..1000).map(|i| PathBuf::from(i.to_string())).collect();
    g.set_capacity(24);
    for first in (0..960).step_by(40) {
        g.range = first..first + 40;
        for p in &g.entries[g.range.clone()] {
            g.cache.push_back((p.clone(), None));
        }
        g.trim();
        assert_eq!(g.cache.len(), 40);
        assert_eq!(g.cache.front().unwrap().0, g.entries[first]);
    }
    g.reset();
    assert!(g.cache.is_empty());
}

#[test]
fn sidebar_icon_strokes_at_desktop_scales() {
    let labels = [
        "Home",
        "Desktop",
        "Downloads",
        "Videos",
        "Pictures",
        "Documents",
        "C:\\",
        "OneDrive",
    ];
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        let cell = (32. * scale) as u32;
        let (width, height) = (8 * cell, 2 * cell);
        let vp =
            iced::advanced::graphics::Viewport::with_physical_size(Size::new(width, height), scale);
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let mut rows = column![];
        for active in [false, true] {
            let mut strip = row![];
            for name in labels {
                strip =
                    strip.push(container(folder_icon(name, IconSize::Sidebar, active)).center(32));
            }
            rows = rows.push(strip);
        }
        let mut ui = iced_runtime::UserInterface::build(
            rows,
            vp.logical_size(),
            Default::default(),
            &mut renderer,
        );
        ui.draw(
            &mut renderer,
            &workspace_theme(),
            &iced::advanced::renderer::Style { text_color: TEXT },
            mouse::Cursor::Unavailable,
        );
        let mut pix = tiny_skia::Pixmap::new(width, height).unwrap();
        let mut mask = tiny_skia::Mask::new(width, height).unwrap();
        renderer.draw::<&str>(
            &mut pix.as_mut(),
            &mut mask,
            &vp,
            &[Rectangle::with_size(vp.logical_size())],
            BAR,
            &[],
        );
        if std::env::var_os("PIXELVOID_CAPTURE").is_some() {
            std::fs::write(format!("target/icons-{cell}.rgba"), pix.data()).unwrap();
        }
        for (i, label) in labels.iter().enumerate() {
            for state in 0..2 {
                let visible = |x: u32, y: u32| {
                    pix.pixel(i as u32 * cell + x, state * cell + y)
                        .unwrap()
                        .green()
                        > 48
                };
                let spans = |horizontal: bool| {
                    (0..cell)
                        .filter(|&a| {
                            (0..cell).any(|b| {
                                if horizontal {
                                    visible(a, b)
                                } else {
                                    visible(b, a)
                                }
                            })
                        })
                        .collect::<Vec<_>>()
                };
                for axis in [true, false] {
                    let ink = spans(axis);
                    assert!(
                        ink.len() >= cell as usize / 3,
                        "{label} at {scale}x missing strokes"
                    );
                    assert!(
                        ink.windows(2).all(|pair| pair[1] == pair[0] + 1),
                        "{label} at {scale}x, active {state}, horizontal {axis}: {ink:?}"
                    );
                }
            }
        }
    }
}
