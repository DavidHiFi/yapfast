//! The plugins of the messages port in the window: Download all attachments
//! adds its menu row only while on and only on a message with more than one
//! file, and Better formatting restyles what goes up only while on.

use yapfast_core::{
    chat::{Attachment, ChatMessage, Placement},
    halocord::better_formatting,
};

use super::preview;
use crate::{
    app::App,
    halocord::{
        BETTER_FORMATTING, Change, DOWNLOAD_ALL, REACTION_LOGGER, changed, message_rows, place,
    },
};

fn switch(app: &mut App, id: &str, on: bool) {
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch {
            plugin: place(id).expect("the plugin"),
            on,
        },
    );
}

fn picture(name: &str) -> Attachment {
    Attachment {
        name: name.into(),
        size: Some(10),
        image: true,
        dimensions: None,
        preview: None,
        preview_failed: false,
        placement: Placement::Message,
        spoiler: false,
        video: false,
        gif: None,
        url: Some(format!("https://cdn.example/{name}").into()),
        description: None,
    }
}

fn labels(app: &App, message: &ChatMessage) -> Vec<String> {
    message_rows(app, message)
        .iter()
        .map(|row| row.label.to_string())
        .collect()
}

#[test]
fn save_all_shows_only_while_on_and_only_with_two_files() {
    let (mut app, _folder) = preview();
    let _alone = super::plugin_alone();
    let two = ChatMessage {
        item: "d:41".into(),
        attachments: vec![picture("a.png"), picture("b.png")],
        ..Default::default()
    };
    let one = ChatMessage {
        item: "d:42".into(),
        attachments: vec![picture("a.png")],
        ..Default::default()
    };
    let save_all = "Save all files".to_owned();

    switch(&mut app, DOWNLOAD_ALL, false);
    assert!(!labels(&app, &two).contains(&save_all));
    switch(&mut app, DOWNLOAD_ALL, true);
    assert!(labels(&app, &two).contains(&save_all));
    assert!(!labels(&app, &one).contains(&save_all));
    switch(&mut app, DOWNLOAD_ALL, false);
    assert!(!labels(&app, &two).contains(&save_all));
}

#[test]
fn better_formatting_restyles_only_while_on() {
    let (mut app, _folder) = preview();
    let _alone = super::plugin_alone();
    switch(&mut app, BETTER_FORMATTING, false);
    assert_eq!(better_formatting::wire("%%hi%%"), "%%hi%%");
    switch(&mut app, BETTER_FORMATTING, true);
    assert_eq!(better_formatting::wire(">>hi>>"), "HI");
    switch(&mut app, BETTER_FORMATTING, false);
    assert_eq!(better_formatting::wire(">>hi>>"), ">>hi>>");
}

#[test]
fn the_reaction_logger_is_listed_with_its_two_settings() {
    let plugin = &crate::halocord::PLUGINS[place(REACTION_LOGGER).expect("the plugin")];
    let headings: Vec<_> = plugin.settings.iter().map(|s| s.heading).collect();
    assert_eq!(
        headings,
        ["Wait before telling", "Ignore your own reactions"]
    );
}
