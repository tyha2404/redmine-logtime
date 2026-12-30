//! "Ứng dụng": the reminder and starting with the machine. See `about.rs` for the version.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::*;

use super::card;
use super::{SettingsPage, hint};
use crate::widgets::{field, section};

impl SettingsPage {
    pub(super) fn app(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![self.reminder(cx), self.about(cx)]
    }

    fn reminder(&self, cx: &mut Context<Self>) -> AnyElement {
        let place = match cfg!(target_os = "macos") {
            true => "thanh menu",
            false => "khay hệ thống",
        };
        let intro = format!(
            "Vào ngày làm việc, app gửi thông báo nếu hôm nay hoặc tuần này chưa đủ giờ. Khi bật, đóng cửa sổ chỉ ẩn app xuống {place}; chọn Thoát ở biểu tượng app để tắt hẳn."
        );
        let remind = Checkbox::new("settings-reminder")
            .label("Nhắc khi chưa log đủ giờ")
            .checked(self.draft.reminder_enabled)
            .on_click(cx.listener(|this, checked, _, cx| {
                this.draft.reminder_enabled = *checked;
                this.changed(cx);
            }));
        let time = self.draft.reminder_enabled.then(|| {
            let time = Self::text_box("settings-reminder-time", &self.boxes.time, cx);
            field("Lúc (giờ:phút)", time, cx)
        });
        let login = Checkbox::new("settings-start-at-login")
            .label("Mở cùng máy (chạy ẩn để nhắc giờ)")
            .checked(self.draft.start_at_login)
            .on_click(cx.listener(|this, checked, _, cx| {
                this.draft.start_at_login = *checked;
                this.changed(cx);
            }));
        card(cx)
            .child(section("Nhắc log giờ"))
            .child(hint(intro, cx))
            .child(remind)
            .children(time)
            .child(login)
            .into_any_element()
    }
}
