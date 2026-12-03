//! The ported misc plugins: Platform emulator and No bullet points.

use yapfast_core::yapfast_discord;

use super::plugin_alone;
use crate::halocord::{Change, PLUGINS, changed, id, place};

fn switch(app: &mut crate::app::App, id: &str, on: bool) {
    let plugin = place(id).expect("the plugin");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on },
    );
}

/// Platform emulator: the identify properties say the chosen app while it is
/// on, and Yapfast's own again once it is off.
#[test]
fn platform_emulator_signs_in_as_the_chosen_app() {
    let (mut app, _folder) = super::preview();
    let _alone = plugin_alone();
    assert_eq!(yapfast_discord::client::properties()["os"], "Linux");
    switch(&mut app, id::PLATFORM_EMULATOR, true);
    let plugin = place(id::PLATFORM_EMULATOR).expect("the plugin");
    assert_eq!(yapfast_discord::client::properties()["os"], "Windows");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Choose {
            plugin,
            setting: 0,
            choice: 3,
        },
    );
    let properties = yapfast_discord::client::properties();
    assert_eq!(properties["os"], "Android");
    assert_eq!(properties["browser"], "Discord Android");
    switch(&mut app, id::PLATFORM_EMULATOR, false);
    assert_eq!(yapfast_discord::client::properties()["os"], "Linux");
    assert!(PLUGINS[plugin].settings.len() == 1);
}

/// Disguise: a name copied from the clipboard becomes someone's name for
/// this account alone, is kept in a file, and goes when removed.
#[test]
fn disguise_gives_a_person_a_name_of_your_choosing() {
    use crate::halocord::{Event, disguise_clean, disguise_of};
    let (mut app, folder) = super::preview();
    let _alone = plugin_alone();
    let person = "4242";
    assert_eq!(disguise_of(&app.layout.halocord, person), None, "off");
    switch(&mut app, id::DISGUISE, true);
    let _ = app.update(crate::app::Message::HaloCord(Event::DisguiseName(
        person.into(),
        Some("  Captain Hook\nsecond line ".into()),
    )));
    let _ = app.sync();
    assert_eq!(disguise_clean("  \n"), None);
    let kept = std::fs::read_to_string(app.client.root().join("halocord-disguises.json"))
        .expect("the names are kept");
    assert!(kept.contains("Captain Hook"), "{kept}");
    crate::halocord::load_user_colors(&app.layout.halocord, app.client.root());
    assert_eq!(
        disguise_of(&app.layout.halocord, person).as_deref(),
        Some("Captain Hook")
    );
    switch(&mut app, id::DISGUISE, false);
    assert_eq!(disguise_of(&app.layout.halocord, person), None, "off again");
    drop(folder);
}

/// Fake connections: written entries become connections, a bad entry is
/// skipped and a link that isn't a web address is dropped.
#[test]
fn fake_connections_reads_what_was_written() {
    let list = crate::halocord::parse_connections(
        "GitHub|me|https://github.com/me; twitch | david ;|nobody; steam|x|javascript:1; solo",
    );
    let seen: Vec<_> = list
        .iter()
        .map(|c| (c.kind.as_str(), c.name.as_str(), c.url.as_deref()))
        .collect();
    assert_eq!(
        seen,
        [
            ("github", "me", Some("https://github.com/me")),
            ("twitch", "david", None),
            ("steam", "x", None),
        ]
    );
}
