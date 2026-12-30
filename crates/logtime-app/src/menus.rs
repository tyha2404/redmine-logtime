//! Every command is declared once here; key bindings, menus, tooltips and the palette read this
//! list.

use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::{Action, App, KeyBinding, Menu, MenuItem, SystemMenuType};

use crate::{
    APP_NAME, AnalyzeReport, CloseWindow, GoCalendar, GoHistory, GoLeave, GoReport, GoToday,
    HideApp, HideOthers, NextMonth, OpenPalette, OpenSettings, PreviousMonth, QuickMatch, Quit,
    SaveSettings,
};

pub(crate) struct CommandSpec {
    pub label: &'static str,
    pub make_action: fn() -> Box<dyn Action>,
    pub make_binding: fn() -> KeyBinding,
    pub make_menu_item: fn(String) -> MenuItem,
}

impl CommandSpec {
    /// Its key as this system writes it: "⌘1", "Ctrl+1".
    pub fn keys(&self) -> String {
        let binding = (self.make_binding)();
        let keys = binding.keystrokes().iter();
        keys.map(|k| Kbd::format(k.inner())).collect()
    }
}

/// `cmd-` on macOS, `ctrl-` elsewhere.
macro_rules! primary {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

macro_rules! cmd {
    ($label:literal, $action:expr, $keystroke:expr, $context:expr) => {
        CommandSpec {
            label: $label,
            make_action: || $action.boxed_clone(),
            make_binding: || KeyBinding::new($keystroke, $action, $context),
            make_menu_item: |label| MenuItem::action(label, $action),
        }
    };
}

/// The window, but not a dialog over it.
const WINDOW: Option<&str> = Some("Workspace");
/// The calendar, unless a day of the grid or a text box takes the key.
const MONTHS: Option<&str> = Some("Calendar && !Input && !Grid");
const CALENDAR: Option<&str> = Some("Calendar && !Input");
/// The report's box: its own Enter must not win.
const REPORT: Option<&str> = Some("ReportText > Input");

pub(crate) fn commands() -> &'static [CommandSpec] {
    &[
        cmd!("Bảng lệnh", OpenPalette, primary!("shift-p"), WINDOW),
        cmd!("Lịch tháng", GoCalendar, primary!("1"), WINDOW),
        cmd!("Ghi logtime", GoReport, primary!("2"), WINDOW),
        cmd!("Ngày nghỉ", GoLeave, primary!("3"), WINDOW),
        cmd!("Lịch sử ghi", GoHistory, primary!("4"), WINDOW),
        cmd!("Cài đặt", OpenSettings, primary!(","), WINDOW),
        cmd!("Tháng trước", PreviousMonth, "left", MONTHS),
        cmd!("Tháng sau", NextMonth, "right", MONTHS),
        cmd!("Hôm nay", GoToday, "t", CALENDAR),
        cmd!(
            "Phân tích bằng AI",
            AnalyzeReport,
            primary!("enter"),
            REPORT
        ),
        cmd!("Khớp nhanh", QuickMatch, primary!("shift-enter"), REPORT),
        cmd!("Lưu cài đặt", SaveSettings, primary!("s"), Some("Settings")),
        cmd!("Đóng cửa sổ", CloseWindow, primary!("w"), WINDOW),
        cmd!("Thoát", Quit, primary!("q"), None),
    ]
}

fn command(action: &dyn Action) -> &'static CommandSpec {
    let mut all = commands().iter();
    all.find(|c| (c.make_action)().partial_eq(action))
        .expect("a declared command")
}

/// "Lịch tháng (⌘1)": what a button's tooltip says when a key does the same.
pub(crate) fn tip(label: &str, action: &dyn Action) -> String {
    format!("{label} ({})", command(action).keys())
}

pub(crate) fn key_bindings() -> Vec<KeyBinding> {
    commands().iter().map(|c| (c.make_binding)()).collect()
}

pub fn install(cx: &mut App) {
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.set_menus(app_menus(cfg!(target_os = "macos")));
    let menus = cx.get_menus().unwrap_or_default();
    gpui_kit::base::GlobalState::global_mut(cx).set_app_menus(menus);
}

pub fn app_menus(macos: bool) -> Vec<Menu> {
    let named =
        |action: &dyn Action, label: &str| (command(action).make_menu_item)(label.to_owned());
    let item = |action: &dyn Action| named(action, command(action).label);
    let edit = Menu::new("Sửa").items([
        MenuItem::action("Hoàn tác", Undo),
        MenuItem::action("Làm lại", Redo),
        MenuItem::separator(),
        MenuItem::action("Cắt", Cut),
        MenuItem::action("Chép", Copy),
        MenuItem::action("Dán", Paste),
        MenuItem::action("Chọn tất cả", SelectAll),
    ]);
    let view = Menu::new("Xem").items([
        named(&OpenPalette, "Bảng lệnh…"),
        MenuItem::separator(),
        item(&GoCalendar),
        item(&GoReport),
        item(&GoLeave),
        item(&GoHistory),
    ]);
    if macos {
        vec![
            Menu::new(APP_NAME).items([
                named(&OpenSettings, "Cài đặt…"),
                MenuItem::separator(),
                MenuItem::os_submenu("Dịch vụ", SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action(format!("Ẩn {APP_NAME}"), HideApp),
                MenuItem::action("Ẩn ứng dụng khác", HideOthers),
                MenuItem::separator(),
                named(&Quit, &format!("Thoát {APP_NAME}")),
            ]),
            edit,
            view,
            Menu::new("Cửa sổ").items([item(&CloseWindow)]),
        ]
    } else {
        vec![
            Menu::new("Tệp").items([
                named(&OpenSettings, "Cài đặt…"),
                MenuItem::separator(),
                item(&CloseWindow),
                item(&Quit),
            ]),
            edit,
            view,
        ]
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::Keystroke;

    use super::commands;

    #[test]
    fn every_command_is_declared_once() {
        let main = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        // Label, key; `$` is the main key of the system.
        let contract = [
            ("Bảng lệnh", "$-shift-p"),
            ("Lịch tháng", "$-1"),
            ("Ghi logtime", "$-2"),
            ("Ngày nghỉ", "$-3"),
            ("Lịch sử ghi", "$-4"),
            ("Cài đặt", "$-,"),
            ("Tháng trước", "left"),
            ("Tháng sau", "right"),
            ("Hôm nay", "t"),
            ("Phân tích bằng AI", "$-enter"),
            ("Khớp nhanh", "$-shift-enter"),
            ("Lưu cài đặt", "$-s"),
            ("Đóng cửa sổ", "$-w"),
            ("Thoát", "$-q"),
        ];
        let commands = commands();
        let labels: Vec<_> = commands.iter().map(|c| c.label).collect();
        assert_eq!(labels, contract.map(|(label, _)| label));
        for (n, (label, key)) in contract.iter().enumerate() {
            let key: &'static str = key.replace('$', main).leak();
            let typed = [Keystroke::parse(key).unwrap()];
            let bound =
                |c: &super::CommandSpec| (c.make_binding)().match_keystrokes(&typed) == Some(false);
            let owners: Vec<_> = (0..commands.len())
                .filter(|i| bound(&commands[*i]))
                .collect();
            assert_eq!(owners, [n], "{label} alone has {key}");
        }
    }
}
