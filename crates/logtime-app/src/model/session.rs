//! Who is signed in, and what on disk could not be read.

use gpui_kit::{Context, SharedString};
use logtime_config::Problem;
use logtime_service::Service;

use crate::{model, runtime};

#[derive(Default)]
pub struct Session {
    /// The user Redmine says the saved key belongs to.
    pub me: Option<SharedString>,
}

impl Session {
    pub fn load(&mut self, cx: &mut Context<Self>) {
        let service = model::service(cx);
        cx.spawn(async move |session, cx| {
            let answer = runtime::run(async move { service.current_user().await }).await;
            let _ = session.update(cx, |session, cx| {
                // Only a nicety: the calendar explains a connection that fails.
                session.me = answer.ok().map(|user| {
                    let name = format!("{} {}", user.lastname, user.firstname)
                        .trim()
                        .to_string();
                    if name.is_empty() {
                        user.login.into()
                    } else {
                        name.into()
                    }
                });
                cx.notify();
            });
        })
        .detach();
    }
}

/// What the app could not read and therefore leaves alone.
pub fn data_warning(service: &Service) -> Option<String> {
    let settings = service.settings_problem().map(|problem| match problem {
        Problem::Damaged => "File cài đặt bị hỏng nên được giữ nguyên; app đang dùng cài đặt mặc định và không lưu đè.",
        Problem::Newer => "File cài đặt do bản app mới hơn tạo nên được giữ nguyên. Hãy cập nhật app.",
    });
    let history = service.history_problem().map(|failure| failure.message);
    let parts: Vec<String> = settings
        .map(str::to_string)
        .into_iter()
        .chain(history)
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}
