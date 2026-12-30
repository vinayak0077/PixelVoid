use super::*;
use crate::selection::ms;
use iced::widget::column;
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Toggle,
    Navigate(opacity_graph::Navigation),
    DetectFades,
    DetectSwitches,
    DetectMixed,
    Level(u32),
    NudgeLevel(bool),
    AdjustLevel(usize, u32, u32, u32),
    Retime(usize, selection::Key, u32),
    DeleteLevel,
    ClearLevels,
    JumpLevel(bool),
    Add,
    Remove,
    Prev,
    Next,
    Clear,
    Track,
    TrackPose,
    Start,
    End,
    Full,
    Protect,
    SkipSpan(usize, [u32; 2], bool),
    Restore(usize),
    SetEdge(usize, bool),
    SeekGap(u32),
    Temporal,
    Fusion,
    Reference,
    Align,
    Warp,
    Perspective,
    ResetAlignment,
}
impl App {
    pub fn motion_action(&mut self, a: Action) {
        use Action::*;
        let Some(m) = self.m.clone().filter(|m| !m.still) else {
            return;
        };
        let mut next = self.ed.hist.now.clone();
        let i = next.active;
        let Some(r) = next.regions.get_mut(i) else {
            return;
        };
        let t = (self.cursor(self.at) * 1000.).round() as u32;
        let [x, y, _, _] = r.at(self.at);
        if matches!(a, Toggle) {
            self.motion_panel = !self.motion_panel;
            return;
        }
        if self.mask.is_some() {
            self.status =
                "Save and reload a profile to convert the learned shape to an editable mask first."
                    .into();
            return;
        }
        let motion = &mut r.motion;
        if matches!(
            a,
            Remove | Clear | Start | End | Full | Reference | ResetAlignment
        ) {
            motion.clear_alignment();
        }
        match a {
            Navigate(nav) => {
                self.graph_view = self
                    .graph_view
                    .current(i, motion, motion.end.unwrap_or(ms(m.duration)))
                    .navigate(nav, t);
                return;
            }
            DetectFades | DetectSwitches | DetectMixed => {
                if self.learning || self.treatment().fill || !motion.levels.is_empty() {
                    return;
                }
                let region = r.clone();
                self.estimate_index = i;
                self.status = "Checking visibility over the active range…".into();
                self.job(move |tx, stop| {
                    if matches!(a, DetectMixed) {
                        fade::mixed(&m, &region, &stop, Some(&tx))
                    } else if matches!(a, DetectSwitches) {
                        fade::switches(&m, &region, &stop, Some(&tx))
                    } else {
                        fade::scan(&m, &region, &stop, Some(&tx))
                    }
                });
                self.learning = true;
                return;
            }
            Retime(region, key, at) => {
                let end = motion.end.unwrap_or(ms(m.duration)).min(ms(m.duration));
                let window = self.graph_view.current(i, motion, end).bounds();
                if i != region
                    || self.treatment().fill
                    || !opacity_graph::retime(motion, key, at, window)
                {
                    return;
                }
                motion.temporal = false;
            }
            AdjustLevel(region, at, old, value) => {
                if i != region
                    || self.treatment().fill
                    || old == value
                    || at > ms(m.duration)
                    || !motion.levels.iter().any(|k| k[0] == at && k[1] == old)
                    || !motion.set_level(at, value)
                {
                    return;
                }
                motion.temporal = false;
            }
            NudgeLevel(up) => {
                if self.treatment().ai {
                    return;
                }
                if self.treatment().fill
                    || self.learning
                    || self.tracking
                    || self.play
                    || !self.motion_panel
                    || t > ms(m.duration)
                {
                    return;
                }
                let old = motion.level(t);
                let value = if up {
                    (old + 1).min(100)
                } else {
                    old.saturating_sub(1)
                };
                if old != value {
                    self.motion_action(Level(value));
                }
                return;
            }
            Level(value) => {
                if self.treatment().fill || t > ms(m.duration) {
                    return;
                }
                if !motion.set_level(t, value) {
                    self.status = "128 opacity keys maximum per region".into();
                    return;
                }
                motion.temporal = false;
            }
            ClearLevels => motion.levels = Default::default(),
            DeleteLevel => {
                let Ok(j) = motion.levels.binary_search_by_key(&t, |k| k[0]) else {
                    self.status = "Seek to an opacity key first".into();
                    return;
                };
                Arc::make_mut(&mut motion.levels).remove(j);
            }
            JumpLevel(forward) => {
                if self.treatment().ai {
                    return;
                }
                if !self.motion_panel || self.treatment().fill || self.learning || self.tracking {
                    return;
                }
                let key = if forward {
                    motion.levels.iter().find(|k| k[0] > t)
                } else {
                    motion.levels.iter().rev().find(|k| k[0] < t)
                };
                if let Some(k) = key {
                    self.graph_view = self
                        .graph_view
                        .current(i, motion, motion.end.unwrap_or(ms(m.duration)))
                        .navigate(opacity_graph::Navigation::Reveal(k[0]), t);
                    self.update(Msg::GoTime(k[0] as f32 / 1000.))
                } else {
                    self.status = "No further opacity key in that direction".into()
                }
                return;
            }
            ResetAlignment => {}
            Align | Warp | Perspective => {
                if motion.reference.is_none() || self.tracking {
                    return;
                }
                let region = r.clone();
                self.estimate_index = i;
                self.status = "Matching the background around the mark…".into();
                self.job(move |tx, stop| {
                    tracking::align(
                        m,
                        region,
                        tx,
                        stop,
                        match a {
                            Perspective => tracking::Alignment::Perspective,
                            Warp => tracking::Alignment::Similarity,
                            _ => tracking::Alignment::Translation,
                        },
                    )
                });
                self.tracking = true;
                self.learning = true;
                return;
            }
            Toggle => return,
            Add => {
                if !motion.put([t, x, y]) {
                    self.status = "512 keys maximum per region".into();
                    return;
                }
                self.ed.tool = Tool::Move;
                self.motion_panel = true;
            }
            Remove => {
                let Some(index) = motion.keys.iter().position(|k| k[0] == t) else {
                    self.status = "Seek to a key first".into();
                    return;
                };
                Arc::make_mut(&mut motion.keys).remove(index);
                if motion.keys.is_empty() {
                    motion.poses = Default::default();
                    r.bounds[0] = x;
                    r.bounds[1] = y
                }
            }
            Prev | Next => {
                let target = if matches!(a, Prev) {
                    motion.keys.iter().rev().find(|k| k[0] < t)
                } else {
                    motion.keys.iter().find(|k| k[0] > t)
                };
                if let Some(k) = target {
                    self.update(Msg::GoTime(k[0] as f32 / 1000.))
                } else {
                    self.status = "No further key in that direction".into()
                }
                return;
            }
            Clear => {
                motion.poses = Default::default();
                motion.keys = Default::default();
                r.bounds[0] = x;
                r.bounds[1] = y
            }
            Start => motion.start = t,
            End => motion.end = Some(t),
            Full => {
                motion.start = 0;
                motion.end = None
            }
            Reference => {
                if motion.reference.is_some() {
                    motion.reference = None
                } else {
                    if t >= ms(m.duration) {
                        self.status = "Seek to a clean frame before the end".into();
                        return;
                    }
                    motion.reference = Some(t);
                    motion.temporal = false;
                    r.treatment = Some(selection::Treatment {
                        fill: true,
                        ai: false,
                        ..self.treatment()
                    });
                }
            }
            SeekGap(at) => {
                self.graph_view = self
                    .graph_view
                    .current(i, motion, motion.end.unwrap_or(ms(m.duration)))
                    .navigate(opacity_graph::Navigation::Reveal(at), t);
                self.update(Msg::GoTime(at as f32 / 1000.));
                return;
            }
            SetEdge(j, left) => {
                let Some(&[a, b]) = motion.gaps.get(j) else {
                    return;
                };
                let (a, b) = if left { (t, b) } else { (a, t) };
                if a >= b || b > ms(m.duration) {
                    self.status = "Skip end must follow its start within this video.".into();
                    return;
                }
                Arc::make_mut(&mut motion.gaps).remove(j);
                motion.protect(a, b);
            }
            Restore(j) => {
                if j >= motion.gaps.len() {
                    return;
                }
                Arc::make_mut(&mut motion.gaps).remove(j);
            }
            SkipSpan(region, [a, b], restore) => {
                let end = motion.end.unwrap_or(ms(m.duration)).min(ms(m.duration));
                let [lo, hi] = self.graph_view.current(i, motion, end).bounds();
                if region != i || a >= b || a < lo || b > hi {
                    return;
                }
                let previous = motion.gaps.clone();
                let ok = if restore {
                    motion.unprotect(a, b)
                } else {
                    motion.protect(a, b)
                };
                if !ok {
                    self.status =
                        "This edit would exceed 32 skipped ranges. No changes made.".into();
                    return;
                }
                if previous == motion.gaps {
                    return;
                }
            }
            Protect => {
                if !motion.protect(t, t.saturating_add(100).min(ms(m.duration))) {
                    self.status =
                        "Choose a frame before the end. Maximum 32 skipped ranges.".into();
                    return;
                }
            }
            Fusion => {
                if !self.treatment().ai || motion.reference.is_some() {
                    return;
                }
                motion.fusion = !(motion.temporal && motion.fusion);
                motion.temporal = true;
            }
            Temporal => {
                if motion.reference.is_some() {
                    return;
                }
                if !self.treatment().ai
                    && !self.treatment().fill
                    && (r.pixels.is_some() || self.treatment().feather > 0)
                {
                    self.status = "Flicker reduction requires an unfeathered box".into();
                    return;
                }
                motion.fusion = false;
                motion.temporal = !motion.temporal
            }
            Track | TrackPose => {
                let adaptive = matches!(a, TrackPose);
                let region = r.clone();
                let at = self.at;
                self.estimate_index = i;
                self.status = "Tracking forward from the current frame…".into();
                self.job(move |tx, stop| {
                    if adaptive {
                        tracking::track_mode(m, region, at, tx, stop, true)
                    } else {
                        tracking::track(m, region, at, tx, stop)
                    }
                });
                self.tracking = true;
                self.learning = true;
                return;
            }
        }
        if motion.start >= motion.end.unwrap_or(ms(m.duration)) {
            self.status = "Region end must follow its start".into();
            return;
        }
        self.ed.hist.commit(next);
        self.edited();
    }
    pub fn motion_view(&self) -> Element<'static, Msg> {
        use Action::*;
        let r = self.ed.current().unwrap();
        let path = &r.motion;
        let time = (self.cursor(self.at) * 1000.).round() as u32;
        let btn = |label: &str, a| action(label, Msg::Motion(a), false);
        use controls::note as hint;
        let title = if path.keys.is_empty() {
            "Motion".to_string()
        } else {
            format!(
                "Motion  ·  {} keyframe{}",
                path.keys.len(),
                if path.keys.len() == 1 { "" } else { "s" }
            )
        };
        let mut menu = column![controls::section(
            &title,
            self.motion_panel,
            Msg::Motion(Toggle)
        )]
        .spacing(5);
        if self.motion_panel {
            let end = path.end.unwrap_or(ms(self.m.as_ref().unwrap().duration));
            let on = path.active(time);
            menu = menu
                .push(hint(&format!(
                    "{:.2} – {:.2} s   /   {}",
                    path.start as f32 / 1000.,
                    end as f32 / 1000.,
                    if on {
                        "Active"
                    } else if path.gaps.iter().any(|&[a, b]| a <= time && time < b) {
                        "Skipped"
                    } else {
                        "Outside"
                    }
                )))
                .push(row![
                    btn("Set start", Start),
                    btn("Set end", End),
                    btn("Full video", Full)
                ])
                .push(rule())
                .push(heading("Position", 13))
                .push(hint("Add a keyframe, then move the box on another frame."))
                .push(
                    row![
                        btn("Add keyframe", Add),
                        horizontal_space(),
                        btn("Prev", Prev),
                        btn("Next", Next),
                        btn("Remove", Remove)
                    ]
                    .align_y(iced::Center),
                );
            if !path.keys.is_empty() {
                menu = menu.push(btn("Clear keyframes", Clear));
            }
            let show_timing = self.sections[Section::Timing as usize];
            let timing = if self.treatment().fill || self.treatment().ai {
                "Skipped frames"
            } else {
                "Fades & skipped frames"
            };
            menu = menu.push(rule()).push(controls::section(
                timing,
                show_timing,
                Msg::Fold(Section::Timing),
            ));
            if show_timing {
                if !self.treatment().fill && !self.treatment().ai {
                    let level = path.level(time);
                    let key = path.levels.iter().any(|k| k[0] == time);
                    menu = menu
                        .push(rule())
                        .push(hint(&format!(
                            "Opacity   ·   {level}% of peak{}",
                            if key { "  ·  Key" } else { "" }
                        )))
                        .push(row![
                            btn("0%", Level(0)),
                            btn("50%", Level(50)),
                            btn("100%", Level(100))
                        ])
                        .push(row![
                            btn("-5%", Level(level.saturating_sub(5))),
                            btn("+5%", Level((level + 5).min(100)))
                        ]);
                    if !path.levels.is_empty() {
                        menu = menu
                            .push(row![
                                btn("Previous", JumpLevel(false)),
                                btn("Next", JumpLevel(true))
                            ])
                            .push(row![
                                btn("Remove key", DeleteLevel),
                                btn("Clear fades", ClearLevels)
                            ]);
                    } else {
                        if !self.learning {
                            menu=menu.push(action("Detect fades",Msg::Motion(DetectFades),true))
                            .push(action("Find hidden frames",Msg::Motion(DetectSwitches),false))
                            .push(action("Find fades and gaps",Msg::Motion(DetectMixed),false))
                            .push(hint("Choose “Find fades and gaps” if the mark fades and disappears."))
                            .push(hint("Set peak opacity first. Leave a clean border and select up to 48 seconds."));
                        }
                        menu = menu.push(hint("0% hides the mark. 100% uses peak opacity."));
                    }
                    menu = menu.push(rule());
                } else if !path.levels.is_empty() {
                    menu = menu.push(hint("Opacity keys apply only in Unblend."));
                }
                use opacity_graph::Navigation as Nav;
                let region = self.ed.hist.now.active;
                let view = self.graph_view.current(region, path, end);
                let [lo, hi] = view.bounds();
                menu = menu.push(hint(&format!(
                    "{:.3} – {:.3} s  ·  {} skips",
                    lo as f64 / 1000.,
                    hi as f64 / 1000.,
                    path.gaps.len()
                )));
                if !self.treatment().fill
                    && !self.treatment().ai
                    && (!path.levels.is_empty() || !path.gaps.is_empty())
                {
                    menu = menu.push(
                        canvas(opacity_graph::Graph {
                            path: path.clone(),
                            start: lo,
                            end: hi,
                            time,
                            region,
                        })
                        .width(Fill)
                        .height(100),
                    );
                    if !path.levels.is_empty() {
                        menu = menu.push(hint(&format!(
                            "{} keys · Drag for opacity. Right-drag for timing.",
                            path.levels.len()
                        )));
                    }
                }
                menu = menu
                    .push(
                        canvas(opacity_graph::skip::Lane(view, path.clone(), time))
                            .width(Fill)
                            .height(44),
                    )
                    .push(hint("Drag to skip. Right-drag to restore repair."))
                    .push(
                        canvas(opacity_graph::Overview(view, path.clone(), time))
                            .width(Fill)
                            .height(24),
                    )
                    .push(row![
                        btn("Zoom +", Navigate(Nav::In)),
                        btn("−", Navigate(Nav::Out)),
                        btn("Fit", Navigate(Nav::Fit)),
                        btn("Center", Navigate(Nav::Center(time)))
                    ])
                    .push(hint("Click the overview strip to pan."));
                menu = menu.push(btn("Skip next 0.1 s", Protect));
                for (j, &[a, b]) in path.gaps.iter().enumerate() {
                    menu = menu
                        .push(row![
                            action(
                                &format!("{:.3} – {:.3} s", a as f32 / 1000., b as f32 / 1000.),
                                Msg::Motion(SeekGap(a)),
                                a <= time && time < b
                            ),
                            btn("Restore", Restore(j))
                        ])
                        .push(row![
                            btn("Set skip start", SetEdge(j, true)),
                            btn("Set skip end", SetEdge(j, false))
                        ]);
                }
            }
            menu = menu.push(rule()).push(heading("Tracking", 13));
            if self.tracking {
                menu = menu.push(action("Stop tracking", Msg::StopEstimate, true))
            } else {
                menu = menu.push(action("Track forward", Msg::Motion(Track), true));
                if r.treatment.is_some_and(|t| t.ai) {
                    menu = menu.push(btn("Track rotation + scale", TrackPose));
                    if !path.poses.is_empty() {
                        let [s, a] = path.pose(time);
                        menu = menu.push(hint(&format!("Mask  {}%   /   {:+}°", s, a as i32 - 90)));
                    }
                }
            }
            menu = if let Some(t) = path.reference {
                menu.push(action(
                    &format!("Clear clean frame  /  {:.3} s", t as f32 / 1000.),
                    Msg::Motion(Reference),
                    true,
                ))
                .push(if self.tracking {
                    hint("Tracking…")
                } else if path.source_keys.is_empty() {
                    column![
                        btn("Align background", Align),
                        btn("Align zoom and rotation", Warp),btn("Align perspective",Perspective)
                    ]
                    .spacing(4)
                    .into()
                } else {
                    btn("Clear alignment", ResetAlignment)
                })
                .push(hint(if path.source_keys.is_empty() {
                    "Set In and Out first. Use perspective for a flat surface viewed at changing angles."
                } else {
                    if !path.perspective.is_empty(){"Perspective aligned. Review before export."}else if path.warp.is_empty() {
                        "Pan aligned. Timing and position edits reset alignment."
                    } else {
                        "Zoom and rotation aligned. Review before export."
                    }
                }))
            } else {
                menu.push(btn("Use current as clean frame", Reference))
                    .push(hint("Choose a clear frame near the start of the shot."))
            };
            if self.treatment().ai {
                menu = menu
                    .push(controls::switch("AI smoothing",path.temporal,Msg::Motion(Temporal)))
                    .push(controls::switch("Learned blend",path.temporal && path.fusion,Msg::Motion(Fusion)))
                    .push(hint(if path.temporal && path.fusion {
                        "Experimental. Weights three aligned repairs during export. Uses fixed smoothing when history is limited."
                    }else{
                        "Export only. Learned blend enables AI smoothing on regions up to 1 MP."
                    }));
            }
            if !self.treatment().ai
                && path.reference.is_none()
                && (self.treatment().fill
                    || (path.levels.is_empty()
                        && r.pixels.is_none()
                        && self.treatment().feather == 0))
            {
                menu = menu.push(controls::switch(
                    "Flicker reduction",
                    path.temporal,
                    Msg::Motion(Temporal),
                ))
            }
            menu = menu
                .push(hint(if path.keys.iter().any(|k| k[0] == time) {
                    "Drag the box to adjust this keyframe."
                } else if path.keys.is_empty() {
                    "No position keyframes yet."
                } else {
                    "Moving the box adds a keyframe. Tracking replaces later keyframes."
                }))
                .push(rule());
        }
        menu.into()
    }
}
