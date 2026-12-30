pub mod skip;
use super::*;
use canvas::{event::Status, Event, Path, Stroke};
use selection::Motion;
#[derive(Clone, Copy, Debug)]
pub enum Navigation {
    In,
    Out,
    Fit,
    Center(u32),
    Reveal(u32),
}

#[derive(Default, Clone, Copy)]
pub struct View {
    scope: (usize, u32, u32),
    window: [u32; 2],
}
impl View {
    pub fn current(self, region: usize, path: &Motion, end: u32) -> Self {
        let scope = (region, path.start, end);
        if self.scope == scope {
            self
        } else {
            Self {
                scope,
                window: [path.start, end],
            }
        }
    }
    pub fn navigate(mut self, action: Navigation, time: u32) -> Self {
        use Navigation::*;
        let (_, start, end) = self.scope;
        if end <= start {
            return self;
        }
        let [lo, hi] = self.window;
        let span = hi - lo;
        let full = end - start;
        let width = match action {
            In => (span / 2).max(100).min(full),
            Out => span.saturating_mul(2).min(full),
            Fit => full,
            _ => span,
        };
        let center = match action {
            Center(t) => t,
            Reveal(t) if (lo..=hi).contains(&t) => return self,
            Reveal(t) => t,
            Out => lo + span / 2,
            _ => time,
        };
        let left = center.saturating_sub(width / 2).clamp(start, end - width);
        self.window = [left, left + width];
        self
    }
    pub fn bounds(self) -> [u32; 2] {
        self.window
    }
}

pub struct Overview(pub View, pub Motion, pub u32);
impl Overview {
    fn plot(&self, b: Rectangle) -> Plot {
        Plot {
            start: self.0.scope.1,
            end: self.0.scope.2,
            w: (b.width - 2. * PAD).max(1.),
            h: 1.,
        }
    }
}
impl canvas::Program<Msg> for Overview {
    type State = ();
    fn update(
        &self,
        _: &mut (),
        e: Event,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> (Status, Option<Msg>) {
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = e {
            if let Some(p) = c.position_in(b) {
                let t = self.plot(b).at(p.x);
                return (
                    Status::Captured,
                    Some(Msg::Motion(motion_ui::Action::Navigate(
                        Navigation::Center(t),
                    ))),
                );
            }
        }
        (Status::Ignored, None)
    }
    fn mouse_interaction(&self, _: &(), b: Rectangle, c: mouse::Cursor) -> mouse::Interaction {
        if c.is_over(b) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
    fn draw(
        &self,
        _: &(),
        r: &iced::Renderer,
        _: &Theme,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(r, b.size());
        let a = self.plot(b);
        let [l, h] = self.0.window;
        f.fill_rectangle(Point::new(PAD, 5.), Size::new(a.w, 14.), LINE);
        for &[s, e] in self.1.gaps.iter() {
            let (lo, hi) = (s.max(a.start), e.min(a.end));
            if hi > lo {
                f.fill_rectangle(
                    Point::new(a.x(lo), 5.),
                    Size::new((a.x(hi) - a.x(lo)).max(1.), 14.),
                    color!(0xeaaa50, 0.6),
                );
            }
        }
        for k in self.1.levels.iter().filter(|k| a.visible(k[0])) {
            f.fill_rectangle(Point::new(a.x(k[0]), 9.), Size::new(1., 6.), DIM);
        }
        let w = (a.x(h) - a.x(l)).max(3.).min(a.w);
        let x = ((a.x(l) + a.x(h) - w) / 2.).clamp(PAD, PAD + (a.w - w));
        f.fill_rectangle(Point::new(x, 3.), Size::new(w, 18.), Color { a:0.38,..CYAN });
        f.stroke(
            &Path::rectangle(Point::new(x, 3.), Size::new(w, 18.)),
            Stroke::default().with_color(CYAN),
        );
        if a.visible(self.2) {
            f.fill_rectangle(
                Point::new(a.x(self.2), 1.),
                Size::new(1., 22.),
                Color::WHITE,
            );
        }
        if let Some(p) = c.position_in(b) {
            f.fill_rectangle(Point::new(a.x(a.at(p.x)), 1.), Size::new(1., 22.), CYAN);
        }
        vec![f.into_geometry()]
    }
}

pub struct Graph {
    pub start: u32,
    pub path: Motion,
    pub end: u32,
    pub time: u32,
    pub region: usize,
}
#[derive(Clone)]
pub struct Drag {
    region: usize,
    levels: Arc<Vec<selection::Key>>,
    key: selection::Key,
    window: [u32; 2],
    down: Point,
    button: mouse::Button,
    at: u32,
    value: u32,
}
// Only the timestamp changes. Neighbours outside a zoomed view also count.
fn limits(
    path: &Motion,
    key: selection::Key,
    [mut lo, mut hi]: [u32; 2],
) -> Option<(usize, u32, u32)> {
    let i = path.levels.binary_search_by_key(&key[0], |k| k[0]).ok()?;
    if path.levels[i] != key || !(lo..=hi).contains(&key[0]) {
        return None;
    }
    if i > 0 {
        lo = lo.max(path.levels[i - 1][0].checked_add(1)?);
    }
    if let Some(next) = path.levels.get(i + 1) {
        hi = hi.min(next[0].checked_sub(1)?);
    }
    (lo <= hi).then_some((i, lo, hi))
}
pub fn retime(path: &mut Motion, key: selection::Key, at: u32, window: [u32; 2]) -> bool {
    let Some((i, lo, hi)) = limits(path, key, window) else {
        return false;
    };
    if at == key[0] || !(lo..=hi).contains(&at) {
        return false;
    }
    Arc::make_mut(&mut path.levels)[i][0] = at;
    true
}

const PAD: f32 = 9.;
struct Plot {
    start: u32,
    end: u32,
    w: f32,
    h: f32,
}
impl Plot {
    fn x(&self, t: u32) -> f32 {
        PAD + self.w * t.saturating_sub(self.start) as f32
            / self.end.saturating_sub(self.start).max(1) as f32
    }
    fn y(&self, v: u32) -> f32 {
        PAD + self.h * (1. - v as f32 / 100.)
    }
    fn at(&self, x: f32) -> u32 {
        let ratio = ((x - PAD) / self.w).clamp(0., 1.);
        self.start + (ratio as f64 * self.end.saturating_sub(self.start) as f64).round() as u32
    }
    fn point(&self, t: u32, v: u32) -> Point {
        Point::new(self.x(t), self.y(v))
    }
    fn visible(&self, t: u32) -> bool {
        (self.start..=self.end).contains(&t)
    }
    fn hit(&self, p: Point, path: &Motion) -> Option<selection::Key> {
        path.levels
            .iter()
            .copied()
            .filter(|k| self.visible(k[0]))
            .map(|k| (p.distance(self.point(k[0], k[1])), k))
            .filter(|(d, _)| *d <= 7.)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, k)| k)
    }
}
impl Graph {
    fn plot(&self, b: Rectangle) -> Plot {
        Plot {
            start: self.start,
            end: self.end,
            w: (b.width - 2. * PAD).max(1.),
            h: (b.height - 2. * PAD).max(1.),
        }
    }
    fn valid(&self, d: &Drag) -> bool {
        d.window == [self.start, self.end]
            && self.region == d.region
            && Arc::ptr_eq(&d.levels, &self.path.levels)
    }
}
impl canvas::Program<Msg> for Graph {
    type State = Option<Drag>;
    fn update(
        &self,
        s: &mut Self::State,
        e: Event,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> (Status, Option<Msg>) {
        use mouse::Button::{Left, Right};
        use mouse::Event::*;
        use Status::*;
        let a = self.plot(b);
        if s.as_ref().is_some_and(|d| !self.valid(d)) {
            *s = None;
        }
        match e {
            Event::Mouse(ButtonPressed(button @ (Left | Right))) => {
                *s = None;
                if let Some(p) = c.position_in(b) {
                    if let Some(key) = a.hit(p, &self.path) {
                        *s = Some(Drag {
                            region: self.region,
                            window: [self.start, self.end],
                            levels: self.path.levels.clone(),
                            key,
                            down: p,
                            button,
                            at: key[0],
                            value: key[1],
                        });
                        return (Captured, None);
                    }
                    if button == Left {
                        return (Captured, Some(Msg::GoTime(a.at(p.x) as f32 / 1000.)));
                    }
                }
            }
            Event::Mouse(CursorMoved { position }) => {
                if let Some(d) = s {
                    if d.button == Right {
                        let dx = position.x - b.x - d.down.x;
                        let x = a.x(d.key[0]) + dx;
                        if let Some((_, lo, hi)) = limits(&self.path, d.key, d.window) {
                            d.at = if dx.abs() < 2. {
                                d.key[0]
                            } else if (lo..=hi).contains(&self.time)
                                && (x - a.x(self.time)).abs() <= 5.
                            {
                                self.time
                            } else {
                                a.at(x).clamp(lo, hi)
                            };
                        }
                        return (Captured, None);
                    }
                    let delta = d.down.y - (position.y - b.y);
                    d.value = if delta.abs() < 2. {
                        d.key[1]
                    } else {
                        (d.key[1] as f32 + 100. * delta / a.h)
                            .round()
                            .clamp(0., 100.) as u32
                    };
                    return (Captured, None);
                }
            }
            Event::Mouse(ButtonReleased(button))
                if s.as_ref().is_some_and(|d| d.button == button) =>
            {
                if let Some(d) = s.take() {
                    let [t, v, _] = d.key;
                    if button == Right {
                        return (
                            Captured,
                            (d.at != t).then_some(Msg::Motion(motion_ui::Action::Retime(
                                d.region, d.key, d.at,
                            ))),
                        );
                    }
                    let message = if d.value == v {
                        Msg::GoTime(t as f32 / 1000.)
                    } else {
                        Msg::Motion(motion_ui::Action::AdjustLevel(d.region, t, v, d.value))
                    };
                    return (Captured, Some(message));
                }
            }
            Event::Mouse(CursorLeft)
            | Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                ..
            }) => {
                *s = None;
            }
            _ => {}
        }
        (Ignored, None)
    }
    fn mouse_interaction(
        &self,
        s: &Self::State,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> mouse::Interaction {
        if s.as_ref().is_some_and(|d| d.button == mouse::Button::Right) {
            mouse::Interaction::ResizingHorizontally
        } else if s.is_some() {
            mouse::Interaction::ResizingVertically
        } else if let Some(p) = c.position_in(b) {
            if self.plot(b).hit(p, &self.path).is_some() {
                mouse::Interaction::ResizingVertically
            } else {
                mouse::Interaction::Pointer
            }
        } else {
            mouse::Interaction::default()
        }
    }
    fn draw(
        &self,
        s: &Self::State,
        r: &iced::Renderer,
        _: &Theme,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let a = self.plot(b);
        let mut path = self.path.clone();
        let drag = s.as_ref().filter(|d| self.valid(d));
        if let Some(d) = drag {
            if d.button == mouse::Button::Right {
                retime(&mut path, d.key, d.at, d.window);
            } else {
                path.set_level(d.key[0], d.value);
            }
        }
        let mut f = canvas::Frame::new(r, b.size());
        f.fill_rectangle(Point::ORIGIN, b.size(), BG);
        let stroke = |color: Color, width| Stroke::default().with_color(color).with_width(width);
        for v in [0, 50, 100] {
            f.stroke(
                &Path::line(a.point(a.start, v), a.point(a.end, v)),
                stroke(LINE, 1.),
            );
        }
        let visible = path.levels.iter().filter(|k| a.visible(k[0]));
        let line = Path::new(|p| {
            p.move_to(a.point(a.start, path.level(a.start)));
            for k in visible.clone() {
                p.line_to(a.point(k[0], k[1]));
            }
            p.line_to(a.point(a.end, path.level(a.end)));
        });
        f.stroke(&line, stroke(CYAN, 2.));
        for &[start, end] in path.gaps.iter() {
            let (lo, hi) = (start.max(a.start), end.min(a.end));
            if lo < hi {
                f.fill_rectangle(
                    Point::new(a.x(lo), 0.),
                    Size::new((a.x(hi) - a.x(lo)).max(2.), b.height),
                    color!(0xeaaa50, 0.36),
                );
            }
        }
        if a.visible(self.time) {
            f.stroke(
                &Path::line(a.point(self.time, 0), a.point(self.time, 100)),
                stroke(Color::WHITE, 1.),
            );
        }
        for k in visible {
            f.fill(
                &Path::circle(a.point(k[0], k[1]), 3.5),
                if k[0] == self.time {
                    Color::WHITE
                } else {
                    CYAN
                },
            );
        }
        let focus = drag.map(|d| (d.at, d.value)).or_else(|| {
            let p = c.position_in(b)?;
            let t = a.hit(p, &path).map_or_else(|| a.at(p.x), |k| k[0]);
            Some((t, path.level(t)))
        });
        if let Some((t, v)) = focus {
            if let Some(d) = drag.filter(|d| d.button == mouse::Button::Right) {
                f.stroke(
                    &Path::line(a.point(d.key[0], 0), a.point(d.key[0], 100)),
                    stroke(DIM, 1.),
                );
                f.fill(&Path::circle(a.point(d.key[0], v), 3.), DIM);
                f.stroke(
                    &Path::line(a.point(t, 0), a.point(t, 100)),
                    stroke(CYAN, 1.),
                );
            }
            f.fill(&Path::circle(a.point(t, v), 4.), Color::WHITE);
            let x = if a.x(t) > b.width / 2. {
                4.
            } else {
                (b.width - 122.).max(0.)
            };
            let y = if v < 50 { 3. } else { b.height - 23. };
            f.fill_rectangle(Point::new(x, y), Size::new(118., 20.), BG);
            f.fill_text(canvas::Text {
                content: format!(
                    "{:.3}s   {}",
                    t as f64 / 1000.,
                    if path.active(t) {
                        format!("{v}%")
                    } else {
                        "Skip".into()
                    }
                ),
                position: Point::new(x + 4., y + 2.),
                color: Color::WHITE,
                size: iced::Pixels(12.),
                ..Default::default()
            });
        }
        vec![f.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use canvas::Program;
    use mouse::{Button::Left, Event::*};
    fn example() -> Graph {
        let mut path = Motion {
            start: 1000,
            end: Some(3000),
            ..Default::default()
        };
        path.set_level(900, 90);
        path.set_level(2000, 50);
        path.protect(2100, 2200);
        Graph {
            start: 1000,
            path,
            end: 3000,
            time: 2100,
            region: 1,
        }
    }
    fn send(g: &Graph, s: &mut Option<Drag>, event: mouse::Event) -> Option<Msg> {
        let b = Rectangle {
            x: 20.,
            y: 60.,
            width: 218.,
            height: 118.,
        };
        g.update(
            s,
            Event::Mouse(event),
            b,
            mouse::Cursor::Available(Point::new(129., 119.)),
        )
        .1
    }
    #[test]
    fn drag_and_seek() {
        let g = example();
        let mut s = None;
        send(&g, &mut s, ButtonPressed(Left));
        assert!(matches!(send(&g,&mut s,ButtonReleased(Left)),Some(Msg::GoTime(t)) if t==2.));
        send(&g, &mut s, ButtonPressed(Left));
        assert!(send(
            &g,
            &mut s,
            CursorMoved {
                position: Point::new(180., 90.)
            }
        )
        .is_none());
        let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        assert_eq!(
            g.draw(
                &s,
                &renderer,
                &Theme::Dark,
                Rectangle::with_size(Size::new(218., 118.)),
                mouse::Cursor::Unavailable
            )
            .len(),
            1
        );
        assert_eq!(g.path.level(2000), 50);
        assert!(matches!(
            send(&g, &mut s, ButtonReleased(Left)),
            Some(Msg::Motion(motion_ui::Action::AdjustLevel(1, 2000, 50, 79)))
        ));
    }
    #[test]
    fn changed_region_or_keys_cancel_drag() {
        let mut g = example();
        let mut s = None;
        send(&g, &mut s, ButtonPressed(Left));
        g.region = 2;
        assert!(send(&g, &mut s, ButtonReleased(Left)).is_none());
        send(&g, &mut s, ButtonPressed(Left));
        g.path.set_level(2000, 30);
        assert!(send(&g, &mut s, ButtonReleased(Left)).is_none());
    }
    #[test]
    fn trimmed_bounds_and_hidden_keys() {
        let g = example();
        let a = g.plot(Rectangle::with_size(Size::new(218., 118.)));
        assert_eq!((a.at(0.), a.at(109.), a.at(218.)), (1000, 2000, 3000));
        assert!(a.hit(a.point(900, 90), &g.path).is_none());
        assert_eq!(a.at(a.x(2150)), 2150);
    }
    #[test]
    fn zoom_pan_fit_and_trim() {
        use Navigation::*;
        let mut g = example();
        let mut v = View::default().current(1, &g.path, 3000);
        assert_eq!(v.navigate(In, 100).bounds(), [1000, 2000]);
        v = v.navigate(In, 2800);
        assert_eq!(v.bounds(), [2000, 3000]);
        assert_eq!(v.navigate(Center(1500), 0).bounds(), [1000, 2000]);
        assert_eq!(v.navigate(Reveal(2900), 0).bounds(), v.bounds());
        assert_eq!(v.navigate(Reveal(1700), 0).bounds(), [1200, 2200]);
        assert_eq!(v.navigate(Out, 0).bounds(), [1000, 3000]);
        assert_eq!(v.navigate(Fit, 0).bounds(), [1000, 3000]);
        assert_eq!(v.current(2, &g.path, 3000).bounds(), [1000, 3000]);
        g.path.start = 1100;
        assert_eq!(v.current(1, &g.path, 2500).bounds(), [1100, 2500]);
    }
    #[test]
    fn dense_keys_and_long_range() {
        let mut g = example();
        g.path.set_level(2010, 50);
        let mut v = View::default().current(1, &g.path, u32::MAX);
        for _ in 0..35 {
            v = v.navigate(Navigation::In, 2000);
        }
        assert_eq!(v.bounds(), [1950, 2050]);
        [g.start, g.end] = v.bounds();
        let a = g.plot(Rectangle::with_size(Size::new(218., 118.)));
        assert!(a.x(2010) - a.x(2000) > 14.);
        assert_eq!(a.hit(a.point(2010, 50), &g.path).unwrap()[0], 2010);
        assert_eq!(
            v.navigate(Navigation::Center(u32::MAX), 0).bounds(),
            [u32::MAX - 100, u32::MAX]
        );
        assert_eq!(
            View::default()
                .current(1, &g.path, 1040)
                .navigate(Navigation::In, 0)
                .bounds(),
            [1000, 1040]
        );
    }
    #[test]
    fn overview_click_and_view_change() {
        let mut g = example();
        let mut s = None;
        send(&g, &mut s, ButtonPressed(Left));
        let view = View::default()
            .current(1, &g.path, 3000)
            .navigate(Navigation::In, 2000);
        [g.start, g.end] = view.bounds();
        assert!(send(&g, &mut s, ButtonReleased(Left)).is_none());
        let bar = Overview(view, g.path, 2100);
        let b = Rectangle::with_size(Size::new(218., 24.));
        let c = mouse::Cursor::Available(Point::new(59., 10.));
        let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        assert_eq!(bar.draw(&(), &renderer, &Theme::Dark, b, c).len(), 1);
        assert!(matches!(
            bar.update(&mut (), Event::Mouse(ButtonPressed(Left)), b, c)
                .1,
            Some(Msg::Motion(motion_ui::Action::Navigate(
                Navigation::Center(1500)
            )))
        ));
    }
    #[test]
    fn right_drag_snaps_and_previews_without_mutation() {
        use mouse::Button::Right;
        let g = example();
        let mut s = None;
        send(&g, &mut s, ButtonPressed(Right));
        send(
            &g,
            &mut s,
            CursorMoved {
                position: Point::new(142., 80.),
            },
        );
        assert_eq!(s.as_ref().unwrap().at, 2100);
        assert!(send(&g, &mut s, ButtonReleased(Left)).is_none());
        let r = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        assert_eq!(
            g.draw(
                &s,
                &r,
                &Theme::Dark,
                Rectangle::with_size(Size::new(218., 118.)),
                mouse::Cursor::Unavailable
            )
            .len(),
            1
        );
        assert_eq!(g.path.levels[1], [2000, 50, 0]);
        assert!(matches!(
            send(&g, &mut s, ButtonReleased(Right)),
            Some(Msg::Motion(motion_ui::Action::Retime(
                1,
                [2000, 50, 0],
                2100
            )))
        ));
    }
    #[test]
    fn timing_guardrails() {
        let mut p = example().path;
        p.set_level(2020, 80);
        let k = [2000, 50, 0];
        let window = [1950, 2050];
        for at in [1949, 2000, 2020, 2021, 2051] {
            assert!(!retime(&mut p, k, at, window));
        }
        assert!(retime(&mut p, k, 2019, window));
        assert!(!retime(&mut p, k, 2010, window));
        assert_eq!(p.levels[1], [2019, 50, 0]);
        assert_eq!(p.levels[2], [2020, 80, 0]);
        assert!(retime(&mut p, [2019, 50, 0], 1950, window));
    }
    #[test]
    fn right_drag_clamps_and_cancels() {
        use mouse::Button::Right;
        let mut g = example();
        g.path.set_level(2070, 80);
        g.path.set_level(1980, 90);
        let mut s = None;
        send(&g, &mut s, ButtonPressed(Right));
        assert!(send(&g, &mut s, ButtonReleased(Right)).is_none());
        send(&g, &mut s, ButtonPressed(Right));
        for (x, t) in [(20., 1981), (139., 2069), (210., 2069), (129., 2000)] {
            send(
                &g,
                &mut s,
                CursorMoved {
                    position: Point::new(x, 95.),
                },
            );
            assert_eq!(s.as_ref().unwrap().at, t);
        }
        send(
            &g,
            &mut s,
            CursorMoved {
                position: Point::new(100., 92.),
            },
        );
        g.start = 1600;
        assert!(send(&g, &mut s, ButtonReleased(Right)).is_none());
    }
}
