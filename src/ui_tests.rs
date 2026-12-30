use super::*;
#[test]
fn render_editor() {
    let mut app = App::default();
    app.m = Some(Media {
        path: "Example.mp4".into(),
        w: 320,
        h: 180,
        duration: 6.,
        still: false,
    });
    let frame = |rgb: [u8; 4]| w::image::Handle::from_rgba(320, 180, rgb.repeat(320 * 180));
    app.img = Some(frame([90, 90, 90, 255]));
    app.edit(Edit::Down([80., 30.], false));
    app.edit(Edit::Drag([140., 110.], [0.; 2]));
    app.edit(Edit::Up);
    app.edit(Edit::Tool(Tool::Brush));
    app.edit(Edit::Down([180., 60.], false));
    app.edit(Edit::Drag([240., 120.], [0.; 2]));
    app.edit(Edit::Up);
    assert_eq!(app.ed.hist.now.regions.len(), 2);
    app.motion_panel = true;
    for i in 0..=22 {
        if i < 5 {
            app.motion_panel = i != 1 && i != 3;
            app.sections[Section::Timing as usize] = i == 2;
            app.sections[Section::Mask as usize] = i == 3;
            app.sections[Section::Files as usize] = i == 3;
        }
        if i == 22 {
            app = App::default();
        }
        if i == 7 {
            app.out.open = true;
            app.out.available(
                [
                    "libx264",
                    "libx265",
                    "libaom-av1",
                    "h264_nvenc",
                    "h264_amf",
                    "h264_qsv",
                ]
                .map(String::from)
                .to_vec(),
            );
            app.m.as_mut().unwrap().w = 3840;
            app.m.as_mut().unwrap().h = 2160;
            app.out.options.folder = r"C:\Users\Example\Videos".into();
            app.status = "Existing files are never replaced.".into();
        }
        if i == 12 {
            app.progress = Some(0.4);
        }
        if i == 13 {
            app.progress = None;
            app.out.open = false;
            app.batch.example();
        }
        if i == 22 {
            app.settings.open = false;
        } else if i >= 20 {
            app.settings.open = false;
            app.commands.custom = true;
            app.commands.open = i == 21;
        } else if i >= 14 {
            app.batch.open = false;
            app.settings.open = true;
            app.settings
                .change(settings::Change::Tab((i - 14) as usize));
            while app.settings.busy() {
                std::thread::sleep(Duration::from_millis(5));
                app.settings.tick();
            }
        }
        let scale = if i == 6 || i >= 12 {
            1.
        } else {
            1. + (i % 5) as f64 / 4.
        };
        if i == 6 {
            app.ed.split = true;
        }
        if i == 5 {
            app.ed.compare = true;
            app.after = true;
            app.ed.original = Some(frame([190, 190, 190, 255]));
        }
        let (w, h) = if i == 0 || (13..=21).contains(&i) {
            (820, 520)
        } else {
            ((1160. * scale) as u32, (730. * scale) as u32)
        };
        let vp = iced::advanced::graphics::Viewport::with_physical_size(Size::new(w, h), scale);
        app.update(Msg::Resize(
            vp.logical_size().width,
            vp.logical_size().height,
        ));
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let mut ui = iced_runtime::UserInterface::build(
            app.framed(),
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
            BG,
            &[],
        );
        if std::env::var_os("PIXELVOID_CAPTURE").is_some() {
            std::fs::write(format!("target/ui{i}.rgba"), pix.data()).unwrap()
        }
        // Sample the reference surfaces, including the gap below Settings
        // navigation. The software renderer writes BGRA coverage here.
        let samples: &[(u32, u32, Color)] = match i {
            14 => &[
                (70, 380, BG),
                (205, 390, BG),
                (300, 490, BAR),
                (155, 150, BAR),
            ],
            0 => &[(6, 9, BAR), (480, 512, BAR), (585, 102, BAR)],
            11 => &[(10, 12, BAR), (10, 380, BG), (10, 890, BAR)],
            13 => &[(6, 8, BAR), (6, 500, BAR)],
            22 => &[(12, 12, BAR), (200, 310, BG), (400, 715, BAR)],
            _ => &[],
        };
        for &(x, y, surface) in samples {
            let p = pix.pixel(x, y).unwrap();
            let [r, g, b, _] = surface.into_rgba8();
            assert_eq!(
                (p.red(), p.green(), p.blue()),
                (b, g, r),
                "screen {i} at {x}, {y}"
            );
        }
        if i == 0 {
            // Both sample selections extend below the midpoint. The cyan
            // brush outline must still be visible near its bottom edge.
            assert!(
                (240..296).any(|y| (280..430)
                    .filter(|&x| {
                        let pixel = pix.pixel(x, y).unwrap();
                        pixel.green() > 140 && pixel.red().abs_diff(pixel.blue()) > 45
                    })
                    .count()
                    > 65),
                "compact editor clipped the brush outline"
            );
        }
        if i == 5 || i == 6 {
            assert_eq!(pix.pixel(300, 350).unwrap().red(), 190);
            assert_eq!(pix.pixel(640, 350).unwrap().red(), 90)
        }
    }
}

#[test]
fn edit_history_and_view() {
    let mut app = App::default();
    app.m = Some(Media {
        path: "Example.png".into(),
        w: 320,
        h: 180,
        duration: 0.,
        still: true,
    });
    app.edit(Edit::Down([10., 15.], false));
    app.edit(Edit::Drag([50., 45.], [0.; 2]));
    app.edit(Edit::Up);
    app.edit(Edit::Tool(Tool::Move));
    app.edit(Edit::Down([21., 21.], false));
    app.edit(Edit::Drag([31., 31.], [0.; 2]));
    app.edit(Edit::Up);
    assert_eq!(app.ed.current().unwrap().bounds, [20, 25, 40, 30]);
    app.update(Msg::ResizeCorner([20., 25.]));
    app.edit(Edit::Drag([90., 75.], [0.; 2]));
    app.edit(Edit::Up);
    assert_eq!(app.ed.current().unwrap().bounds, [20, 25, 70, 50]);
    app.update(Msg::Undo);
    assert_eq!(app.ed.current().unwrap().bounds, [20, 25, 40, 30]);
    app.edit(Edit::Redo);
    app.edit(Edit::Zoom([0.8, 0.7], 3.));
    app.edit(Edit::StartPan);
    app.edit(Edit::Drag([0.; 2], [0.1, 0.1]));
    app.edit(Edit::Up);
    assert_eq!(app.ed.zoom, 3.);
    assert_eq!(app.ed.current().unwrap().bounds, [20, 25, 70, 50]);
    app.edit(Edit::Fit);
    assert_eq!(app.ed.zoom, 1.);
    app.edit(Edit::Delete);
    assert!(app.ed.current().is_none());
    app.update(Msg::Undo);
    assert!(app.ed.current().is_some());
}

#[test]
fn independent_settings_and_join() {
    let mut a = App::default();
    a.m = Some(Media {
        path: "test.png".into(),
        w: 320,
        h: 180,
        duration: 0.,
        still: true,
    });
    a.edit(Edit::Tool(Tool::Brush));
    let stroke = |a: &mut App, x| {
        a.edit(Edit::Down([x, 60.], false));
        a.edit(Edit::Up);
    };
    stroke(&mut a, 40.);
    a.update(Msg::Alpha(15));
    a.edit(Edit::Join);
    stroke(&mut a, 65.);
    assert_eq!(a.ed.hist.now.regions.len(), 1);
    assert_eq!(a.ed.current().unwrap().bounds[2], 49);
    a.edit(Edit::Join);
    stroke(&mut a, 125.);
    a.update(Msg::White(false));
    a.update(Msg::Alpha(40));
    a.edit(Edit::Feather(3));
    a.edit(Edit::Next);
    assert!(a.treatment().white);
    assert_eq!(a.treatment().opacity, 15);
    assert_eq!(a.treatment().feather, 0);
    a.edit(Edit::Next);
    assert!(!a.treatment().white);
    assert_eq!(a.treatment().opacity, 40);
    assert_eq!(a.treatment().feather, 3);
}

#[test]
fn custom_colour_and_profile_undo() {
    let mut app = App::default();
    app.m = Some(Media {
        path: "sample.png".into(),
        w: 320,
        h: 180,
        duration: 0.,
        still: true,
    });
    app.edit(Edit::Down([30., 40.], false));
    app.edit(Edit::Drag([70., 85.], [0., 0.]));
    app.edit(Edit::Up);
    app.update(Msg::Custom);
    for (i, v) in [25, 90, 150].into_iter().enumerate() {
        app.update(Msg::Channel(i, v))
    }
    assert_eq!(app.fix().unwrap().rgb, Some([25, 90, 150]));
    let scene = app.ed.hist.now.clone();
    app.update(Msg::White(false));
    assert_eq!(app.treatment().color(), [0; 3]);
    let (tx, rx) = sync_channel(1);
    app.rx = Some(rx);
    tx.send(Event::Profile(scene)).unwrap();
    app.update(Msg::Tick);
    assert_eq!(app.treatment().color(), [25, 90, 150]);
    app.update(Msg::Undo);
    assert_eq!(app.treatment().color(), [0; 3]);
    assert!(browser::visible(
        std::path::Path::new("A.PVOID"),
        false,
        3,
        ""
    ));
    assert!(!browser::visible(
        std::path::Path::new("A.PVOID"),
        false,
        1,
        ""
    ));
}
#[test]
fn manual_path() {
    use motion_ui::Action::*;
    let mut a = App::default();
    a.m = Some(Media {
        path: "test.mp4".into(),
        w: 320,
        h: 180,
        duration: 3.,
        still: false,
    });
    a.edit(Edit::Down([30., 40.], false));
    a.edit(Edit::Drag([70., 85.], [0., 0.]));
    a.edit(Edit::Up);
    a.motion_action(Add);
    a.at = 2.;
    a.edit(Edit::Down([40., 50.], false));
    a.edit(Edit::Drag([120., 70.], [0., 0.]));
    a.edit(Edit::Up);
    a.at = 1.;
    assert_eq!(a.ed.current().unwrap().at(1.), [70, 50, 40, 45]);
    a.update(Msg::MoveBox(1, -1));
    assert_eq!(a.ed.current().unwrap().at(1.), [71, 49, 40, 45]);
    a.motion_action(Remove);
    assert_eq!(a.ed.current().unwrap().motion.keys.len(), 2);
    a.update(Msg::Undo);
    assert_eq!(a.ed.current().unwrap().motion.keys.len(), 3);
    a.motion_action(Start);
    a.at = 2.;
    a.motion_action(End);
    let path = &a.ed.current().unwrap().motion;
    assert!(!path.active(999) && path.active(1000) && !path.active(2000));
    a.motion_action(Clear);
    assert_eq!(a.ed.current().unwrap().at(0.), [110, 60, 40, 45]);
    assert_eq!(a.ed.current().unwrap().motion.start, 1000);
    a.at = 1.2;
    a.motion_action(Protect);
    a.at = 1.3;
    a.motion_action(Protect);
    assert_eq!(
        a.ed.current().unwrap().motion.gaps.as_slice(),
        &[[1200, 1400]]
    );
    a.at = 1.375;
    a.motion_action(SetEdge(0, false));
    assert!(!a.ed.current().unwrap().motion.active(1374));
    assert!(a.ed.current().unwrap().motion.active(1375));
    a.motion_action(Restore(0));
    assert!(a.ed.current().unwrap().motion.active(1300));
    a.update(Msg::Undo);
    assert!(!a.ed.current().unwrap().motion.active(1300));
}

#[test]
fn export_controls() {
    use export_ui::Change::*;
    let mut app = App::default();
    app.m = Some(Media {
        path: "demo.mp4".into(),
        w: 1080,
        h: 1920,
        duration: 10.,
        still: false,
    });
    app.out.open = true;
    app.out.available(vec!["libx264".into(), "av1_qsv".into()]);
    app.update(Msg::Output(Codec(2)));
    assert_eq!(app.out.options.device, 2);
    assert!(app.out.options.bitrate.is_some());
    app.update(Msg::Output(Size(1280)));
    assert_eq!(app.out.options.size(app.m.as_ref().unwrap()), (720, 1280));
    app.update(Msg::Output(Folder(
        std::env::current_dir().unwrap().display().to_string(),
    )));
    app.update(Msg::Output(Pick));
    assert!(app.browse && app.gallery.entries.iter().all(|p| p.is_dir()));
    app.update(Msg::Output(Use(true)));
    assert!(!app.browse && app.out.open);
    app.update(Msg::Output(Close));
    assert!(!app.out.open);
}

#[test]
fn missing_lama_prompt() {
    let mut a = App::default();
    a.settings.saved.folder = std::env::temp_dir()
        .join(format!("pixelvoid-absent-{}", std::process::id()))
        .display()
        .to_string();
    a.m = Some(Media {
        path: "test.png".into(),
        w: 800,
        h: 600,
        duration: 0.,
        still: true,
    });
    a.edit(Edit::Down([60., 80.], false));
    a.edit(Edit::Drag([100., 130.], [0.; 2]));
    a.edit(Edit::Up);
    a.update(Msg::Lama);
    assert!(a.ask_lama);
    a.update(Msg::CancelLama);
    assert!(!a.ask_lama && !a.treatment().ai && !a.treatment().fill);
    a.update(Msg::Lama);
    a.update(Msg::SkipLama);
    assert!(a.treatment().fill && !a.ask_lama);
    a.m.as_mut().unwrap().still = false;
    a.m.as_mut().unwrap().duration = 3.;
    a.update(Msg::Lama);
    assert!(a.ask_lama && !a.treatment().ai);
    a.update(Msg::CancelLama);
    assert!(!a.ask_lama && !a.treatment().ai && a.treatment().fill);
}
#[test]
fn clean_frame_history() {
    use motion_ui::Action::*;
    let mut a = App::default();
    a.m = Some(Media {
        path: "test.mp4".into(),
        w: 320,
        h: 180,
        duration: 3.,
        still: false,
    });
    a.edit(Edit::Down([30., 40.], false));
    a.edit(Edit::Drag([70., 85.], [0., 0.]));
    a.edit(Edit::Up);
    a.at = 3.;
    a.motion_action(Reference);
    assert_eq!(a.ed.current().unwrap().motion.reference, None);
    a.at = 0.75;
    a.motion_action(Reference);
    assert_eq!(a.ed.current().unwrap().motion.reference, Some(750));
    assert!(a.treatment().fill);
    a.update(Msg::Undo);
    assert_eq!(a.ed.current().unwrap().motion.reference, None);
    a.edit(Edit::Redo);
    assert_eq!(a.ed.current().unwrap().motion.reference, Some(750));
    a.update(Msg::Mode(false));
    assert_eq!(a.ed.current().unwrap().motion.reference, None);
    a.update(Msg::Undo);
    assert_eq!(a.ed.current().unwrap().motion.reference, Some(750));
    a.motion_action(Reference);
    assert_eq!(a.ed.current().unwrap().motion.reference, None);
}

#[test]
fn background_alignment_history() {
    use motion_ui::Action::*;
    let mut a = App::default();
    a.m = Some(Media {
        path: "test.mp4".into(),
        w: 320,
        h: 180,
        duration: 3.,
        still: false,
    });
    a.edit(Edit::Down([30., 40.], false));
    a.edit(Edit::Drag([70., 85.], [0., 0.]));
    a.edit(Edit::Up);
    a.motion_action(Reference);
    let mut path = a.ed.current().unwrap().motion.clone();
    path.source_keys = Arc::new(vec![[0, 30, 40], [1000, 50, 50]]);
    let (tx, rx) = sync_channel(1);
    a.rx = Some(rx);
    tx.send(Event::Tracked(path.clone(), "Aligned".into()))
        .unwrap();
    a.update(Msg::Tick);
    assert_eq!(a.ed.current().unwrap().motion, path);
    a.motion_action(ResetAlignment);
    assert!(a.ed.current().unwrap().motion.source_keys.is_empty());
    a.update(Msg::Undo);
    assert_eq!(a.ed.current().unwrap().motion, path);
    a.update(Msg::MoveBox(1, 0));
    assert!(a.ed.current().unwrap().motion.source_keys.is_empty());
    a.update(Msg::Undo);
    assert_eq!(a.ed.current().unwrap().motion, path);
    a.motion_action(Reference);
    assert!(a.ed.current().unwrap().motion.source_keys.is_empty());
}

#[test]
fn timeline_rollover() {
    assert_eq!(source_clock(59.9996), "01:00.000");
    assert_eq!(source_clock(36000.426667), "10:00:00.427");
}

#[test]
fn two_ink_estimate_is_one_edit() {
    let mut a = App::default();
    a.m = Some(Media {
        path: "sample.mp4".into(),
        w: 320,
        h: 180,
        duration: 3.,
        still: false,
    });
    a.edit(Edit::Down([30., 40.], false));
    a.edit(Edit::Drag([70., 85.], [0., 0.]));
    a.edit(Edit::Up);
    let mut first = a.ed.current().unwrap().clone();
    let mut second = first.clone();
    let mut p = first.bitmap();
    let mut q = p.clone();
    p.data[900..].fill(0);
    q.data[..900].fill(0);
    first.pixels = Some(Arc::new(p));
    second.pixels = Some(Arc::new(q));
    first.treatment.as_mut().unwrap().rgb = Some([220, 20, 20]);
    second.treatment.as_mut().unwrap().rgb = Some([50, 220, 80]);
    let (tx, rx) = sync_channel(1);
    a.rx = Some(rx);
    tx.send(Event::Estimated(eco::Estimate {
        region: first,
        second: Some(second),
        confidence: vec![220; 1800],
        samples: 8,
        score: 86,
    }))
    .unwrap();
    a.update(Msg::Tick);
    assert_eq!(a.ed.hist.now.regions.len(), 2);
    assert!(a.confidence.is_some());
    assert_eq!(a.treatment().color(), [220, 20, 20]);
    a.update(Msg::Undo);
    assert_eq!(a.ed.hist.now.regions.len(), 1);
    assert!(a.ed.current().unwrap().pixels.is_none());
    assert!(a.ed.hist.travel(true));
    assert_eq!(
        a.ed.hist.now.regions[1].treatment.unwrap().color(),
        [50, 220, 80]
    );
    a.cancel();
}

#[test]
fn opacity_keys_preserve_position_and_undo() {
    use motion_ui::Action::*;
    let mut app = App::default();
    app.m = Some(Media {
        w: 320,
        h: 180,
        path: "fade.mp4".into(),
        duration: 4.,
        still: false,
    });
    app.edit(Edit::Down([30., 40.], false));
    app.edit(Edit::Drag([70., 85.], [0., 0.]));
    app.edit(Edit::Up);
    app.update(Msg::Mode(false));
    app.motion_action(Add);
    app.at = 2.;
    app.motion_action(Level(100));
    app.at = 1.;
    app.motion_action(Level(0));
    let path = &app.ed.current().unwrap().motion;
    assert_eq!(path.level(500), 0);
    assert_eq!(path.level(1250), 25);
    assert_eq!(path.level(3000), 100);
    app.motion_action(Level(50));
    assert_eq!(app.ed.current().unwrap().motion.level(1500), 75);
    app.motion_action(DeleteLevel);
    assert_eq!(app.ed.current().unwrap().motion.level(1500), 100);
    app.update(Msg::Undo);
    assert_eq!(app.ed.current().unwrap().motion.level(1500), 75);
    app.motion_action(ClearLevels);
    let path = &app.ed.current().unwrap().motion;
    assert!(path.levels.is_empty());
    assert_eq!(path.keys.len(), 1);
}

#[test]
fn opacity_key_limits() {
    let mut path = selection::Motion::default();
    assert!(!path.set_level(0, 101));
    for i in 0..128 {
        assert!(path.set_level(i, 50));
    }
    assert!(path.set_level(50, 0));
    assert!(!path.set_level(129, 100));
}

#[test]
fn detected_fade_is_one_undo_step() {
    use motion_ui::Action::*;
    let mut a = App::default();
    a.m = Some(Media {
        w: 320,
        h: 180,
        path: "example.mp4".into(),
        duration: 3.,
        still: false,
    });
    a.edit(Edit::Down([30., 40.], false));
    a.edit(Edit::Drag([70., 85.], [0., 0.]));
    a.edit(Edit::Up);
    a.update(Msg::Mode(false));
    a.motion_action(Add);
    let (tx, rx) = sync_channel(1);
    a.rx = Some(rx);
    a.learning = true;
    tx.send(Event::Fades(vec![[200, 0, 0], [800, 100, 0]]))
        .unwrap();
    a.update(Msg::Tick);
    assert!(!a.learning);
    assert_eq!(a.ed.current().unwrap().motion.level(500), 50);
    a.motion_action(DetectFades);
    assert!(!a.learning);
    a.update(Msg::Undo);
    let path = &a.ed.current().unwrap().motion;
    assert!(path.levels.is_empty());
    assert_eq!(path.keys.len(), 1);
    assert!(a.ed.hist.travel(true));
    assert_eq!(a.ed.current().unwrap().motion.level(500), 50);
}

#[test]
fn detected_skips_undo_together() {
    let mut a = App::default();
    a.m = Some(Media {
        w: 320,
        h: 180,
        path: "switch.mp4".into(),
        duration: 2.,
        still: false,
    });
    a.edit(Edit::Down([30., 40.], false));
    a.edit(Edit::Drag([70., 85.], [0., 0.]));
    a.edit(Edit::Up);
    a.update(Msg::Mode(false));
    a.motion_action(motion_ui::Action::Add);
    a.at = 0.5;
    a.motion_action(motion_ui::Action::Protect);
    let before = a.ed.current().unwrap().motion.clone();
    let (tx, rx) = sync_channel(1);
    a.rx = Some(rx);
    a.learning = true;
    tx.send(Event::Hidden(Arc::new(vec![
        [0, 200],
        [500, 600],
        [900, 2000],
    ])))
    .unwrap();
    a.update(Msg::Tick);
    assert!(!a.learning);
    assert_eq!(a.ed.current().unwrap().motion.gaps.len(), 3);
    assert_eq!(a.ed.current().unwrap().motion.keys, before.keys);
    a.update(Msg::Undo);
    assert_eq!(a.ed.current().unwrap().motion, before);
    assert!(a.ed.hist.travel(true));
    assert_eq!(a.ed.current().unwrap().motion.gaps.len(), 3);
}

#[test]
fn mixed_visibility_is_atomic() {
    let mut a = App::default();
    a.m = Some(Media {
        w: 320,
        h: 180,
        path: "mixed.mp4".into(),
        duration: 2.,
        still: false,
    });
    a.edit(Edit::Down([30., 40.], false));
    a.edit(Edit::Drag([70., 85.], [0., 0.]));
    a.edit(Edit::Up);
    a.update(Msg::Mode(false));
    a.motion_action(motion_ui::Action::Add);
    let prior = a.ed.current().unwrap().motion.clone();
    let (tx, rx) = sync_channel(1);
    a.rx = Some(rx);
    a.learning = true;
    tx.send(Event::Mixed(
        Arc::new(vec![[0, 200], [900, 2000]]),
        vec![[200, 10, 0], [800, 100, 0]],
    ))
    .unwrap();
    a.update(Msg::Tick);
    assert!(!a.learning);
    let current = a.ed.current().unwrap().motion.clone();
    assert_eq!(current.level(500), 55);
    assert_eq!(current.gaps.len(), 2);
    assert_eq!(current.keys, prior.keys);
    a.motion_action(motion_ui::Action::DetectMixed);
    assert!(!a.learning);
    a.update(Msg::Undo);
    assert_eq!(a.ed.current().unwrap().motion, prior);
    assert!(a.ed.hist.travel(true));
    assert_eq!(a.ed.current().unwrap().motion, current);
}

#[test]
fn graph_edit_is_one_undo() {
    use motion_ui::Action::*;
    let mut app = App::default();
    app.m = Some(Media {
        w: 320,
        h: 180,
        path: "graph.mp4".into(),
        duration: 4.,
        still: false,
    });
    app.edit(Edit::Down([30., 40.], false));
    app.edit(Edit::Drag([70., 85.], [0., 0.]));
    app.edit(Edit::Up);
    app.update(Msg::Mode(false));
    app.motion_action(Add);
    app.motion_action(Level(25));
    app.at = 1.;
    app.motion_action(Protect);
    let original = app.ed.current().unwrap().motion.clone();
    let i = app.ed.hist.now.active;
    app.motion_action(AdjustLevel(i, 0, 25, 82));
    assert_eq!(app.ed.current().unwrap().motion.level(0), 82);
    app.motion_action(AdjustLevel(i, 0, 25, 33));
    assert_eq!(app.ed.current().unwrap().motion.level(0), 82);
    assert_eq!(app.at, 1.);
    app.update(Msg::Undo);
    assert_eq!(app.ed.current().unwrap().motion, original);
}

#[test]
fn graph_pan_preserves_playhead_and_history() {
    use motion_ui::Action::*;
    use opacity_graph::Navigation;
    let mut app = App::default();
    app.m = Some(Media {
        w: 320,
        h: 180,
        path: "graph.mp4".into(),
        duration: 4.,
        still: false,
    });
    app.edit(Edit::Down([30., 40.], false));
    app.edit(Edit::Drag([70., 85.], [0., 0.]));
    app.edit(Edit::Up);
    app.update(Msg::Mode(false));
    app.at = 1.;
    app.motion_action(Protect);
    let original = app.ed.current().unwrap().motion.clone();
    app.motion_action(Navigate(Navigation::In));
    app.motion_action(Navigate(Navigation::Center(3700)));
    assert_eq!(app.graph_view.bounds(), [2000, 4000]);
    assert_eq!(app.at, 1.);
    assert_eq!(app.ed.current().unwrap().motion, original);
    app.update(Msg::Undo);
    assert!(app.ed.current().unwrap().motion.gaps.is_empty());
}

#[test]
fn retime_preserves_skips_position_and_history() {
    use motion_ui::Action::*;
    let mut app = App::default();
    app.m = Some(Media {
        w: 320,
        h: 180,
        path: "timing.mp4".into(),
        duration: 4.,
        still: false,
    });
    app.edit(Edit::Down([30., 40.], false));
    app.edit(Edit::Drag([70., 85.], [0., 0.]));
    app.edit(Edit::Up);
    app.update(Msg::Mode(false));
    app.motion_action(Add);
    app.motion_action(Level(0));
    app.at = 2.;
    app.motion_action(Level(100));
    app.at = 1.;
    app.motion_action(Protect);
    let before = app.ed.current().unwrap().motion.clone();
    let i = app.ed.hist.now.active;
    app.motion_action(Retime(i + 1, [2000, 100, 0], 1500));
    app.motion_action(Retime(i, [2000, 90, 0], 1500));
    assert_eq!(app.ed.current().unwrap().motion, before);
    app.motion_action(Retime(i, [2000, 100, 0], 1500));
    let after = app.ed.current().unwrap().motion.clone();
    assert_eq!(after.level(750), 50);
    assert_eq!(after.keys, before.keys);
    assert_eq!(after.gaps, before.gaps);
    assert_eq!(app.at, 1.);
    app.update(Msg::Undo);
    assert_eq!(app.ed.current().unwrap().motion, before);
    app.update(Msg::Edit(Edit::Redo));
    assert_eq!(app.ed.current().unwrap().motion, after);
}

#[test]
fn skip_span_both_modes_and_history() {
    use motion_ui::Action::*;
    for fill in [true, false] {
        let mut app = App::default();
        app.m = Some(Media {
            w: 320,
            h: 180,
            path: "skips.mp4".into(),
            duration: 4.,
            still: false,
        });
        app.edit(Edit::Down([30., 40.], false));
        app.edit(Edit::Drag([70., 85.], [0., 0.]));
        app.edit(Edit::Up);
        app.update(Msg::Mode(fill));
        app.motion_action(Add);
        if !fill {
            app.motion_action(Level(70));
        }
        let i = app.ed.hist.now.active;
        app.motion_action(SkipSpan(i, [500, 2000], false));
        let original = app.ed.current().unwrap().motion.clone();
        assert_eq!(&*original.gaps, &[[500, 2000]]);
        app.motion_action(SkipSpan(i, [900, 1100], true));
        let changed = app.ed.current().unwrap().motion.clone();
        assert_eq!(&*changed.gaps, &[[500, 900], [1100, 2000]]);
        assert_eq!(changed.keys, original.keys);
        assert_eq!(changed.levels, original.levels);
        app.motion_action(SkipSpan(i, [900, 1100], true));
        app.motion_action(SkipSpan(i + 1, [0, 300], false));
        app.motion_action(SkipSpan(i, [3000, 5000], false));
        app.update(Msg::Undo);
        assert_eq!(app.ed.current().unwrap().motion, original);
        app.update(Msg::Edit(Edit::Redo));
        assert_eq!(app.ed.current().unwrap().motion, changed);
    }
}

#[test]
fn keyboard_opacity_is_scoped_and_undoable() {
    use motion_ui::Action::*;
    let mut app = App::default();
    app.m = Some(Media {
        w: 320,
        h: 180,
        path: "keyboard.mp4".into(),
        duration: 4.,
        still: false,
    });
    app.edit(Edit::Down([30., 40.], false));
    app.edit(Edit::Drag([70., 85.], [0., 0.]));
    app.edit(Edit::Up);
    app.update(Msg::Mode(false));
    app.motion_panel = false;
    app.motion_action(NudgeLevel(false));
    assert!(app.ed.current().unwrap().motion.levels.is_empty());
    app.motion_action(Toggle);
    app.motion_action(NudgeLevel(false));
    assert_eq!(app.ed.current().unwrap().motion.level(0), 99);
    app.update(Msg::Undo);
    assert!(app.ed.current().unwrap().motion.levels.is_empty());
}
#[test]
fn blur_preserves_polygon_and_stops_playback() {
    let mut a = App::default();
    a.m = Some(Media {
        w: 320,
        h: 180,
        duration: 12.,
        path: "x.mp4".into(),
        still: false,
    });
    a.edit(Edit::Tool(Tool::Polygon));
    a.edit(Edit::Down([25., 25.], false));
    a.edit(Edit::Down([100., 25.], false));
    a.ed.peek = true;
    a.play = true;
    a.fullscreen = true;
    let _ = a.dispatch(Msg::Blur);
    assert!(!a.ed.peek && !a.play && a.fullscreen);
    a.edit(Edit::Down([100., 80.], false));
    a.edit(Edit::Finish);
    assert_eq!(a.ed.hist.now.regions.len(), 1);
}
#[test]
fn exact_long_trim() {
    let mut a = App::default();
    a.m = Some(Media {
        w: 64,
        h: 48,
        duration: 90001.,
        path: "x.mkv".into(),
        still: false,
    });
    for (t, op) in [(90000.011, Msg::SetIn), (90000.111, Msg::SetOut)] {
        a.at = t as f32;
        a.precise = Some(t);
        a.update(op);
    }
    assert_eq!(a.range, Some((90000.011, 90000.111)));
    a.update(Msg::Seek(50.));
    assert_eq!(a.cursor(a.at), 50.);
}

#[test]
fn tools_sections_toggle_independently() {
    let mut app = App::default();
    let initial = app.sections;
    for section in [
        Section::Mask,
        Section::Files,
        Section::Repair,
        Section::Detection,
        Section::Trim,
        Section::Timing,
    ] {
        app.update(Msg::Fold(section));
        for (i, &was_open) in initial.iter().enumerate() {
            assert_eq!(app.sections[i], was_open ^ (i == section as usize));
        }
        app.update(Msg::Fold(section));
        assert_eq!(app.sections, initial);
    }
}

#[test]
fn drag_to_bottom_at_scaled_dpi() {
    use mouse::Button::Left;
    use mouse::Event::*;
    for scale in [1., 1.25, 1.5, 2.] {
        let mut app = App::default();
        app.m = Some(Media {
            path: "Selection.png".into(),
            w: 2048,
            h: 2048,
            duration: 0.,
            still: true,
        });
        app.img = Some(w::image::Handle::from_rgba(
            2048,
            2048,
            [90, 90, 90, 255].repeat(2048 * 2048),
        ));
        let (w, h) = ((1160. * scale) as u32, (730. * scale) as u32);
        let vp = iced::advanced::graphics::Viewport::with_physical_size(Size::new(w, h), scale);
        app.update(Msg::Resize(
            vp.logical_size().width,
            vp.logical_size().height,
        ));
        let mut cache = Default::default();
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let mut pix = tiny_skia::Pixmap::new(w, h).unwrap();
        let mut mask = tiny_skia::Mask::new(w, h).unwrap();
        let mut draw = |app: &App| {
            let mut ui = iced_runtime::UserInterface::build(
                app.framed(),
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
            renderer.draw::<&str>(
                &mut pix.as_mut(),
                &mut mask,
                &vp,
                &[Rectangle::with_size(vp.logical_size())],
                BG,
                &[],
            );
        };
        draw(&app);
        let grey =
            |x, y| pix.pixel(x, y).unwrap().red() == 90 && pix.pixel(x, y).unwrap().green() == 90;
        let bottom = (0..h).rev().find(|&y| grey(w / 3, y)).unwrap();
        let right = (0..w * 2 / 3).rev().find(|&x| grey(x, h / 2)).unwrap();
        let q = |dx: f32, dy: f32| {
            Point::new(
                right as f32 / scale as f32 - dx,
                bottom as f32 / scale as f32 - dy,
            )
        };
        let a = q(100., 90.);
        let dirty = Rectangle {
            x: a.x - 6.,
            y: a.y - 6.,
            width: 115.,
            height: 105.,
        };
        let mut send = |app: &mut App, event, pos| {
            let mut ui = iced_runtime::UserInterface::build(
                app.framed(),
                vp.logical_size(),
                std::mem::take(&mut cache),
                &mut renderer,
            );
            let mut messages = vec![];
            let _ = ui.update(
                &[iced::Event::Mouse(event)],
                mouse::Cursor::Available(pos),
                &mut renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            cache = ui.into_cache();
            for msg in messages {
                app.update(msg);
            }
            if scale == 1.25 && matches!(event, CursorMoved { .. }) {
                let mut ui = iced_runtime::UserInterface::build(
                    app.framed(),
                    vp.logical_size(),
                    std::mem::take(&mut cache),
                    &mut renderer,
                );
                ui.draw(
                    &mut renderer,
                    &workspace_theme(),
                    &iced::advanced::renderer::Style { text_color: TEXT },
                    mouse::Cursor::Available(pos),
                );
                renderer.draw::<&str>(&mut pix.as_mut(), &mut mask, &vp, &[dirty], BG, &[]);
                cache = ui.into_cache();
                let x = (pos.x * scale as f32).round() as u32;
                let y = (pos.y * scale as f32).round() as u32;
                assert!(
                    (x - 3..=x + 2).any(|px| pix.pixel(px, y - 4).unwrap().green() > 150),
                    "drag edge at {x},{y}"
                );
                assert_eq!(pix.pixel(x + 5, y - 4).unwrap().green(), 90);
            }
        };
        send(&mut app, ButtonPressed(Left), a);
        for i in 0..20 {
            let position = q(90. - i as f32 * 4., 85. - i as f32 * 3.);
            send(&mut app, CursorMoved { position }, position);
        }
        send(&mut app, ButtonReleased(Left), q(-3., -3.));
        let [x, y, r, b] = app.ed.current().unwrap().bounds;
        assert_eq!((x + r, y + b), (2048, 2048));
        assert!(b > 290 && r > 320);
        let mut ui = iced_runtime::UserInterface::build(
            app.framed(),
            vp.logical_size(),
            cache,
            &mut renderer,
        );
        ui.draw(
            &mut renderer,
            &workspace_theme(),
            &iced::advanced::renderer::Style { text_color: TEXT },
            mouse::Cursor::Unavailable,
        );
        renderer.draw::<&str>(
            &mut pix.as_mut(),
            &mut mask,
            &vp,
            &[Rectangle::with_size(vp.logical_size())],
            BG,
            &[],
        );
        let sx = (a.x * scale as f32).round() as u32;
        let sy = (a.y * scale as f32).round() as u32;
        for py in sy + 4..bottom - 4 {
            assert!(
                (sx - 3..=sx + 3).any(|px| pix.pixel(px, py).unwrap().green() > 155),
                "missing left edge at {py}, {scale}"
            );
            assert_eq!(pix.pixel(sx - 9, py).unwrap().green(), 90);
            assert!(pix.pixel(right - 8, py).unwrap().green() > 100);
        }
        for px in sx + 4..right - 4 {
            assert!(
                (bottom - 3..=bottom + 2).any(|py| pix.pixel(px, py).unwrap().green() > 155),
                "missing bottom at {px}, {scale}"
            );
        }
        if scale == 1.25 && std::env::var_os("PIXELVOID_CAPTURE").is_some() {
            std::fs::write("target/selection41.rgba", pix.data()).unwrap();
        }
        // Find the first filled accent action in the editor toolbar and click it.
        let row = (24. * scale) as u32;
        let x = (0..w / 2)
            .find(|&x| {
                pix.pixel(x, row).unwrap().green() > 225
                    && (0..8).all(|dx| pix.pixel(x + dx, row).unwrap().green() > 225)
            })
            .unwrap();
        let mut messages = vec![];
        let _ = ui.update(
            &[
                iced::Event::Mouse(ButtonPressed(Left)),
                iced::Event::Mouse(ButtonReleased(Left)),
            ],
            mouse::Cursor::Available(Point::new(x as f32 / scale as f32 + 8., 24.)),
            &mut renderer,
            &mut iced::advanced::clipboard::Null,
            &mut messages,
        );
        assert!(
            matches!(messages.as_slice(), [Msg::Show(true)]),
            "remove action must request a repaired preview"
        );
    }
}

#[test]
fn dark_background_star_preview_and_export() {
    let path = std::env::temp_dir().join(format!("pv-star-{}.png", std::process::id()));
    let mut input = tiny_skia::Pixmap::new(128, 128).unwrap();
    let mut clean = Vec::new();
    for (i, p) in input.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % 128) as i32, (i / 128) as i32);
        let wood = (y / 5 % 2 * 6 + x / 12) as u8;
        let rgb = [52 + wood, 37 + wood, 23 + wood];
        clean.extend(rgb);
        let (dx, dy) = ((x - 90).abs(), (y - 90).abs());
        let star = dx + dy + dx.min(dy) <= 18;
        p[..3].copy_from_slice(&if star {
            rgb.map(|c| ((c as u32 * 55 + 255 * 45) / 100) as u8)
        } else {
            rgb
        });
        p[3] = 255;
    }
    input.save_png(&path).unwrap();
    let mut app = App::default();
    let (tx, rx) = sync_channel(1);
    tx.send(media::load(path.clone()).unwrap()).unwrap();
    app.rx = Some(rx);
    app.update(Msg::Tick);
    app.edit(Edit::Down([60., 60.], false));
    // Exactly touch the bottom and right edges, including the last pixel.
    app.edit(Edit::Release([128., 128.]));
    assert!(!app.treatment().fill);
    assert!(app.treatment().opacity.abs_diff(45) <= 2);
    assert!(app.ed.current().unwrap().pixels.is_some());
    let m = app.m.clone().unwrap();
    let plan = app.plan().unwrap();
    let (tx, rx) = sync_channel(16);
    media::review(
        m.clone(),
        Some(plan.clone()),
        0.,
        false,
        1.,
        15,
        1280,
        tx,
        Default::default(),
    )
    .unwrap();
    let Event::Frame(preview, _) = rx.recv().unwrap() else {
        panic!()
    };
    // Verify actual decoding of the original and repaired pair.
    app.ed.split = true;
    app.update(Msg::Edit(Edit::Compare));
    wait_for_render(&mut app);
    assert!(
        app.after && app.ed.compare && !app.ed.split && app.ed.original.is_some(),
        "{}",
        app.status
    );
    let vp = iced::advanced::graphics::Viewport::with_physical_size(Size::new(1450, 912), 1.25);
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut cache = Default::default();
    for (step, x) in [450., 450., 640., 640.].into_iter().enumerate() {
        let pos = Point::new(x, 380.);
        let mut ui = iced_runtime::UserInterface::build(
            app.framed(),
            vp.logical_size(),
            cache,
            &mut renderer,
        );
        if step == 0 || step == 3 {
            ui.draw(
                &mut renderer,
                &workspace_theme(),
                &iced::advanced::renderer::Style { text_color: TEXT },
                mouse::Cursor::Available(pos),
            );
            let mut pix = tiny_skia::Pixmap::new(1450, 912).unwrap();
            let mut mask = tiny_skia::Mask::new(1450, 912).unwrap();
            renderer.draw::<&str>(
                &mut pix.as_mut(),
                &mut mask,
                &vp,
                &[Rectangle::with_size(vp.logical_size())],
                BG,
                &[],
            );
            let expected = (x * 1.25) as u32;
            assert!(
                (expected - 12..expected + 12).any(|px| (240..700).all(|py| pix
                    .pixel(px, py)
                    .unwrap()
                    .green()
                    > 180)),
                "divider missing at step {step}"
            );
            if step == 3 && std::env::var_os("PIXELVOID_CAPTURE").is_some() {
                std::fs::write("target/compare43.rgba", pix.data()).unwrap();
            }
        }
        let event = match step {
            0 => mouse::Event::ButtonPressed(mouse::Button::Left),
            1 | 2 => mouse::Event::CursorMoved { position: pos },
            _ => mouse::Event::ButtonReleased(mouse::Button::Left),
        };
        let mut messages = vec![];
        let _ = ui.update(
            &[iced::Event::Mouse(event)],
            mouse::Cursor::Available(pos),
            &mut renderer,
            &mut iced::advanced::clipboard::Null,
            &mut messages,
        );
        cache = ui.into_cache();
        for msg in messages {
            app.update(msg);
        }
    }
    assert!(app.ed.divider > 0.68);
    let (tx, _rx) = sync_channel(64);
    let Event::Saved(saved) = media::export(None, m, plan, tx, Default::default()).unwrap() else {
        panic!()
    };
    let Event::Loaded(_, result) = media::load(saved.clone()).unwrap() else {
        panic!()
    };
    std::fs::remove_file(saved).unwrap();
    std::fs::remove_file(path).unwrap();
    for frame in [preview, result] {
        for (i, p) in frame.2.chunks_exact(3).enumerate() {
            let (x, y) = ((i % 128) as i32, (i / 128) as i32);
            let d = (x - 90).abs() + (y - 90).abs();
            let expected = &clean[3 * i..3 * i + 3];
            if d > 21 {
                assert_eq!(p, expected, "background at {x},{y}");
            } else {
                assert!(
                    p.iter().zip(expected).all(|(a, b)| a.abs_diff(*b) < 18),
                    "star at {x},{y}: {p:?}"
                );
            }
        }
    }
}

fn wait_for_render(app: &mut App) {
    let start = std::time::Instant::now();
    while app.rx.is_some() {
        assert!(start.elapsed() < Duration::from_secs(30), "{}", app.status);
        app.update(Msg::Tick);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn fill_every_corner_and_moving_edge() {
    let path = std::env::temp_dir().join(format!("pv-corners-{}.png", std::process::id()));
    let mut src = tiny_skia::Pixmap::new(128, 128).unwrap();
    for (i, p) in src.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = (i % 128, i / 128);
        let mark = (x % 96 >= 12 && x % 96 <= 19) && (y % 96 >= 12 && y % 96 <= 19);
        p.copy_from_slice(if mark {
            &[215, 215, 215, 255]
        } else {
            &[55, 55, 55, 255]
        });
    }
    src.save_png(&path).unwrap();
    let Event::Loaded(m, _) = media::load(path.clone()).unwrap() else {
        panic!()
    };
    for (x, y, moving) in [
        (0, 0, false),
        (96, 0, false),
        (0, 96, false),
        (96, 96, false),
        (96, 96, true),
    ] {
        let mut app = App::default();
        app.m = Some(m.clone());
        app.fill = true;
        app.edit(Edit::Down([x as f32, y as f32], false));
        app.edit(Edit::Release([(x + 32) as f32, (y + 32) as f32]));
        let mut plan = app.plan().unwrap();
        if moving {
            let motion = &mut plan.regions[0].motion;
            assert!(motion.put([0, x, y]));
            assert!(motion.put([1000, 12, 16]));
        }
        let (tx, rx) = sync_channel(16);
        media::preview_at(m.clone(), Some(plan), 0., false, 1., tx, Default::default()).unwrap();
        let Event::Frame(f, _) = rx.recv().unwrap() else {
            panic!()
        };
        assert_eq!((f.0, f.1), (128, 128));
        let sample = |a: u32, b: u32| f.2[((b * 128 + a) * 3) as usize];
        assert!(sample(x + 16, y + 16).abs_diff(55) < 5);
        assert_eq!(sample(64, 64), 55);
        assert_eq!(sample(112 - x, 112 - y), 215);
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn failed_render_restores_original() {
    let mut app = App::default();
    app.m = Some(Media {
        path: std::env::temp_dir().join(format!("missing-pv-{}.png", std::process::id())),
        w: 128,
        h: 128,
        duration: 0.,
        still: true,
    });
    app.fill = true;
    app.edit(Edit::Down([64., 64.], false));
    app.edit(Edit::Release([128., 128.]));
    for msg in [Msg::Show(true), Msg::Edit(Edit::Compare)] {
        app.update(msg);
        wait_for_render(&mut app);
        assert!(!app.after && !app.ed.compare && app.ed.original.is_none());
        assert!(app.ed.current().is_some());
    }
}

#[test]
fn compact_toolbar_and_export_name_at_125_percent() {
    use iced::keyboard::{
        key::{Code, Physical},
        Event, Key, Location, Modifiers,
    };
    assert_eq!(short_filename("clip.mp4", 22), "clip.mp4");
    let short = short_filename("Summer — 2026 — an unusually long filename.png", 22);
    assert!(short.ends_with(".png") && short.chars().count() == 22);
    let mut app = App::default();
    app.update(Msg::Resize(1160., 730.));
    app.m = Some(Media {
        path: "Gemini_Generated_Image.png".into(),
        w: 2048,
        h: 2048,
        duration: 0.,
        still: true,
    });
    app.img = Some(w::image::Handle::from_rgba(
        128,
        128,
        [77, 77, 77, 255].repeat(128 * 128),
    ));
    if let Some(file) = std::env::var_os("PIXELVOID_CAPTURE_FIXTURE") {
        if let media::Event::Loaded(_, f) = media::load(file.into()).unwrap() {
            app.img = Some(App::handle(f));
        }
    }
    app.status = "Drag over the watermark to select it.".into();
    let vp = iced::advanced::graphics::Viewport::with_physical_size(Size::new(1450, 912), 1.25);
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut cache = Default::default();
    let mut pix = tiny_skia::Pixmap::new(1450, 912).unwrap();
    let mut mask = tiny_skia::Mask::new(1450, 912).unwrap();
    for step in 0..10 {
        if step == 1 {
            app.out.open = true;
            app.status = "Existing files are never replaced.".into();
        }
        if step == 8 {
            app.out.open = false;
            app.browse = true;
            app.path = r"C:\Users\Example".into();
            app.current = PathBuf::from(&app.path);
            app.files = [
                "Archives",
                "Desktop",
                "Documents",
                "Downloads",
                "OneDrive",
                "Pictures",
                "Projects",
                "Videos",
            ]
            .map(PathBuf::from)
            .to_vec();
            app.dirs = app.files.iter().cloned().collect();
            app.drives = vec![PathBuf::from("C:\\"), PathBuf::from("D:\\")];
            app.refresh_items();
            app.status = "Choose a file".into();
        }
        if step == 9 {
            app.update(Msg::Layout(true));
        }
        let mut ui = iced_runtime::UserInterface::build(
            app.framed(),
            vp.logical_size(),
            cache,
            &mut renderer,
        );
        let cursor = if (1..8).contains(&step) {
            mouse::Cursor::Available(Point::new(290., 195.))
        } else {
            mouse::Cursor::Unavailable
        };
        let mut messages = vec![];
        let events = match step {
            1 => vec![
                iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ],
            2..=5 => {
                let k = ["r", "e", "m", "o"][step - 2];
                vec![iced::Event::Keyboard(Event::KeyPressed {
                    key: Key::Character(k.into()),
                    modified_key: Key::Character(k.into()),
                    physical_key: Physical::Code(Code::KeyR),
                    location: Location::Standard,
                    modifiers: Modifiers::default(),
                    text: Some(k.into()),
                })]
            }
            _ => vec![],
        };
        let _ = ui.update(
            &events,
            cursor,
            &mut renderer,
            &mut iced::advanced::clipboard::Null,
            &mut messages,
        );
        ui.draw(
            &mut renderer,
            &workspace_theme(),
            &iced::advanced::renderer::Style { text_color: TEXT },
            cursor,
        );
        renderer.draw::<&str>(
            &mut pix.as_mut(),
            &mut mask,
            &vp,
            &[Rectangle::with_size(vp.logical_size())],
            BG,
            &[],
        );
        cache = ui.into_cache();
        for msg in messages {
            app.update(msg);
        }
        if step == 0 {
            assert_eq!(pix.pixel(8, 85).unwrap().green(), 10);
        }
        if step == 6 {
            assert_eq!(app.out.options.name, "remo");
            for y in 228..259 {
                for x in 409..1050 {
                    assert_eq!(
                        pix.pixel(x, y).unwrap().green(),
                        10,
                        "unexpected text at {x},{y}"
                    );
                }
            }
        }
        if step >= 8 {
            assert!(app.gallery.rx.is_none());
        }
        if std::env::var_os("PIXELVOID_CAPTURE").is_some() && matches!(step, 0 | 6 | 8 | 9) {
            std::fs::write(format!("target/shot45-{step}.rgba"), pix.data()).unwrap();
        }
    }
}
