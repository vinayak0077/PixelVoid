use super::*;
#[cfg(test)]
use iced::widget::canvas::{Frame, Geometry, LineCap, LineJoin, Path, Stroke};

pub fn switch(label: &str, on: bool, msg: Msg) -> Element<'static, Msg> {
    w::toggler(on)
        .label(label.to_owned())
        .size(16)
        .spacing(9)
        .text_size(13)
        .width(iced::Length::Shrink)
        .on_toggle(move |_| msg.clone())
        .style(|_, status| {
            use w::toggler::Status::*;
            let hover = matches!(status, Hovered { .. });
            let enabled = matches!(
                status,
                Active { is_toggled: true } | Hovered { is_toggled: true }
            );
            w::toggler::Style {
                background: if enabled {
                    if hover {
                        color!(0x96f4ff)
                    } else {
                        CYAN
                    }
                } else {
                    if hover {
                        color!(0x393939)
                    } else {
                        color!(0x202020)
                    }
                },
                background_border_width: 1.,
                background_border_color: if enabled {
                    CYAN
                } else if hover {
                    TEXT
                } else {
                    color!(0x757575)
                },
                foreground: if enabled { INK } else { TEXT },
                foreground_border_width: 0.,
                foreground_border_color: Color::TRANSPARENT,
            }
        })
        .into()
}

#[derive(Clone, Copy)]
enum Icon {
    Expand,
    Collapse,
    Minimize,
    Maximize,
    Close,
    Undo,
    Redo,
    Trash,
    Play,
    Pause,
    Previous,
    Next,
    Speaker,
    Muted,
    Settings,
    Queue,
    Commands,
    Film,
    Tools,
    Grid,
    List,
    Folder,
    Export,
    Check,
    BoxTool,
    Brush,
    Eraser,
    Polygon,
    Move,
    Hand,
    Fit,
    Back,
    Up,
    Down,
    Right,
    Gauge,
    Chip,
    Spark,
    Keyboard,
    Plus,
    Minus,
    Save,
    Download,
    Chevron,
    OpenChevron,
    Scan,
}
#[cfg(test)]
struct Glyph(Icon, Color);
#[cfg(test)]
impl canvas::Program<Msg> for Glyph {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        use Icon::*;
        let mut frame = Frame::new(
            renderer,
            Size::new(b.x.max(0.) + b.width, b.y.max(0.) + b.height),
        );
        let stroke = Stroke::default()
            .with_width(1.55)
            .with_color(self.1)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round);
        let pt = |x: u8, y: u8| Point::new(x as f32, y as f32);
        let mut draw = |points: &[(u8, u8)], fill: bool| {
            // A horizontal or vertical path has zero-area bounds and can
            // be culled by tiny-skia before the stroke is applied.
            if let &[(x, y), (u, v)] = points {
                if x == u || y == v {
                    frame.fill_rectangle(
                        Point::new(x.min(u) as f32 - 0.75, y.min(v) as f32 - 0.75),
                        Size::new(x.abs_diff(u) as f32 + 1.5, y.abs_diff(v) as f32 + 1.5),
                        self.1,
                    );
                    return;
                }
            }
            let path = Path::new(|p| {
                p.move_to(pt(points[0].0, points[0].1));
                for &(x, y) in &points[1..] {
                    p.line_to(pt(x, y));
                }
                if fill {
                    p.close()
                }
            });
            if fill {
                frame.fill(&path, self.1)
            } else {
                frame.stroke(&path, stroke.clone())
            }
        };
        macro_rules! line {($($x:expr,$y:expr);+) => {draw(&[$(($x,$y)),+],false)}}
        match self.0 {
            Expand => {
                line!(7,3;3,3;3,7);
                line!(13,3;17,3;17,7);
                line!(3,13;3,17;7,17);
                line!(13,17;17,17;17,13);
            }
            Collapse => {
                line!(3,7;7,7;7,3);
                line!(13,3;13,7;17,7);
                line!(3,13;7,13;7,17);
                line!(13,17;13,13;17,13);
            }
            Minimize => line!(4,10;16,10),
            Maximize => line!(4,4;16,4;16,16;4,16;4,4),
            Close => {
                line!(5,5;15,15);
                line!(15,5;5,15);
            }
            Undo | Redo => {
                let x = |n| if matches!(self.0, Undo) { n } else { 20 - n };
                line!(x(7),4;x(3),8;x(7),12);
                let curve = Path::new(|p| {
                    p.move_to(pt(x(3), 8));
                    p.line_to(pt(x(12), 8));
                    p.bezier_curve_to(pt(x(18), 8), pt(x(18), 16), pt(x(12), 16));
                    p.line_to(pt(x(9), 16));
                });
                frame.stroke(&curve, stroke);
            }
            Trash => {
                line!(3,5;17,5);
                line!(8,5;8,3;12,3;12,5);
                line!(5,5;6,17;14,17;15,5);
                line!(9,8;9,14);
                line!(11,8;11,14);
            }
            Play => draw(&[(5, 3), (17, 10), (5, 17)], true),
            Pause => {
                for x in [5, 12] {
                    draw(&[(x, 4), (x + 3, 4), (x + 3, 16), (x, 16)], true)
                }
            }
            Previous | Next => {
                let x = |n| if matches!(self.0, Next) { n } else { 20 - n };
                line!(x(16),4;x(16),16);
                draw(&[(x(4), 4), (x(13), 10), (x(4), 16)], true);
            }
            Speaker | Muted => {
                line!(2,8;5,8;10,4;10,16;5,12;2,12;2,8);
                if matches!(self.0, Muted) {
                    line!(13,8;17,12);
                    line!(17,8;13,12);
                } else {
                    for (x, y, d) in [(13, 7, 2), (16, 5, 3)] {
                        frame.stroke(
                            &Path::new(|p| {
                                p.move_to(pt(x, y));
                                p.bezier_curve_to(
                                    pt(x + d, y + 1),
                                    pt(x + d, 19 - y),
                                    pt(x, 20 - y),
                                )
                            }),
                            stroke.clone(),
                        );
                    }
                }
            }
            Settings => {
                let center = pt(10, 10);
                for n in 0..8 {
                    let a = n as f32 * std::f32::consts::FRAC_PI_4;
                    let at = |r: f32| Point::new(10. + a.cos() * r, 10. + a.sin() * r);
                    frame.fill(&Path::circle(at(7.), 1.35), self.1);
                }
                for radius in [2., 6.] {
                    frame.stroke(&Path::circle(center, radius), stroke.clone())
                }
            }
            Queue => {
                line!(3,6;10,2;17,6;10,10;3,6);
                line!(3,10;10,14;17,10);
                line!(3,14;10,18;17,14);
            }
            Commands => {
                line!(3,4;17,4;17,16;3,16;3,4);
                line!(6,8;8,10;6,12);
                line!(11,12;14,12);
            }
            Film | Tools => {
                line!(2,4;18,4;18,16;2,16;2,4);
                if matches!(self.0, Film) {
                    line!(5,4;5,16);
                    line!(15,4;15,16);
                    for y in [8, 12] {
                        line!(2,y;5,y);
                        line!(15,y;18,y);
                    }
                } else {
                    line!(12,4;12,16);
                    line!(14,7;16,7);
                    line!(14,10;16,10);
                }
            }
            Grid => {
                for x in [3, 11] {
                    for y in [3, 11] {
                        line!(x,y;x+6,y;x+6,y+6;x,y+6;x,y);
                    }
                }
            }
            List => {
                for y in [5, 10, 15] {
                    line!(3,y;4,y);
                    line!(8,y;17,y);
                }
            }
            Folder => {
                line!(2,16;2,4;8,4;10,6;17,6;17,9);
                line!(2,16;5,9;18,9;15,16;2,16);
            }
            Export => {
                line!(10,12;10,2);
                line!(6,6;10,2;14,6);
                line!(3,11;3,17;17,17;17,11);
            }
            BoxTool => {
                for x in [3, 14] {
                    for y in [3, 14] {
                        line!(x,y;x+3,y;x+3,y+3;x,y+3;x,y);
                    }
                }
                line!(6,4;14,4);
                line!(6,16;14,16);
                line!(4,6;4,14);
                line!(16,6;16,14);
            }
            Brush => {
                line!(7,11;15,2;18,5;9,13;7,11);
                line!(7,11;4,12;3,16;2,17;7,17;9,15;9,13);
            }
            Eraser => {
                line!(7,17;2,12;12,2;18,8;9,17;7,17);
                line!(7,8;13,13);
                line!(7,17;18,17);
            }
            Polygon => {
                line!(3,7;12,3;17,12;8,17;3,7);
                for (x, y) in [(3, 7), (12, 3), (17, 12), (8, 17)] {
                    frame.fill(&Path::circle(pt(x, y), 2.), self.1);
                }
            }
            Move => {
                line!(2,10;18,10);
                line!(10,2;10,18);
                line!(7,5;10,2;13,5);
                line!(7,15;10,18;13,15);
                line!(5,7;2,10;5,13);
                line!(15,7;18,10;15,13);
            }
            Hand => {
                line!(7,17;2,10;3,8;6,11;6,4;8,4;9,9;9,2;11,2;12,9;12,4;14,4;15,10;15,7;17,7;17,13;14,18;8,18;7,17);
            }
            Fit => {
                line!(7,3;2,3;2,7);
                line!(13,3;18,3;18,7);
                line!(2,13;2,17;7,17);
                line!(13,17;18,17;18,13);
                line!(6,7;14,7;14,13;6,13;6,7);
            }
            Back => {
                line!(9,4;3,10;9,16);
                line!(3,10;17,10);
            }
            Right => {
                line!(11,4;17,10;11,16);
                line!(3,10;17,10);
            }
            Up => {
                line!(4,9;10,3;16,9);
                line!(10,3;10,17);
            }
            Down => {
                line!(4,11;10,17;16,11);
                line!(10,3;10,17);
            }
            Gauge => {
                line!(3,15;2,12;3,8;6,5;10,4;14,5;17,8;18,12;17,15;3,15);
                line!(10,12;14,8);
            }
            Chip => {
                line!(4,4;16,4;16,16;4,16;4,4);
                line!(8,8;12,8;12,12;8,12;8,8);
                for x in [7, 10, 13] {
                    line!(x,2;x,4);
                    line!(x,16;x,18);
                    line!(2,x;4,x);
                    line!(16,x;18,x);
                }
            }
            Spark => {
                line!(8,3;10,9;15,11;10,13;8,18;6,13;1,11;6,9;8,3);
                line!(15,2;15,7);
                line!(13,4;18,4);
            }
            Keyboard => {
                line!(1,5;19,5;19,16;1,16;1,5);
                for x in [4, 8, 12, 16] {
                    line!(x,8;x+1,8);
                    line!(x,11;x+1,11);
                }
                line!(7,14;13,14);
            }
            Plus => {
                line!(3,10;17,10);
                line!(10,3;10,17);
            }
            Minus => line!(3,10;17,10),
            Save => {
                line!(3,3;14,3;17,6;17,17;3,17;3,3);
                line!(7,3;7,8;13,8;13,3);
                line!(7,17;7,12;13,12;13,17);
            }
            Download => {
                line!(10,2;10,13);
                line!(5,8;10,13;15,8);
                line!(3,13;3,17;17,17;17,13);
            }
            Chevron => line!(8,5;13,10;8,15),
            OpenChevron => line!(5,8;10,13;15,8),
            Scan => {
                line!(7,3;3,3;3,7);
                line!(13,3;17,3;17,7);
                line!(3,13;3,17;7,17);
                line!(13,17;17,17;17,13);
                line!(1,10;19,10);
            }
            Check => line!(3,10;8,15;17,5),
        }
        vec![frame.into_geometry()]
    }
}

pub fn content(
    label: &str,
    m: &Msg,
    on: bool,
    primary: bool,
) -> (Element<'static, Msg>, Option<&'static str>) {
    use commands::Action as C;
    use Icon::*;
    let small = !matches!(m, Msg::Edit(editor::Edit::Redo))
        && matches!(
            m,
            Msg::Settings(_)
                | Msg::Motion(_)
                | Msg::MoveBox(..)
                | Msg::Edit(_)
                | Msg::ImportMask
                | Msg::SaveMask
                | Msg::LoadProfile
                | Msg::SaveProfile
                | Msg::Mode(_)
                | Msg::White(_)
                | Msg::Custom
                | Msg::Lama
                | Msg::Estimate(_)
                | Msg::Learn
                | Msg::Heat
                | Msg::SetIn
                | Msg::SetOut
                | Msg::Full
                | Msg::Open(_)
        );
    let size = if small { 13 } else { 14 };
    let (icon, tip) = match m {
        Msg::Edit(editor::Edit::Tool(t)) => match t {
            Tool::Box => (BoxTool, Some("Rectangle")),
            Tool::Brush => (Brush, Some("Brush")),
            Tool::Erase => (Eraser, Some("Eraser")),
            Tool::Polygon => (Polygon, Some("Polygon")),
            Tool::Move => (Move, Some("Move selection")),
            Tool::Pan => (Hand, Some("Pan view")),
        },
        Msg::Edit(editor::Edit::Fit) => (Fit, Some("Fit to window")),
        Msg::Edit(editor::Edit::Delete) => (Trash, Some("Delete this region")),
        Msg::Edit(editor::Edit::Morph(true)) => (Plus, Some("Grow by one pixel")),
        Msg::Edit(editor::Edit::Morph(false)) => (Minus, Some("Shrink by one pixel")),
        Msg::MoveBox(-1, 0) => (Back, Some("Move left")),
        Msg::MoveBox(1, 0) => (Right, Some("Move right")),
        Msg::MoveBox(0, -1) => (Up, Some("Move up")),
        Msg::MoveBox(0, 1) => (Down, Some("Move down")),
        Msg::Previous => (Back, Some("Back")),
        Msg::Open(_) if label == "Up" => (Up, Some("Parent folder")),
        Msg::Open(_) => {
            return (
                row![
                    gallery::folder_icon(label, gallery::IconSize::Sidebar, on),
                    text(label.to_owned()).size(size)
                ]
                .spacing(8)
                .align_y(iced::Center)
                .into(),
                None,
            )
        }
        Msg::Settings(settings::Change::Tab(i)) => (
            match i {
                0 => Settings,
                1 => Gauge,
                2 => Export,
                3 => Chip,
                4 => Spark,
                _ => Keyboard,
            },
            None,
        ),
        Msg::Settings(settings::Change::Back) | Msg::Output(export_ui::Change::Close) => {
            (Back, None)
        }
        Msg::SaveMask => (Save, Some("Save mask")),
        Msg::ImportMask => (Download, Some("Import mask")),
        Msg::SaveProfile => (Save, Some("Save profile")),
        Msg::LoadProfile => (Folder, Some("Open profile")),
        Msg::Estimate(eco::Mode::Single) if label == "Detect watermark" => {
            (Scan, Some("Detect watermark"))
        }
        Msg::Motion(motion_ui::Action::Prev) => (Back, Some("Previous keyframe")),
        Msg::Motion(motion_ui::Action::Next) => (Right, Some("Next keyframe")),
        Msg::Motion(motion_ui::Action::Remove) => (Trash, Some("Remove keyframe")),
        Msg::Motion(motion_ui::Action::Add) => (Plus, None),
        Msg::Screen if label.starts_with("Exit") => (Collapse, Some("Exit fullscreen   F11")),
        Msg::Screen => (Expand, Some("Fullscreen   F11")),
        Msg::Quit => (Close, Some("Close window")),
        Msg::CommandMenu(C::Minimize) => (Minimize, Some("Minimize")),
        Msg::CommandMenu(C::Maximize) => (Maximize, Some("Maximize or restore")),
        Msg::CommandMenu(C::Toggle) => (Commands, Some("Commands   F1")),
        Msg::Settings(settings::Change::Open) => (Settings, Some("Settings")),
        Msg::Batch(batch::Action::Open) => (Queue, Some("Export queue")),
        Msg::Undo => (Undo, Some("Undo")),
        Msg::Edit(editor::Edit::Redo) => (Redo, Some("Redo")),
        Msg::Clear => (Trash, Some("Clear selections")),
        Msg::Play if label == "Pause" => (Pause, Some("Pause")),
        Msg::Play => (Play, Some("Play")),
        Msg::Step(true) => (Next, Some("Next frame   .")),
        Msg::Step(false) => (Previous, Some("Previous frame   ,")),
        Msg::Mute if on => (Speaker, Some("Mute preview")),
        Msg::Mute => (Muted, Some("Unmute preview")),
        Msg::Strip => (
            Film,
            Some(if on {
                "Hide filmstrip"
            } else {
                "Show filmstrip"
            }),
        ),
        Msg::Panel => (Tools, Some("Toggle tools   F6")),
        Msg::Layout(true) => (List, Some("List view")),
        Msg::Layout(false) => (Grid, Some("Grid view")),
        Msg::Browse if label == "Open" => (Folder, Some("Open file")),
        Msg::Browse if label != "Back to editor" => (Folder, None),
        Msg::Export | Msg::Output(export_ui::Change::Start) => (Export, None),
        Msg::Settings(settings::Change::Save) => (Check, None),
        _ => return (text(label.to_owned()).size(size).into(), None),
    };
    let tone = if primary {
        0
    } else if on {
        1
    } else {
        2
    };
    let edge = if small { 16 } else { 19 };
    let glyph = w::image(icon_handle(icon, tone)).width(edge).height(edge);
    if tip.is_some() {
        (glyph.into(), tip)
    } else {
        (
            row![glyph, text(label.to_owned()).size(size)]
                .spacing(7)
                .align_y(iced::Center)
                .into(),
            None,
        )
    }
}

// Generate the coverage atlas once at double resolution. Iced 0.13's
// software canvas offsets translated paths on scaled displays.
#[cfg(test)]
#[test]
fn icon_coverage() {
    use Icon::*;
    let mut masks: Vec<u8> = Vec::new();
    for icon in [
        Expand,
        Collapse,
        Minimize,
        Maximize,
        Close,
        Undo,
        Redo,
        Trash,
        Play,
        Pause,
        Previous,
        Next,
        Speaker,
        Muted,
        Settings,
        Queue,
        Commands,
        Film,
        Tools,
        Grid,
        List,
        Folder,
        Export,
        Check,
        BoxTool,
        Brush,
        Eraser,
        Polygon,
        Move,
        Hand,
        Fit,
        Back,
        Up,
        Down,
        Right,
        Gauge,
        Chip,
        Spark,
        Keyboard,
        Plus,
        Minus,
        Save,
        Download,
        Chevron,
        OpenChevron,
        Scan,
    ] {
        let (w, h, scale) = (40, 40, 2.);
        let vp = iced::advanced::graphics::Viewport::with_physical_size(Size::new(w, h), scale);

        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let mut ui = iced_runtime::UserInterface::build(
            canvas(Glyph(icon, Color::WHITE)).width(20).height(20),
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
        let mut pix = tiny_skia::Pixmap::new(w, h).unwrap();
        let mut mask = tiny_skia::Mask::new(w, h).unwrap();
        renderer.draw::<&str>(
            &mut pix.as_mut(),
            &mut mask,
            &vp,
            &[Rectangle::with_size(vp.logical_size())],
            Color::BLACK,
            &[],
        );

        let alpha: Vec<_> = pix.data().chunks_exact(4).map(|p| p[0]).collect();
        assert!(alpha.iter().filter(|&&v| v > 128).count() > 30);
        if matches!(icon, Redo | Next) {
            let previous = masks[masks.len() - 1600..].to_vec();
            masks.extend(
                previous
                    .chunks_exact(40)
                    .flat_map(|row| row.iter().rev().copied()),
            );
        } else {
            masks.extend(alpha);
        }
    }
    if std::env::var_os("PIXELVOID_BAKE_ICONS").is_some() {
        std::fs::write("src/icons.bin", &masks).unwrap();
    } else {
        assert!(masks.as_slice() == include_bytes!("icons.bin"));
    }
}

fn icon_handle(icon: Icon, tone: usize) -> w::image::Handle {
    use std::sync::OnceLock;
    const COUNT: usize = Icon::Scan as usize + 1;
    const MASKS: &[u8; COUNT * 1600] = include_bytes!("icons.bin");
    static IMAGES: [OnceLock<w::image::Handle>; COUNT * 3] = [const { OnceLock::new() }; COUNT * 3];
    let index = icon as usize;
    IMAGES[index * 3 + tone]
        .get_or_init(|| {
            let [r, g, b, _] = [INK, CYAN, TEXT][tone].into_rgba8();
            let data = MASKS[index * 1600..(index + 1) * 1600]
                .iter()
                .flat_map(|&a| [r, g, b, a])
                .collect::<Vec<_>>();
            w::image::Handle::from_rgba(40, 40, data)
        })
        .clone()
}

pub fn section(title: &str, open: bool, msg: Msg) -> Element<'static, Msg> {
    let chevron = if open {
        Icon::OpenChevron
    } else {
        Icon::Chevron
    };
    button(
        row![
            heading(title, 13),
            horizontal_space(),
            w::image(icon_handle(chevron, if open { 1 } else { 2 }))
                .width(15)
                .height(15)
        ]
        .align_y(iced::Center),
    )
    .width(Fill)
    .padding([6, 4])
    .style(|_, s| button::Style {
        background: matches!(s, button::Status::Hovered | button::Status::Pressed)
            .then_some(HOVER.into()),
        border: iced::border::rounded(4),
        ..Default::default()
    })
    .on_press(msg)
    .into()
}
pub fn note(label: &str) -> Element<'static, Msg> {
    text(label.to_owned())
        .size(13)
        .line_height(1.35)
        .color(DIM)
        .into()
}
