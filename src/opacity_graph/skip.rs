use super::*;
pub struct Lane(pub View, pub Motion, pub u32);
pub struct StrokeState {
    region: usize,
    window: [u32; 2],
    gaps: Arc<Vec<[u32; 2]>>,
    button: mouse::Button,
    anchor: f32,
    from: u32,
    to: u32,
}
impl Lane {
    fn plot(&self, b: Rectangle) -> Plot {
        let [start, end] = self.0.bounds();
        Plot {
            start,
            end,
            w: (b.width - 2. * PAD).max(1.),
            h: 1.,
        }
    }
    fn valid(&self, d: &StrokeState) -> bool {
        d.region == self.0.scope.0
            && d.window == self.0.bounds()
            && Arc::ptr_eq(&self.1.gaps, &d.gaps)
    }
}
impl StrokeState {
    fn interval(&self) -> [u32; 2] {
        [self.from.min(self.to), self.from.max(self.to)]
    }
    fn restore(&self) -> bool {
        self.button == mouse::Button::Right
    }
}
impl canvas::Program<Msg> for Lane {
    type State = Option<StrokeState>;
    fn update(
        &self,
        s: &mut Self::State,
        e: Event,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> (Status, Option<Msg>) {
        use mouse::{
            Button::{Left, Right},
            Event::*,
        };
        use Status::*;
        if s.as_ref().is_some_and(|d| !self.valid(d)) {
            *s = None;
        }
        let a = self.plot(b);
        match e {
            Event::Mouse(ButtonPressed(button @ (Left | Right))) => {
                *s = None;
                if let Some(p) = c.position_in(b) {
                    let t = a.at(p.x);
                    *s = Some(StrokeState {
                        region: self.0.scope.0,
                        window: self.0.bounds(),
                        gaps: self.1.gaps.clone(),
                        button,
                        anchor: p.x,
                        from: t,
                        to: t,
                    });
                    return (Captured, None);
                }
            }
            Event::Mouse(CursorMoved { position }) => {
                if let Some(d) = s {
                    let x = position.x - b.x;
                    d.to = if (x - d.anchor).abs() < 2. {
                        d.from
                    } else {
                        a.at(x)
                    };
                    return (Captured, None);
                }
            }
            Event::Mouse(ButtonReleased(button))
                if s.as_ref().is_some_and(|d| d.button == button) =>
            {
                if let Some(d) = s.take() {
                    return (
                        Captured,
                        (d.from != d.to).then_some(Msg::Motion(motion_ui::Action::SkipSpan(
                            d.region,
                            d.interval(),
                            d.restore(),
                        ))),
                    );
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
        _: &Self::State,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> mouse::Interaction {
        if c.is_over(b) {
            mouse::Interaction::Crosshair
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
        let mut f = canvas::Frame::new(r, b.size());
        let amber = color!(0xeaaa50);
        let mut preview = self.1.clone();
        let mut label = "Skipped intervals".to_owned();
        let mut ink = DIM;
        let mut guide = None;
        if let Some(d) = s.as_ref().filter(|d| self.valid(d)) {
            let [l, h] = d.interval();
            let restore = d.restore();
            if l < h {
                let ok = if restore {
                    preview.unprotect(l, h)
                } else {
                    preview.protect(l, h)
                };
                ink = if !ok {
                    color!(0xff7777)
                } else if restore {
                    CYAN
                } else {
                    amber
                };
                let verb = if !ok {
                    "Limit"
                } else if restore {
                    "Restore"
                } else {
                    "Skip"
                };
                label = format!(
                    "{verb}   {:.3} – {:.3} s",
                    l as f64 / 1000.,
                    h as f64 / 1000.
                );
                guide = Some([l, h]);
            }
        } else if let Some(p) = c.position_in(b) {
            let t = a.at(p.x);
            label = format!("Skip timeline   {:.3} s", t as f64 / 1000.);
            guide = Some([t, t]);
        }
        f.fill_text(canvas::Text {
            content: label,
            position: Point::new(PAD, 1.),
            color: ink,
            size: iced::Pixels(12.),
            ..Default::default()
        });
        f.fill_rectangle(Point::new(PAD, 21.), Size::new(a.w, 18.), LINE);
        for &[lo, hi] in preview.gaps.iter() {
            let (l, h) = (lo.max(a.start), hi.min(a.end));
            if l < h {
                f.fill_rectangle(
                    Point::new(a.x(l), 21.),
                    Size::new((a.x(h) - a.x(l)).max(1.), 18.),
                    amber,
                );
            }
        }
        if a.visible(self.2) {
            f.fill_rectangle(
                Point::new(a.x(self.2), 19.),
                Size::new(1., 22.),
                Color::WHITE,
            );
        }
        if let Some(pair) = guide {
            for t in pair {
                f.fill_rectangle(Point::new(a.x(t), 18.), Size::new(1., 24.), ink);
            }
        }
        vec![f.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use canvas::Program;
    use mouse::{Button::*, Event::*};
    fn example() -> Lane {
        let mut path = Motion {
            start: 1000,
            end: Some(3000),
            ..Default::default()
        };
        path.protect(1200, 2900);
        Lane(View::default().current(2, &path, 3000), path, 2000)
    }
    fn send(l: &Lane, s: &mut Option<StrokeState>, e: mouse::Event) -> Option<Msg> {
        l.update(
            s,
            Event::Mouse(e),
            Rectangle::with_size(Size::new(218., 44.)),
            mouse::Cursor::Available(Point::new(159., 30.)),
        )
        .1
    }
    #[test]
    fn reverse_drag_previews_and_splits() {
        let l = example();
        let mut s = None;
        send(&l, &mut s, ButtonPressed(Right));
        send(
            &l,
            &mut s,
            CursorMoved {
                position: Point::new(59., 30.),
            },
        );
        let r = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        assert_eq!(
            l.draw(
                &s,
                &r,
                &Theme::Dark,
                Rectangle::with_size(Size::new(218., 44.)),
                mouse::Cursor::Unavailable
            )
            .len(),
            1
        );
        assert_eq!(&*l.1.gaps, &[[1200, 2900]]);
        assert!(matches!(
            send(&l, &mut s, ButtonReleased(Right)),
            Some(Msg::Motion(motion_ui::Action::SkipSpan(
                2,
                [1500, 2500],
                true
            )))
        ));
    }
    #[test]
    fn click_and_stale_skip_drag_cancel() {
        let mut l = example();
        let mut s = None;
        send(&l, &mut s, ButtonPressed(Left));
        assert!(send(&l, &mut s, ButtonReleased(Left)).is_none());
        send(&l, &mut s, ButtonPressed(Left));
        send(
            &l,
            &mut s,
            CursorMoved {
                position: Point::new(400., 30.),
            },
        );
        l.1.protect(2950, 2999);
        assert!(send(&l, &mut s, ButtonReleased(Left)).is_none());
        send(&l, &mut s, ButtonPressed(Left));
        send(
            &l,
            &mut s,
            CursorMoved {
                position: Point::new(400., 30.),
            },
        );
        assert!(matches!(
            send(&l, &mut s, ButtonReleased(Left)),
            Some(Msg::Motion(motion_ui::Action::SkipSpan(
                2,
                [2500, 3000],
                false
            )))
        ));
    }
}
