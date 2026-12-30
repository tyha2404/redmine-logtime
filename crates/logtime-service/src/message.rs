//! What the user reads when something fails; the technical detail only goes to the log.

use redmine_client::Error as Redmine;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub kind: &'static str,
    /// Says what to do next; no path, error code or secret.
    pub message: String,
}

impl Failure {
    pub fn new(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// Writes `detail` to the log, where secrets are blanked, and shows only `message`.
    pub fn logged(kind: &'static str, message: &str, detail: impl std::fmt::Display) -> Self {
        tracing::warn!("{kind}: {detail}");
        Self::new(kind, message)
    }
}

impl From<Redmine> for Failure {
    fn from(error: Redmine) -> Self {
        let (kind, message): (&'static str, &str) = match &error {
            Redmine::InvalidUrl(_) => (
                "invalid_url",
                "Địa chỉ Redmine không hợp lệ. Nhập dạng https://redmine.congty.vn.",
            ),
            Redmine::InvalidApiKey => (
                "unauthorized",
                "API key không hợp lệ. Chép lại API key từ Redmine.",
            ),
            Redmine::Unauthorized => (
                "unauthorized",
                "Redmine từ chối API key. Chép lại API key, hoặc hỏi quản trị xem REST API đã bật chưa.",
            ),
            Redmine::Forbidden => (
                "forbidden",
                "Tài khoản không có quyền làm việc này. Hỏi quản trị Redmine.",
            ),
            Redmine::NotFound(_) => (
                "not_found",
                "Không tìm thấy trên Redmine. Kiểm tra địa chỉ Redmine hoặc số issue.",
            ),
            // Redmine's own complaints name the field to fix.
            Redmine::Validation(_) => return Self::new("refused", error.to_string()),
            Redmine::Http { .. } => ("server", "Redmine đang gặp lỗi. Đợi một lát rồi thử lại."),
            Redmine::Network(_) if is_certificate_problem(&error) => (
                "certificate",
                "Chứng chỉ SSL của máy chủ không tin được. Nếu là Redmine nội bộ dùng chứng chỉ tự ký, bật tuỳ chọn chấp nhận.",
            ),
            Redmine::Network(_) => (
                "network",
                "Không kết nối được Redmine. Kiểm tra địa chỉ, mạng hoặc VPN rồi thử lại.",
            ),
        };
        Self::logged(kind, message, &error)
    }
}

impl From<logtime_engine::Error> for Failure {
    fn from(error: logtime_engine::Error) -> Self {
        use logtime_engine::Error as Engine;
        match error {
            // Already worded for the user, naming what to fix.
            Engine::Invalid(message) => Self::new("invalid", message),
            Engine::Redmine(e) => e.into(),
            Engine::Newer => Self::new("newer", Engine::Newer.to_string()),
            e => Self::logged(
                "history",
                "Không đọc hoặc ghi được lịch sử trên máy. Kiểm tra ổ đĩa rồi mở lại app.",
                e,
            ),
        }
    }
}

/// True when some cause of `error` is about the server's TLS certificate.
fn is_certificate_problem(error: &dyn std::error::Error) -> bool {
    let mut cause = Some(error);
    while let Some(e) = cause {
        if e.to_string().to_lowercase().contains("certificate") {
            return true;
        }
        cause = e.source();
    }
    false
}

#[cfg(test)]
mod tests {
    use redmine_client::{ClientOptions, RedmineClient};
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};

    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef01234567";

    async fn failure_for(url: &str) -> Failure {
        let client = RedmineClient::new(url, KEY, ClientOptions::default()).unwrap();
        client.current_user().await.unwrap_err().into()
    }

    async fn answering(status: u16, body: &str) -> Failure {
        let server = MockServer::start().await;
        let response = ResponseTemplate::new(status).set_body_string(body);
        Mock::given(any())
            .respond_with(response)
            .mount(&server)
            .await;
        failure_for(&server.uri()).await
    }

    #[derive(Debug)]
    struct Cause(&'static str, Option<Box<Cause>>);

    impl std::fmt::Display for Cause {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(self.0)
        }
    }

    impl std::error::Error for Cause {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            self.1
                .as_deref()
                .map(|c| c as &(dyn std::error::Error + 'static))
        }
    }

    #[tokio::test]
    async fn errors_say_what_to_do_next() {
        let cases = [
            (answering(401, "").await, "unauthorized", "API key"),
            (answering(403, "").await, "forbidden", "quyền"),
            (answering(404, "").await, "not_found", "địa chỉ Redmine"),
            (
                answering(502, "/var/www/redmine/app.rb: boom").await,
                "server",
                "thử lại",
            ),
            // Nothing listens on port 9.
            (failure_for("http://127.0.0.1:9").await, "network", "mạng"),
        ];
        for (failure, kind, advice) in cases {
            assert_eq!(failure.kind, kind, "{failure:?}");
            assert!(failure.message.contains(advice), "{failure:?}");
            for leaked in [KEY, "/var/www", "127.0.0.1", "reqwest", "502", "401"] {
                assert!(!failure.message.contains(leaked), "{failure:?}");
            }
        }
        // Redmine's own complaints name the field to fix, so they are kept.
        let refused = answering(422, r#"{"errors":["Hours is invalid"]}"#).await;
        assert_eq!(refused.kind, "refused");
        assert!(refused.message.contains("Hours is invalid"), "{refused:?}");

        let tls = Cause(
            "error sending request",
            Some(Box::new(Cause(
                "invalid peer certificate: UnknownIssuer",
                None,
            ))),
        );
        assert!(is_certificate_problem(&tls));
        assert!(!is_certificate_problem(&Cause("connection refused", None)));
    }
}
