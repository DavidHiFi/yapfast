//! Mute all servers: a server's menu gets two rows. One mutes every server
//! for good, with @everyone and role mentions held back, and marks
//! everything read. The other lifts the mutes again.

use super::{Hooks, Picked};
use crate::{
    application::{Action, Application},
    chat::{Muting, NotificationChange},
};

/// The row that mutes every server and marks everything read.
const MUTE_ALL: &str = "mute-all";
/// The row that unmutes every server.
const UNMUTE_ALL: &str = "unmute-all";

pub struct MuteAllServers;

impl Hooks for MuteAllServers {
    fn id(&self) -> &'static str {
        "mute-all-servers"
    }

    fn server_menu(&self, _server: &str, app: &Application) -> Vec<(&'static str, &'static str)> {
        let servers = &app.state.servers;
        let mut rows = Vec::new();
        if servers.iter().any(|server| !server.muted) {
            rows.push((MUTE_ALL, "Mute all servers and mark read"));
        }
        if servers.iter().any(|server| server.muted) {
            rows.push((UNMUTE_ALL, "Unmute all servers"));
        }
        rows
    }

    fn server_pick(&self, action: &str, _server: &str, app: &Application) -> Picked {
        let servers = app.state.servers.iter().map(|server| server.id.clone());
        let mut actions = Vec::new();
        match action {
            MUTE_ALL => {
                for server in servers.clone() {
                    for change in [
                        NotificationChange::Mute(Muting::Always),
                        NotificationChange::SuppressEveryone(true),
                        NotificationChange::SuppressRoles(true),
                    ] {
                        actions.push(Action::ChangeNotifications {
                            place: server.clone(),
                            change,
                        });
                    }
                }
                let chats = app
                    .state
                    .rooms
                    .iter()
                    .filter(|room| room.direct && (room.unread > 0 || room.mentions > 0))
                    .map(|room| room.id.clone());
                actions.extend(servers.chain(chats).map(Action::MarkRead));
            }
            UNMUTE_ALL => {
                let muted = app
                    .state
                    .servers
                    .iter()
                    .filter(|server| server.muted)
                    .map(|server| server.id.clone());
                actions.extend(muted.map(|place| Action::ChangeNotifications {
                    place,
                    change: NotificationChange::Mute(Muting::Off),
                }));
            }
            _ => {}
        }
        Picked {
            actions,
            ..Picked::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::application::Application;

    #[test]
    fn mutes_each_server_and_marks_them_read() {
        let mut app = Application::default();
        for id in ["a", "b"] {
            app.state.servers.push(Arc::new(crate::chat::ChatServer {
                id: id.into(),
                ..Default::default()
            }));
        }
        let rows = MuteAllServers.server_menu("a", &app);
        assert_eq!(rows, [(MUTE_ALL, "Mute all servers and mark read")]);
        let picked = MuteAllServers.server_pick(MUTE_ALL, "a", &app);
        let mutes = picked
            .actions
            .iter()
            .filter(|action| {
                matches!(
                    action,
                    Action::ChangeNotifications {
                        change: NotificationChange::Mute(Muting::Always),
                        ..
                    }
                )
            })
            .count();
        let reads = picked
            .actions
            .iter()
            .filter(|action| matches!(action, Action::MarkRead(_)))
            .count();
        assert_eq!((mutes, reads), (2, 2));
    }

    #[test]
    fn offers_unmute_only_while_one_is_muted() {
        let mut app = Application::default();
        app.state.servers.push(Arc::new(crate::chat::ChatServer {
            id: "a".into(),
            muted: true,
            ..Default::default()
        }));
        let rows = MuteAllServers.server_menu("a", &app);
        assert_eq!(rows, [(UNMUTE_ALL, "Unmute all servers")]);
        let picked = MuteAllServers.server_pick(UNMUTE_ALL, "a", &app);
        assert_eq!(picked.actions.len(), 1);
    }
}
