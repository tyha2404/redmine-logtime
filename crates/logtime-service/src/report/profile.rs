//! What the agent learnt about this Redmine, and the user's own notes: both go into every prompt.

use ai_bridge::Progress;
use ai_bridge::profile::{self, Profile};
use chrono::Utc;

use crate::{Failure, Service};

const PROFILE_KEY: &str = "profile";

impl Service {
    pub fn profile(&self) -> Result<Option<Profile>, Failure> {
        Ok(self.store()?.get_json(PROFILE_KEY)?)
    }

    /// Keeps the user's notes beside what the agent found.
    pub fn save_notes(&self, notes: &str) -> Result<Profile, Failure> {
        let mut profile = self.profile()?.unwrap_or_default();
        profile.user_notes = notes.to_string();
        self.store_profile(&profile)?;
        Ok(profile)
    }

    /// Saves the profile and the instructions the Redmine server gives the agent.
    fn store_profile(&self, profile: &Profile) -> Result<(), Failure> {
        self.store()?.set_json(PROFILE_KEY, profile)?;
        let file = self.paths.profile_file();
        std::fs::create_dir_all(&self.paths.config)
            .and_then(|()| std::fs::write(file, profile::to_instructions(profile)))
            .map_err(|e| {
                let message = "Không lưu được ghi chú cho AI. Kiểm tra ổ đĩa rồi thử lại.";
                Failure::logged("data_folder", message, e)
            })
    }

    /// Lets the agent explore Redmine (read-only) and work out how parent tasks look. The user's
    /// own notes stay.
    pub async fn discover_profile(
        &self,
        on_progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<Profile, Failure> {
        let _job = self.begin_ai()?;
        let mcp = self.redmine_mcp(&self.settings())?;
        let (prompt, schema) = (profile::discovery_prompt(), profile::schema());
        let mut found: Profile = self
            .run_agent(&prompt, &schema, Some(&mcp), on_progress)
            .await?;
        found.user_notes = self.profile()?.unwrap_or_default().user_notes;
        found.generated_at = Some(Utc::now().to_rfc3339());
        self.store_profile(&found)?;
        Ok(found)
    }
}
