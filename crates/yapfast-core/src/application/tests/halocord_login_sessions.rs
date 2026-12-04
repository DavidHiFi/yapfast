//! HaloCord's Better sessions: a new device logged in to the account is told.

use super::*;

fn answer(app: &mut Application, devices: &[(&str, &str)]) {
    app.dispatch(Action::CheckLoginSessions);
    let found = devices
        .iter()
        .map(|(id, label)| ((*id).to_owned(), (*label).to_owned()))
        .collect();
    app.apply(Event::LoginSessions(Ok(found)));
}

#[test]
fn halocord_login_sessions_tell_of_a_device_only_after_the_first_look() {
    let mut app = discord_server();
    answer(&mut app, &[("a", "Discord Client on Windows")]);
    assert_eq!(app.state.notice, None, "the first look only remembers");
    answer(&mut app, &[("a", "Discord Client on Windows")]);
    assert_eq!(app.state.notice, None, "nothing new");
    answer(
        &mut app,
        &[
            ("a", "Discord Client on Windows"),
            ("b", "Chrome on Linux, Berlin"),
        ],
    );
    assert_eq!(
        app.state.notice.as_deref(),
        Some("New login to your account: Chrome on Linux, Berlin.")
    );
}

#[test]
fn halocord_login_sessions_ask_discord_for_the_devices() {
    let mut app = discord_server();
    let effects = app.dispatch(Action::CheckLoginSessions);
    assert!(matches!(
        effects.as_slice(),
        [Effect::Backend(Command::Discord(
            DiscordCommand::LoginSessions
        ))]
    ));
}
