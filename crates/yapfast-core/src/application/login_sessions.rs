//! Better sessions: telling of a new device logged in to the Discord
//! account. The window asks now and then ([`Action::CheckLoginSessions`]);
//! the first answer is only remembered, and each later answer names the
//! devices that weren't in the one before.

use super::*;

impl Application {
    pub(super) fn check_login_sessions(&mut self) -> Vec<Effect> {
        if self.state.preview {
            return vec![];
        }
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::LoginSessions,
        ))]
    }

    pub(super) fn login_sessions_found(&mut self, result: Result<Vec<(String, String)>, String>) {
        // A failed look is tried again on the next one; it isn't worth a notice.
        let Ok(found) = result else { return };
        let seen = self.state.login_sessions_seen.take();
        let new: Vec<&str> = match &seen {
            Some(seen) => found
                .iter()
                .filter(|(id, _)| !seen.contains(id))
                .map(|(_, label)| label.as_str())
                .collect(),
            None => vec![],
        };
        if let [first, rest @ ..] = new.as_slice() {
            self.state.notice = Some(if rest.is_empty() {
                format!("New login to your account: {first}.")
            } else {
                format!(
                    "{} new logins to your account, the latest {first}.",
                    new.len()
                )
            });
        }
        self.state.login_sessions_seen = Some(found.into_iter().map(|(id, _)| id).collect());
    }
}
