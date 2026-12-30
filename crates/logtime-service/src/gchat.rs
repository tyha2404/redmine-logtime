//! Work reports from Google Chat: the user's own messages, read only.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use chrono::{DateTime, Days, Local, NaiveDate, TimeZone as _, Utc};
use google_chat::{ChatClient, Error as Google, Loopback, OAuthClient, Pkce, oauth};
use logtime_config::GoogleAuth;

use crate::settings::keychain_failure;
use crate::{ChatMessage, ChatSpace, Failure, Service};

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// The longest range read at once.
pub const MAX_RANGE_DAYS: i64 = 62;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GchatStatus {
    pub connected: bool,
    pub email: Option<String>,
    /// Fills the form in when connecting again.
    pub client_id: Option<String>,
}

impl From<Google> for Failure {
    fn from(error: Google) -> Self {
        // Most are already worded for the user; the technical ones are not.
        let kind = match &error {
            Google::Cancelled => return Self::new("cancelled", error.to_string()),
            Google::Revoked => "not_connected",
            Google::Timeout | Google::Denied(_) | Google::Forbidden(_) | Google::NotFound => {
                "google"
            }
            Google::Network(_) => {
                let message = "Không kết nối được Google. Kiểm tra mạng rồi thử lại.";
                return Self::logged("network", message, error);
            }
            Google::Http { .. } | Google::Invalid(_) | Google::Io(_) => {
                let message = "Google Chat đang gặp lỗi. Đợi một lát rồi thử lại.";
                return Self::logged("google", message, error);
            }
        };
        let message = error.to_string();
        Self::logged(kind, &message, error)
    }
}

fn not_connected() -> Failure {
    Failure::new(
        "not_connected",
        "Chưa kết nối Google Chat. Vào Cài đặt → Google Chat để kết nối.",
    )
}

fn local_midnight(day: NaiveDate) -> Result<DateTime<Utc>, Failure> {
    day.and_hms_opt(0, 0, 0)
        .and_then(|midnight| Local.from_local_datetime(&midnight).earliest())
        .map(|t| t.with_timezone(&Utc))
        .ok_or_else(|| Failure::new("invalid", "Ngày không hợp lệ."))
}

/// Holds the one sign-in slot.
struct SigningIn<'a>(&'a Service);

impl Drop for SigningIn<'_> {
    fn drop(&mut self) {
        self.0.signing_in.store(false, Ordering::Release);
    }
}

impl Service {
    fn google_auth(&self) -> Result<Option<GoogleAuth>, Failure> {
        self.credentials.google().map_err(keychain_failure)
    }

    fn oauth(&self, id: &str, secret: &str) -> Result<OAuthClient, Failure> {
        Ok(OAuthClient::new(id, secret, self.google.clone())?)
    }

    fn keep_token(&self, token: Option<(String, u64)>) {
        let until = |seconds: u64| Instant::now() + Duration::from_secs(seconds.max(60));
        *self.google_token.lock().unwrap() = token.map(|(t, s)| (t, until(s)));
    }

    pub fn gchat_status(&self) -> GchatStatus {
        match self.google_auth() {
            Ok(Some(auth)) => GchatStatus {
                connected: true,
                email: Some(auth.email),
                client_id: Some(auth.client_id),
            },
            _ => GchatStatus::default(),
        }
    }

    /// Shows Google's consent page with `open` and waits for the user to come back from it.
    pub async fn gchat_connect(
        &self,
        client_id: &str,
        client_secret: &str,
        open: &(dyn Fn(&str) + Sync),
    ) -> Result<GchatStatus, Failure> {
        let (id, secret) = (client_id.trim(), client_secret.trim());
        if id.is_empty() || secret.is_empty() {
            return Err(Failure::new(
                "invalid",
                "Nhập Client ID và Client secret của OAuth client (loại Desktop app).",
            ));
        }
        if !id.ends_with(".apps.googleusercontent.com") {
            return Err(Failure::new(
                "invalid",
                "Client ID có dạng …apps.googleusercontent.com.",
            ));
        }
        self.signing_in
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Failure::new("busy", "Đang chờ đăng nhập Google trong trình duyệt."))?;
        let _slot = SigningIn(self);
        self.sign_in_cancel.store(false, Ordering::Release);

        let oauth = self.oauth(id, secret)?;
        let loopback = Loopback::bind()?;
        let redirect = loopback.redirect_uri()?;
        let pkce = Pkce::new();
        let csrf = oauth::new_state();
        open(&oauth.auth_url(&redirect, &csrf, &pkce)?);
        let cancel = self.sign_in_cancel.clone();
        let code = tokio::task::spawn_blocking(move || {
            loopback.wait_for_code(&csrf, SIGN_IN_TIMEOUT, &cancel)
        })
        .await
        .map_err(|e| Failure::logged("crashed", "Kết nối Google bị dừng. Thử lại.", e))??;

        let tokens = oauth
            .exchange_code(&code, &pkce.verifier, &redirect)
            .await?;
        let incomplete = |what: &str| {
            let message = "Google trả lời thiếu thông tin đăng nhập. Thử kết nối lại.";
            Failure::logged("google", message, format!("no {what}"))
        };
        let refresh_token = tokens
            .refresh_token
            .ok_or_else(|| incomplete("refresh token"))?;
        let id_token = tokens.id_token.ok_or_else(|| incomplete("id token"))?;
        let who = oauth::identity(&id_token)?;
        self.credentials
            .set_google(Some(GoogleAuth {
                client_id: id.to_string(),
                client_secret: secret.to_string(),
                refresh_token,
                user_id: who.sub,
                email: who.email,
            }))
            .map_err(keychain_failure)?;
        self.keep_token(Some((tokens.access_token, tokens.expires_in)));
        tracing::info!("Google Chat connected");
        Ok(self.gchat_status())
    }

    pub fn gchat_cancel_connect(&self) {
        self.sign_in_cancel.store(true, Ordering::Release);
    }

    pub fn gchat_signing_in(&self) -> bool {
        self.signing_in.load(Ordering::Acquire)
    }

    /// Forgets the sign-in here and asks Google to revoke it.
    pub async fn gchat_disconnect(&self) -> Result<GchatStatus, Failure> {
        let auth = self.google_auth().ok().flatten();
        self.credentials
            .set_google(None)
            .map_err(keychain_failure)?;
        self.keep_token(None);
        if let Some(auth) = auth {
            let oauth = self.oauth(&auth.client_id, &auth.client_secret)?;
            if let Err(e) = oauth.revoke(&auth.refresh_token).await {
                tracing::warn!("cannot revoke the Google sign-in: {e}");
            }
        }
        Ok(self.gchat_status())
    }

    /// A client with a working access token; `fresh` skips the kept one, after Google refused it.
    async fn chat(&self, fresh: bool) -> Result<(ChatClient, GoogleAuth), Failure> {
        let auth = self.google_auth()?.ok_or_else(not_connected)?;
        let kept = self.google_token.lock().unwrap().clone();
        let soon = Instant::now() + Duration::from_secs(60);
        let token = match kept.filter(|(_, until)| !fresh && *until > soon) {
            Some((token, _)) => token,
            None => {
                let oauth = self.oauth(&auth.client_id, &auth.client_secret)?;
                let tokens = oauth.refresh(&auth.refresh_token).await?;
                self.keep_token(Some((tokens.access_token.clone(), tokens.expires_in)));
                tokens.access_token
            }
        };
        Ok((ChatClient::new(&token, &self.google)?, auth))
    }

    /// The named groups the user is in.
    pub async fn gchat_spaces(&self) -> Result<Vec<ChatSpace>, Failure> {
        let (client, _) = self.chat(false).await?;
        match client.spaces().await {
            Err(Google::Revoked) => Ok(self.chat(true).await?.0.spaces().await?),
            answer => Ok(answer?),
        }
    }

    /// The user's own messages in `space`, from the start of `from` to the end of `to`.
    pub async fn gchat_messages(
        &self,
        space: &str,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<ChatMessage>, Failure> {
        if to < from {
            return Err(Failure::new(
                "invalid",
                "Ngày bắt đầu phải trước ngày kết thúc.",
            ));
        }
        if (to - from).num_days() >= MAX_RANGE_DAYS {
            return Err(Failure::new(
                "invalid",
                format!("Chỉ lấy tối đa {MAX_RANGE_DAYS} ngày mỗi lần."),
            ));
        }
        let start = local_midnight(from)?;
        let end = local_midnight(to.checked_add_days(Days::new(1)).unwrap_or(to))?;
        let (client, auth) = self.chat(false).await?;
        match client.my_messages(space, &auth.user_id, start, end).await {
            Err(Google::Revoked) => {
                let (client, auth) = self.chat(true).await?;
                Ok(client.my_messages(space, &auth.user_id, start, end).await?)
            }
            answer => Ok(answer?),
        }
    }
}
