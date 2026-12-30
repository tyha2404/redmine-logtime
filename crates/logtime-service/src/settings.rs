//! Settings, the API key and the first connection.

use std::collections::BTreeSet;

use chrono::{Datelike as _, NaiveDate, NaiveTime};
use logtime_config::{Problem, SaveError, Storage, VaultError};
use logtime_core::Settings;
use redmine_client::User;

use crate::draft::{hours_text, subject_of};
use crate::{Failure, Service};

pub(crate) fn keychain_failure(error: VaultError) -> Failure {
    Failure::logged(
        "keychain",
        "Máy chưa cho app đọc hoặc ghi kho khoá. Chọn Cho phép khi được hỏi, rồi thử lại.",
        error,
    )
}

/// Where a setting is on the Settings page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Account,
    Work,
    Ai,
    App,
}

/// A value that must not be saved: where it is and what to do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    pub group: Group,
    pub message: String,
}

/// The first value of `settings` that must not be saved.
pub fn check(settings: &Settings) -> Result<(), Invalid> {
    let refuse = |group, message: String| Err(Invalid { group, message });
    let hours = settings.hours_per_day;
    if !(hours > 0.0 && hours <= 24.0) {
        let message = "Số giờ mỗi ngày phải lớn hơn 0 và không quá 24.";
        return refuse(Group::Work, message.into());
    }
    if settings.workdays.is_empty() {
        let message = "Chọn ít nhất một ngày làm việc trong tuần.";
        return refuse(Group::Work, message.into());
    }
    for (n, task) in settings.recurring.iter().enumerate() {
        if task.issue_id == 0 {
            let message = format!("Chọn issue cho việc lặp lại thứ {}.", n + 1);
            return refuse(Group::Ai, message);
        }
        if !(task.hours > 0.0 && task.hours <= hours) {
            let (name, most) = (subject_of(&task.label), hours_text(hours));
            let message =
                format!("Số giờ của việc lặp lại “{name}” phải lớn hơn 0 và không quá {most}.");
            return refuse(Group::Ai, message);
        }
    }
    let time = NaiveTime::parse_from_str(settings.reminder_time.trim(), "%H:%M");
    if settings.reminder_enabled && time.is_err() {
        let message = "Giờ nhắc phải có dạng HH:MM, ví dụ 17:30.";
        return refuse(Group::App, message.into());
    }
    Ok(())
}

/// The holidays typed one per line, as 2026-09-02 or 02/09/2026: in order, each once.
pub fn parse_holidays(text: &str) -> Result<Vec<NaiveDate>, Invalid> {
    let mut days = BTreeSet::new();
    let typed = text.split(['\n', ',']).map(str::trim);
    for line in typed.filter(|l| !l.is_empty()) {
        let day = ["%Y-%m-%d", "%d/%m/%Y"]
            .iter()
            .find_map(|format| NaiveDate::parse_from_str(line, format).ok());
        // chrono reads "26" as the year 26: only whole years are meant.
        let Some(day) = day.filter(|d| (1000..10000).contains(&d.year())) else {
            let message = format!(
                "Ngày lễ “{line}” không đúng hoặc không có thật. Dùng 2026-09-02 hoặc 02/09/2026."
            );
            return Err(Invalid {
                group: Group::Work,
                message,
            });
        };
        days.insert(day);
    }
    Ok(days.into_iter().collect())
}

impl Service {
    pub fn settings(&self) -> Settings {
        self.settings.settings()
    }

    /// Why `settings.json` is left alone, when it is.
    pub fn settings_problem(&self) -> Option<Problem> {
        self.settings.problem()
    }

    /// Why nothing can be written to the history, when that is so.
    pub fn history_problem(&self) -> Option<Failure> {
        self.store().err()
    }

    /// Saves what the user chose, unless `check` finds something wrong in it.
    pub fn save_settings(&self, settings: Settings) -> Result<(), Failure> {
        check(&settings).map_err(|invalid| Failure::new("invalid", invalid.message))?;
        self.store_settings(settings)
    }

    /// Saves without checking: the app changes one value, and the others are what they were.
    pub(crate) fn store_settings(&self, settings: Settings) -> Result<(), Failure> {
        self.settings.save(settings).map_err(|e| match e {
            SaveError::Locked(_) => Failure::new(
                "settings_locked",
                "File cài đặt bị hỏng hoặc do bản app mới hơn tạo nên được giữ nguyên. Sửa hoặc đổi tên file rồi mở lại app.",
            ),
            SaveError::Io(e) => Failure::logged("data_folder", "Không lưu được cài đặt. Kiểm tra ổ đĩa rồi thử lại.", e),
        })
    }

    pub(crate) fn api_key(&self) -> Result<Option<String>, Failure> {
        self.credentials.api_key().map_err(keychain_failure)
    }

    /// A key is saved, or the keychain holds one it does not let the app read right now.
    pub fn has_api_key(&self) -> bool {
        !matches!(self.api_key(), Ok(None))
    }

    /// A Redmine address and an API key are saved.
    pub fn is_configured(&self) -> bool {
        !self.settings().redmine_url.trim().is_empty() && self.has_api_key()
    }

    /// Checks the address and key, then saves both. An empty key keeps the saved one.
    pub async fn connect(
        &self,
        url: &str,
        key: &str,
        accept_invalid_certs: bool,
    ) -> Result<User, Failure> {
        let user = self
            .client(Some(url), Some(key), accept_invalid_certs)?
            .current_user()
            .await?;
        self.store_settings(Settings {
            redmine_url: url.trim().to_string(),
            accept_invalid_certs,
            ..self.settings()
        })?;
        if !key.trim().is_empty() {
            self.credentials
                .set_api_key(key)
                .map_err(keychain_failure)?;
        }
        Ok(user)
    }

    /// Who Redmine says the saved key belongs to.
    pub async fn current_user(&self) -> Result<User, Failure> {
        let accept = self.settings().accept_invalid_certs;
        Ok(self.client(None, None, accept)?.current_user().await?)
    }

    /// Asks Redmine who the key belongs to, saving nothing. No key means the saved one.
    pub async fn test_connection(
        &self,
        url: &str,
        key: Option<&str>,
        accept_invalid_certs: bool,
    ) -> Result<User, Failure> {
        let client = self.client(Some(url), key, accept_invalid_certs)?;
        Ok(client.current_user().await?)
    }

    pub fn save_api_key(&self, key: &str) -> Result<(), Failure> {
        self.credentials.set_api_key(key).map_err(keychain_failure)
    }

    /// Forgets the key on this machine; Redmine still knows it.
    pub fn remove_api_key(&self) -> Result<(), Failure> {
        self.credentials.delete_api_key().map_err(keychain_failure)
    }

    /// Where the secrets of this machine are kept.
    pub fn secret_storage(&self) -> Storage {
        self.credentials.storage()
    }
}

#[cfg(test)]
mod tests {
    use logtime_core::RecurringTask;

    use super::*;

    fn refused(change: impl FnOnce(&mut Settings)) -> (Group, String) {
        let mut settings = Settings::default();
        change(&mut settings);
        let invalid = check(&settings).unwrap_err();
        (invalid.group, invalid.message)
    }

    #[test]
    fn invalid_settings_are_refused() {
        assert_eq!(check(&Settings::default()), Ok(()));
        for hours in [0.0, -1.0, 24.5, f64::NAN, f64::INFINITY] {
            let hours = refused(|s| s.hours_per_day = hours);
            let message = "Số giờ mỗi ngày phải lớn hơn 0 và không quá 24.";
            assert_eq!(hours, (Group::Work, message.into()));
        }
        let time = refused(|s| {
            s.reminder_enabled = true;
            s.reminder_time = "25:00".into();
        });
        let message = "Giờ nhắc phải có dạng HH:MM, ví dụ 17:30.";
        assert_eq!(time, (Group::App, message.into()));
        let off = Settings {
            reminder_enabled: false,
            reminder_time: String::new(),
            ..Settings::default()
        };
        assert_eq!(check(&off), Ok(()), "a time nobody uses is not checked");

        let work = |issue_id: u32, hours: f64| RecurringTask {
            issue_id,
            hours,
            label: "#9 Họp daily".into(),
            ..Default::default()
        };
        let no_issue = refused(|s| s.recurring = vec![work(9, 0.5), work(0, 0.5)]);
        let message = "Chọn issue cho việc lặp lại thứ 2.";
        assert_eq!(no_issue, (Group::Ai, message.into()));
        for hours in [0.0, 8.5] {
            let hours = refused(|s| s.recurring = vec![work(9, hours)]);
            let message = "Số giờ của việc lặp lại “Họp daily” phải lớn hơn 0 và không quá 8h.";
            assert_eq!(hours, (Group::Ai, message.into()));
        }
        let whole_day = Settings {
            recurring: vec![work(9, 8.0)],
            hours_per_day: 8.0,
            ..Settings::default()
        };
        assert_eq!(check(&whole_day), Ok(()));

        // Nothing wrong reaches the file.
        let dir = tempfile::tempdir().unwrap();
        let vault = logtime_config::MemoryVault::default();
        let credentials = logtime_config::Credentials::with_vault(vault);
        let paths = logtime_config::Paths::under(dir.path());
        let service = Service::with_credentials(paths, credentials).unwrap();
        let wrong = Settings {
            hours_per_day: 0.0,
            ..Settings::default()
        };
        assert_eq!(service.save_settings(wrong).unwrap_err().kind, "invalid");
        assert_eq!(service.settings().hours_per_day, 8.0);
    }

    #[test]
    fn holidays_and_workdays_are_checked() {
        let days = parse_holidays("02/09/2026\n\n 2026-1-1 , 2026-09-02\n30/4/2026").unwrap();
        let days: Vec<_> = days.iter().map(NaiveDate::to_string).collect();
        assert_eq!(days, ["2026-01-01", "2026-04-30", "2026-09-02"]);
        assert_eq!(parse_holidays(" \n"), Ok(vec![]));
        for wrong in ["2026-02-31", "31/02/2026", "2/9", "Tết", "2026-09-02x"] {
            let invalid = parse_holidays(&format!("2026-01-01\n{wrong}")).unwrap_err();
            assert_eq!(invalid.group, Group::Work);
            let message = invalid.message;
            assert!(message.contains(&format!("“{wrong}”")), "{message}");
            assert!(message.contains("02/09/2026"), "{message}");
        }
        let (group, message) = refused(|s| s.workdays.clear());
        assert_eq!(group, Group::Work);
        assert_eq!(message, "Chọn ít nhất một ngày làm việc trong tuần.");
    }
}
