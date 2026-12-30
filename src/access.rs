// The dialog and its child controls are owned by Windows. The worker owns
// the immutable snapshot until DialogBoxParamW returns. No App pointer crosses threads.
use super::*;
use std::cell::Cell;
type Handle = isize;
#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> Handle;
    fn GetWindowThreadProcessId(h: Handle, id: *mut u32) -> u32;
    fn DialogBoxParamW(
        instance: Handle,
        name: *const u16,
        owner: Handle,
        proc: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
        data: isize,
    ) -> isize;
    fn EndDialog(h: Handle, result: isize) -> i32;
    fn SetWindowLongPtrW(h: Handle, i: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(h: Handle, i: i32) -> isize;
    fn GetDlgItem(h: Handle, id: i32) -> Handle;
    fn SetDlgItemTextW(h: Handle, id: i32, s: *const u16) -> i32;
    fn GetDlgItemTextW(h: Handle, id: i32, s: *mut u16, n: i32) -> u32;
    fn SendDlgItemMessageW(h: Handle, id: i32, m: u32, w: usize, l: isize) -> isize;
    fn EnableWindow(h: Handle, on: i32) -> i32;
    fn SetFocus(h: Handle) -> Handle;
    fn MessageBoxW(h: Handle, msg: *const u16, title: *const u16, flags: u32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(s: *const u16) -> Handle;
}
struct State {
    template: usize,
    destination: Option<(String, String)>,
    actions: Vec<(&'static str, Msg)>,
    status: String,
    size: Option<[u32; 2]>,
    current: Option<[u32; 4]>,
    result: Cell<Option<Box<Msg>>>,
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn read(h: Handle, id: i32) -> String {
    let mut buf = vec![0; 32768];
    let n = GetDlgItemTextW(h, id, buf.as_mut_ptr(), 32768);
    String::from_utf16_lossy(&buf[..n as usize])
}
unsafe fn warn(h: Handle, msg: &str) {
    MessageBoxW(h, wide(msg).as_ptr(), wide("PixelVoid").as_ptr(), 0x30);
}
const USER: i32 = (2 * std::mem::size_of::<isize>()) as i32;
unsafe extern "system" fn dialog(h: Handle, msg: u32, w: usize, l: isize) -> isize {
    if msg == 0x110 {
        SetWindowLongPtrW(h, USER, l);
        let state = &*(l as *const State);
        SetDlgItemTextW(h, 101, wide(&state.status).as_ptr());
        for (name, _) in &state.actions {
            if SendDlgItemMessageW(h, 102, 0x180, 0, wide(name).as_ptr() as isize) < 0 {
                EndDialog(h, -1);
                return 1;
            }
        }
        SendDlgItemMessageW(h, 102, 0x186, 0, 0);
        if let Some((dir, name)) = &state.destination {
            SetDlgItemTextW(h, 114, wide(dir).as_ptr());
            SetDlgItemTextW(h, 115, wide(name).as_ptr());
        }
        if state.template != 301 {
            SetFocus(GetDlgItem(h, 102));
            return 0;
        }
        for (i, v) in state
            .current
            .unwrap_or([0, 0, 1, 1])
            .into_iter()
            .enumerate()
        {
            let id = 110 + i as i32;
            SetDlgItemTextW(h, id, wide(&v.to_string()).as_ptr());
            EnableWindow(GetDlgItem(h, id), state.size.is_some() as i32);
        }
        EnableWindow(GetDlgItem(h, 105), state.size.is_some() as i32);
        EnableWindow(GetDlgItem(h, 106), state.current.is_some() as i32);
        SetFocus(GetDlgItem(h, 102));
        return 0;
    }
    if msg != 0x111 {
        return 0;
    }
    let ptr = GetWindowLongPtrW(h, USER) as *const State;
    if ptr.is_null() {
        return 0;
    }
    let s = &*ptr;
    let id = w & 0xffff;
    let action = match id {
        2 => {
            EndDialog(h, 0);
            return 1;
        }
        1 | 102 if id == 1 || w >> 16 == 2 => {
            let i = SendDlgItemMessageW(h, 102, 0x188, 0, 0);
            let Some((_, m)) = s.actions.get(i as usize) else {
                return 1;
            };
            if s.destination.is_some() && !matches!(m, Msg::Output(export_ui::Change::Close)) {
                Msg::CommandMenu(commands::Action::Destination(
                    read(h, 114),
                    read(h, 115),
                    Box::new(m.clone()),
                ))
            } else {
                m.clone()
            }
        }
        104 => {
            let path = PathBuf::from(read(h, 103).trim().trim_matches('"'));
            if !path.is_absolute() || !path.is_file() {
                warn(h, "Enter the full path to an existing media file.");
                return 1;
            }
            Msg::Open(path)
        }
        105 | 106 => {
            let Some([fw, fh]) = s.size else { return 1 };
            let mut b = [0u32; 4];
            for (i, val) in b.iter_mut().enumerate() {
                let Ok(n) = read(h, 110 + i as i32).parse::<u32>() else {
                    warn(h, "Enter whole pixel coordinates.");
                    return 1;
                };
                *val = n;
            }
            if b[2] == 0
                || b[3] == 0
                || b[2] > fw
                || b[3] > fh
                || b[0] > fw - b[2]
                || b[1] > fh - b[3]
            {
                warn(
                    h,
                    "Keep the rectangle inside the frame. Width and height must be positive.",
                );
                return 1;
            }
            if id == 106 {
                if !s.current.is_some_and(|v| v[2..] == b[2..]) {
                    warn(
                        h,
                        "Move changes only X and Y. Keep the original width and height.",
                    );
                    return 1;
                }
                Msg::Edit(Edit::Position(b))
            } else {
                Msg::Edit(Edit::Imported(selection::Region {
                    bounds: b,
                    pixels: None,
                    motion: Default::default(),
                    treatment: None,
                }))
            }
        }
        _ => return 0,
    };
    s.result.set(Some(Box::new(action)));
    EndDialog(h, 1);
    1
}
impl State {
    fn show(self) -> Result<Option<Box<Msg>>, String> {
        unsafe {
            let h = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if h == 0 || pid != std::process::id() {
                return Err("Focus PixelVoid before pressing F9.".into());
            }
            let result = DialogBoxParamW(
                GetModuleHandleW(std::ptr::null()),
                self.template as *const u16,
                h,
                dialog,
                &self as *const _ as isize,
            );
            if result < 0 {
                return Err("Keyboard editor unavailable. Use F1 for commands.".into());
            }
        }
        Ok(self.result.take())
    }
}
pub fn open(app: &App, actions: Vec<(&'static str, Msg)>) -> iced::Task<Msg> {
    let current = app.ed.current().map(|r| r.at(app.at));
    let mut status = app.status.clone();
    if let Some(m) = &app.m {
        status = format!(
            "{} by {} pixels. {:.3} seconds. {} regions. {}\r\n{}",
            m.w,
            m.h,
            app.at,
            app.ed.hist.now.regions.len(),
            m.path.display(),
            status
        );
    }
    if let Some(r) = app.ed.current() {
        let t = app.treatment();
        let mode = if t.ai {
            "LaMa"
        } else if t.fill {
            "Fill"
        } else {
            "Unblend"
        };
        let smooth = if !r.motion.temporal {
            "Off"
        } else if t.ai && r.motion.fusion {
            "Learned"
        } else {
            "On"
        };
        status = format!(
            "Region {}. {mode}. Smoothing {smooth}. {}",
            app.ed.hist.now.active + 1,
            status
        );
    }
    let state = State {
        template: 301,
        destination: None,
        status,
        current,
        size: app.m.as_ref().map(|m| [m.w, m.h]),
        actions,
        result: Cell::new(None),
    };
    iced::Task::perform(async move { state.show() }, |r| {
        Msg::CommandMenu(commands::Action::Returned(r))
    })
}

pub fn panel(app: &App) -> Option<iced::Task<Msg>> {
    use batch::Action as Batch;
    use export_ui::Change as Out;
    use settings::Change as Pref;
    let mut actions: Vec<(&'static str, Msg)> = Vec::new();
    let mut status = app.status.clone();
    let mut destination = None;
    if app.settings.open {
        status = app.settings.keyboard_summary();
        if app.settings.busy() {
            actions.push(("Stop current task", Msg::Settings(Pref::Stop)));
        } else {
            actions.extend([
                ("Back to editor", Msg::Settings(Pref::Back)),
                ("Toggle DirectML preference", Msg::Settings(Pref::GpuAI)),
                ("Toggle keeping AI in memory", Msg::Settings(Pref::KeepAI)),
                ("Save preferences", Msg::Settings(Pref::Save)),
                (
                    "Verify LaMa file",
                    Msg::Settings(Pref::Task(models::Work::Check)),
                ),
                (
                    "Download or repair LaMa",
                    Msg::Settings(Pref::Task(models::Work::Download)),
                ),
            ]);
        }
    } else if app.ask_lama {
        status = "LaMa is missing. Download the model to enable AI repair.".into();
        actions.extend([
            ("Return to editor", Msg::CancelLama),
            ("Use Fill instead", Msg::SkipLama),
            ("Download LaMa", Msg::GetLama),
        ]);
    } else if app.batch.open {
        status = app.batch.keyboard_summary();
        if app.batch.picking {
            actions.push(("Finish adding files", Msg::Batch(Batch::Done)));
        } else if app.batch.busy() {
            actions.extend([
                ("Finish active jobs and stop", Msg::Batch(Batch::Drain)),
                ("Stop queue", Msg::Batch(Batch::Stop)),
            ]);
        } else {
            actions.extend([
                ("Back to editor", Msg::Batch(Batch::Back)),
                ("Start queue", Msg::Batch(Batch::Start)),
                (
                    "Retry failed items in filter",
                    Msg::Batch(Batch::RetryFailures),
                ),
            ]);
        }
    } else if app.out.open {
        if app.browse {
            actions.extend([
                ("Cancel directory selection", Msg::Output(Out::Use(false))),
                ("Use this folder", Msg::Output(Out::Use(true))),
            ]);
        } else if let Some(progress) = app.progress {
            status = format!("Export {:.0} percent. {}", progress * 100., status);
            actions.extend([
                ("Pause or resume", Msg::Output(Out::Pause)),
                ("Cancel export", Msg::Cancel),
            ]);
        } else if app.rx.is_some() {
            actions.push(("Back to editor", Msg::Output(Out::Close)));
        } else {
            let o = &app.out.options;
            let video = app.m.as_ref().is_some_and(|m| !m.still);
            let format = if video {
                format!(
                    "MP4, {}. {}",
                    ["H.264", "H.265", "AV1", "RGB lossless"]
                        .get(o.codec)
                        .unwrap_or(&"video"),
                    if o.fps == 0 {
                        "Source frame rate".to_owned()
                    } else {
                        format!("{} fps", o.fps)
                    }
                )
            } else {
                "PNG".into()
            };
            status = format!("{format}. Existing files are kept. {status}");
            destination = Some((o.folder.clone(), o.name.clone()));
            actions.extend([
                (
                    "Apply destination",
                    Msg::CommandMenu(commands::Action::Apply),
                ),
                ("Export a copy", Msg::Output(Out::Start)),
                ("Back to editor", Msg::Output(Out::Close)),
            ]);
            if video {
                actions.extend([
                    ("Use source timing", Msg::Output(Out::Fps(0))),
                    ("Use 24 fps", Msg::Output(Out::Fps(24))),
                    ("Small video preset", Msg::Output(Out::Preset(0))),
                    ("High quality preset", Msg::Output(Out::Preset(1))),
                    ("RGB lossless preset", Msg::Output(Out::Preset(2))),
                ]);
            }
            actions.push(("Add to batch", Msg::Batch(Batch::Add)));
        }
    } else if app.browse {
        actions.push(("Back to editor", Msg::Browse));
    } else {
        return None;
    }
    let state = State {
        status,
        actions,
        current: None,
        size: None,
        template: if destination.is_some() {
            303
        } else if (app.batch.open && app.batch.accepts_files())
            || (app.browse && !app.batch.open && !app.out.open)
        {
            304
        } else {
            302
        },
        destination,
        result: Cell::new(None),
    };
    Some(iced::Task::perform(async move { state.show() }, |r| {
        Msg::CommandMenu(commands::Action::Returned(r))
    }))
}
