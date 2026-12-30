use super::*;
use iced::widget::column;
use iced::window;
#[derive(Clone, Debug)]
pub enum Action {
    #[cfg(windows)]
    Native,
    #[cfg(windows)]
    Apply,
    #[cfg(windows)]
    Destination(String, String, Box<Msg>),
    #[cfg(windows)]
    Returned(Result<Option<Box<Msg>>, String>),
    Toggle,
    Query(String),
    Cycle(bool),
    Run(usize),
    Frame,
    Drag,
    Maximize,
    Minimize,
    Menu,
}
#[derive(Default)]
pub struct Commands {
    #[cfg(windows)]
    pub native: bool,
    pub open: bool,
    pub custom: bool,
    query: String,
    selected: usize,
}
fn field() -> w::text_input::Id {
    w::text_input::Id::new("commands")
}
impl App {
    fn command_items(&self) -> Vec<(&'static str, Msg)> {
        use Msg::*;
        let mut items = vec![
            ("Browse files", Browse),
            ("Settings", Settings(settings::Change::Open)),
            ("Export queue", Batch(batch::Action::Open)),
            ("Fullscreen    F11", Screen),
        ];
        if !self.fullscreen {
            items.push((
                if self.commands.custom {
                    "Restore native title bar    F10"
                } else {
                    "Use custom title bar    F10"
                },
                CommandMenu(Action::Frame),
            ));
        }
        if let Some(m) = &self.m {
            items.extend([
                ("Fit to window    0", Edit(editor::Edit::Fit)),
                ("Toggle inspector    F6", Panel),
                ("Original    F2", Show(false)),
                ("Undo    Ctrl+Z", Undo),
                ("Redo    Ctrl+Y", Edit(editor::Edit::Redo)),
                ("Import mask", ImportMask),
                ("Load profile", LoadProfile),
            ]);
            for (label, t) in [
                ("Box tool", Tool::Box),
                ("Brush tool", Tool::Brush),
                ("Eraser tool", Tool::Erase),
                ("Move tool", Tool::Move),
                ("Polygon tool", Tool::Polygon),
                ("Pan tool", Tool::Pan),
            ] {
                items.push((label, Edit(editor::Edit::Tool(t))));
            }
            if !m.still {
                items.extend([
                    ("Play video    Space", Play),
                    ("Previous frame    ,", Step(false)),
                    ("Next frame    .", Step(true)),
                    ("Set trim start", SetIn),
                    ("Set trim end", SetOut),
                    ("Clear trim", Full),
                    ("Toggle sound", Mute),
                ]);
            }
            if let Some(r) = self.ed.current() {
                items.extend([
                    ("Preview repair    F3", Show(true)),
                    ("Compare original    F4", Edit(editor::Edit::Compare)),
                    ("Export settings    F8", Export),
                    ("Save mask", SaveMask),
                    ("Save profile", SaveProfile),
                    ("Next region", Edit(editor::Edit::Next)),
                ]);
                if !m.still {
                    if self.treatment().ai {
                        items.push(("Toggle AI smoothing", Motion(motion_ui::Action::Temporal)));
                        items.push((
                            "Toggle learned three-frame blend",
                            Motion(motion_ui::Action::Fusion),
                        ));
                    }
                    items.push((
                        "Motion controls    Ctrl+M",
                        Motion(motion_ui::Action::Toggle),
                    ));
                }
                if (self.treatment().fill || self.treatment().ai)
                    && !r.motion.timed()
                    && r.motion.source_keys.is_empty()
                    && self.mask.is_none()
                {
                    items.push(("Detect shadow or outline", DetectHalo));
                }
            }
        }
        #[cfg(windows)]
        items.push(("Windows keyboard editor    F9", CommandMenu(Action::Native)));
        let query = self.commands.query.to_lowercase();
        items.retain(|(label, _)| {
            let name = label.to_lowercase();
            query.split_whitespace().all(|s| name.contains(s))
        });
        items
    }
    pub fn command_action(&mut self, a: Action) -> iced::Task<Msg> {
        use Action::*;
        match a {
            #[cfg(windows)]
            Returned(result) => {
                self.commands.native = false;
                match result {
                    Ok(Some(msg)) => return self.dispatch(*msg),
                    Ok(None) => {}
                    Err(s) => self.status = s,
                }
            }
            #[cfg(windows)]
            Apply => {
                self.status = "Export destination updated".into();
            }
            #[cfg(windows)]
            Destination(dir, name, msg) if self.out.open && self.progress.is_none() => {
                self.out.options.folder = dir;
                self.out.options.name = name;
                return self.dispatch(*msg);
            }
            #[cfg(windows)]
            Native => {
                if let Some(task) = access::panel(self) {
                    self.commands.native = true;
                    return task;
                }
                if self.ask_lama
                    || self.settings.open
                    || self.browse
                    || self.out.open
                    || self.batch.open
                    || self.learning
                    || self.inference
                    || self.progress.is_some()
                    || (self.rx.is_some() && !self.play)
                {
                    return iced::Task::none();
                }
                self.update(Msg::Blur);
                self.commands.query.clear();
                self.commands.open = false;
                self.commands.native = true;
                let mut actions = self.command_items();
                actions.retain(|(_, m)| !matches!(m, Msg::CommandMenu(Native)));
                if self.ed.current().is_some() {
                    actions.extend([
                        ("Use Fill", Msg::Mode(true)),
                        ("Use Unblend", Msg::Mode(false)),
                        ("AI fill (LaMa)", Msg::Lama),
                        ("Delete selected region", Msg::Edit(editor::Edit::Delete)),
                    ]);
                }
                return access::open(self, actions);
            }
            Drag => return window::get_latest().and_then(window::drag),
            Menu => return window::get_latest().and_then(window::show_system_menu),
            Minimize => return window::get_latest().and_then(|id| window::minimize(id, true)),
            Maximize => return window::get_latest().and_then(window::toggle_maximize),
            Frame if !self.fullscreen => {
                self.commands.custom = !self.commands.custom;
                self.commands.open = false;
                return window::get_latest().and_then(window::toggle_decorations);
            }
            Toggle => {
                if self.commands.open {
                    self.commands.open = false;
                } else if !(self.ask_lama
                    || self.settings.open
                    || self.browse
                    || self.out.open
                    || self.batch.open
                    || self.learning
                    || self.inference
                    || self.progress.is_some()
                    || (self.rx.is_some() && !self.play))
                {
                    self.update(Msg::Blur);
                    self.commands.open = true;
                    self.commands.selected = 0;
                    self.commands.query.clear();
                    return w::text_input::focus(field());
                }
            }
            Query(s) if self.commands.open => {
                self.commands.query = s;
                self.commands.selected = 0;
            }
            Cycle(next) if self.commands.open => {
                let n = self.command_items().len().max(1);
                self.commands.selected =
                    (self.commands.selected + if next { 1 } else { n - 1 }) % n;
            }
            Run(i) if self.commands.open => {
                if let Some((_, msg)) = self.command_items().into_iter().nth(i) {
                    self.commands.open = false;
                    return self.dispatch(msg);
                }
            }
            _ => {}
        }
        iced::Task::none()
    }
    fn palette(&self) -> Element<'_, Msg> {
        use Action::*;
        let list = self.command_items();
        let i = self.commands.selected;
        let mut results = column![].spacing(4);
        if list.is_empty() {
            results = results.push(hint("No matching actions. Try a shorter search."));
        }
        let start = i.saturating_sub(3).min(list.len().saturating_sub(7));
        for (j, (label, _)) in list.iter().enumerate().skip(start).take(7) {
            let selected = i == j;
            results = results.push(
                button(
                    row![
                        text(if selected { "›" } else { " " }).color(CYAN),
                        text(*label).size(16)
                    ]
                    .spacing(12),
                )
                .width(Fill)
                .padding([7, 12])
                .style(move |_, state| button::Style {
                    background: Some(
                        if selected {
                            ACTIVE
                        } else if matches!(state, button::Status::Hovered) {
                            HOVER
                        } else {
                            BG
                        }
                        .into(),
                    ),
                    text_color: if selected { CYAN } else { Color::WHITE },
                    border: iced::border::rounded(5),
                    ..Default::default()
                })
                .on_press(Msg::CommandMenu(Run(j))),
            );
        }
        container(
            container(
                column![
                    row![
                        text("Commands").size(21).color(CYAN),
                        horizontal_space(),
                        action("Close   Esc", Msg::CommandMenu(Toggle), false)
                    ]
                    .align_y(iced::Center),
                    fields::field("Find an action", &self.commands.query)
                        .id(field())
                        .padding(10)
                        .on_input(|s| Msg::CommandMenu(Query(s)))
                        .on_submit(Msg::CommandMenu(Run(i))),
                    results,
                    hint(&format!(
                        "{} matches    /    Up or Down to select    /    Enter to run",
                        list.len()
                    ))
                ]
                .max_width(560)
                .spacing(10)
                .padding(14),
            )
            .style(|_| bg(BG)),
        )
        .center(Fill)
        .into()
    }
    pub fn framed(&self) -> Element<'_, Msg> {
        use Action::*;
        let content = if self.commands.open {
            self.palette()
        } else {
            self.view()
        };
        if !self.commands.custom || self.fullscreen {
            return content;
        }
        let title = self
            .m
            .as_ref()
            .and_then(|m| m.path.file_name())
            .map(|s| s.to_string_lossy().chars().take(32).collect::<String>())
            .unwrap_or_default();
        let drag = w::mouse_area(
            container(text(title).size(13).color(DIM))
                .width(Fill)
                .center_y(34),
        )
        .on_press(Msg::CommandMenu(Drag))
        .on_right_press(Msg::CommandMenu(Menu));
        let bar = row![
            action("PixelVoid", Msg::CommandMenu(Menu), true),
            drag,
            action("Native bar", Msg::CommandMenu(Frame), false),
            action("Minimize", Msg::CommandMenu(Minimize), false),
            action("Max / restore", Msg::CommandMenu(Maximize), false),
            action("Close", Msg::Quit, false)
        ]
        .align_y(iced::Center)
        .spacing(3);
        column![
            container(bar).padding([0, 6]).style(|_| bg(BAR)),
            rule(),
            container(content).width(Fill).height(Fill)
        ]
        .into()
    }
}
#[test]
fn command_search_wraps_and_filters() {
    let mut a = App::default();
    let _ = a.command_action(Action::Toggle);
    assert!(a.commands.open);
    let _ = a.command_action(Action::Cycle(false));
    assert_eq!(a.commands.selected, a.command_items().len() - 1);
    let _ = a.command_action(Action::Query("bar CUSTOM".into()));
    assert_eq!(a.commands.selected, 0);
    assert_eq!(a.command_items().len(), 1);
    let _ = a.command_action(Action::Run(0));
    assert!(a.commands.custom && !a.commands.open);
    let _ = a.command_action(Action::Toggle);
    let _ = a.command_action(Action::Query("nonexistent".into()));
    let _ = a.command_action(Action::Run(0));
    assert!(a.commands.open);
    let _ = a.framed();
    let _ = a.command_action(Action::Toggle);
    a.out.open = true;
    let _ = a.command_action(Action::Toggle);
    assert!(!a.commands.open);
}
