//! Every way out goes through here: the close button, "Đóng cửa sổ" and "Thoát".

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{WindowExt as _, h_flex};
use gpui_kit::*;
use logtime_service::Service;
#[cfg(any(target_os = "macos", test))]
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::model::quit::{Decision, Outcome, Reason, Request, State, decide};
use crate::{model, shell, tray};

/// A question about leaving is on screen.
struct Asking(bool);

impl Global for Asking {}

/// What `Ending` reads while the app is not running its own turn.
#[derive(Clone, Default)]
struct Flags {
    /// Settings changed and not saved yet.
    unsaved: Arc<AtomicBool>,
    /// The app was told to quit.
    exiting: Arc<AtomicBool>,
    /// Writes the user started and Redmine has not answered.
    sending: Arc<AtomicUsize>,
}

impl Flags {
    fn writing(&self, service: &Service) -> bool {
        service.writing() || self.sending.load(Ordering::SeqCst) > 0
    }
}

impl Global for Flags {}

pub fn set_unsaved(unsaved: bool, cx: &mut App) {
    let flags = cx.default_global::<Flags>();
    flags.unsaved.store(unsaved, Ordering::SeqCst);
}

fn set_asking(asking: bool, cx: &mut App) {
    cx.set_global(Asking(asking));
}

/// A write, from the click on until it is dropped: the service begins a moment later, on another
/// thread.
pub struct Sending(Arc<AtomicUsize>);

pub fn sending(cx: &mut App) -> Sending {
    let count = cx.default_global::<Flags>().sending.clone();
    count.fetch_add(1, Ordering::SeqCst);
    Sending(count)
}

impl Drop for Sending {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn set_exiting(cx: &mut App) {
    let flags = cx.default_global::<Flags>();
    flags.exiting.store(true, Ordering::SeqCst);
}

/// Quits, without another question.
pub fn exit(cx: &mut App) {
    set_exiting(cx);
    cx.quit();
}

#[cfg(test)]
pub fn exited(cx: &App) -> bool {
    let flags = cx.try_global::<Flags>();
    flags.is_some_and(|f| f.exiting.load(Ordering::SeqCst))
}

/// Closing the window leaves the app running for the reminder.
pub fn stays(cx: &App) -> bool {
    tray::exists(cx) && model::service(cx).settings().reminder_enabled
}

fn writing(cx: &App) -> bool {
    let service = model::service(cx);
    let flags = cx.try_global::<Flags>();
    flags.map_or_else(|| service.writing(), |f| f.writing(&service))
}

fn state(cx: &App) -> State {
    let service = model::service(cx);
    let flags = cx.try_global::<Flags>();
    let unsaved = flags.is_some_and(|f| f.unsaved.load(Ordering::SeqCst));
    State {
        writing: writing(cx),
        ai_running: service.ai_running(),
        unsaved,
        asking: cx.try_global::<Asking>().is_some_and(|a| a.0),
        reminder_on: service.settings().reminder_enabled,
        has_tray: tray::exists(cx),
    }
}

/// Why the app may not start again now, in words for the user.
pub fn why_no_restart(cx: &App) -> Option<&'static str> {
    let now = state(cx);
    match decide(Request::Restart, now) {
        Decision::Do(_) => None,
        Decision::Refuse if now.writing => Some("Đang ghi lên Redmine. Đợi ghi xong rồi cập nhật."),
        Decision::Refuse => Some("AI đang phân tích. Đợi xong rồi cập nhật."),
        Decision::Ask { .. } | Decision::Ignore => {
            Some("Còn cài đặt chưa lưu. Lưu hoặc bỏ thay đổi rồi cập nhật.")
        }
    }
}

/// Starts the app again, from the place a new version was put in.
pub fn restart(cx: &mut App) {
    if let Some(app) = model::service(cx).installed_app() {
        let app = app.to_path_buf();
        cx.set_restart_path(app);
    }
    set_exiting(cx);
    cx.restart();
}

/// True when the request may go ahead now. Otherwise the user is asked first, and agreeing does it.
pub fn may(request: Request, window: &mut Window, cx: &mut App) -> bool {
    match decide(request, state(cx)) {
        Decision::Do(_) => true,
        Decision::Ask { why, then } => {
            ask(why, then, window, cx);
            false
        }
        Decision::Refuse | Decision::Ignore => false,
    }
}

fn ask(why: Reason, then: Outcome, window: &mut Window, cx: &mut App) {
    let (title, leave) = match then {
        Outcome::Hide => ("Đóng cửa sổ?", "Vẫn đóng"),
        Outcome::Exit => ("Thoát ứng dụng?", "Vẫn thoát"),
    };
    let message = match (why, then) {
        (Reason::Writing, Outcome::Hide) => {
            "Đang ghi lên Redmine. Đóng cửa sổ thì app vẫn ghi tiếp; xem kết quả trong Lịch sử ghi."
        }
        (Reason::Writing, Outcome::Exit) => {
            "Đang ghi lên Redmine. Thoát bây giờ thì lô này dừng giữa chừng, tiếp tục được trong Lịch sử ghi."
        }
        (Reason::Unsaved, Outcome::Hide) => {
            "Còn thay đổi chưa lưu. Đóng cửa sổ thì mất các thay đổi này."
        }
        (Reason::Unsaved, Outcome::Exit) => {
            "Còn thay đổi chưa lưu. Thoát thì mất các thay đổi này."
        }
    };
    set_asking(true, cx);
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(title)
            .close_button(false)
            .overlay_closable(false)
            .keyboard(false)
            .child(div().text_sm().child(message))
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(Button::new("quit-leave").danger().label(leave).on_click(
                        move |_, window, cx| match then {
                            Outcome::Exit => exit(cx),
                            Outcome::Hide => {
                                set_asking(false, cx);
                                set_unsaved(false, cx);
                                window.remove_window();
                            }
                        },
                    ))
                    .child(Button::new("quit-stay").primary().label("Ở lại").on_click(
                        |_, window, cx| {
                            set_asking(false, cx);
                            window.close_dialog(cx);
                        },
                    )),
            )
    });
}

/// "Thoát" from the menu, its shortcut or the tray, wherever the focus is.
pub fn quit(cx: &mut App) {
    if cx.windows().is_empty() && writing(cx) {
        // The question needs a window.
        shell::show(cx);
    }
    let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) else {
        return exit(cx);
    };
    // The action arrives while the window is being updated: ask once it is free.
    cx.defer(move |cx| {
        let _ = window.update(cx, |_, window, cx| {
            if may(Request::Quit, window, cx) {
                exit(cx);
            }
        });
    });
}

#[cfg(any(target_os = "macos", test))]
/// Answers the system when it wants the app to end: from the Dock, or at log out.
pub struct Ending {
    service: Arc<Service>,
    flags: Flags,
    ask: UnboundedSender<()>,
}

#[cfg(any(target_os = "macos", test))]
/// To be asked from outside the app's own turn, so it holds nothing of `App`.
pub fn ending(cx: &mut App) -> Ending {
    let (ask, mut asked) = unbounded_channel();
    cx.spawn(async move |cx| {
        while asked.recv().await.is_some() {
            cx.update(quit);
        }
    })
    .detach();
    Ending {
        service: model::service(cx),
        flags: cx.default_global::<Flags>().clone(),
        ask,
    }
}

#[cfg(any(target_os = "macos", test))]
impl Ending {
    /// True when nothing would be lost. Otherwise the app asks the user.
    pub fn may_end(&self) -> bool {
        let unsaved = self.flags.unsaved.load(Ordering::SeqCst);
        if self.flags.exiting.load(Ordering::SeqCst)
            || !(unsaved || self.flags.writing(&self.service))
        {
            return true;
        }
        let _ = self.ask.send(());
        false
    }
}
