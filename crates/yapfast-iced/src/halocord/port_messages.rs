//! The plugins of the "messages" port: Better formatting, Download all
//! attachments and Reaction logger. Each one's work is in the core's
//! `halocord/`; here is only what the Plugins page shows and what a change of
//! a setting tells the core.

use yapfast_core::halocord::{better_formatting, download_all, reaction_logger};

use super::{Kind, Plugin, Setting, id, off};

pub(super) const BETTER_FORMATTING: Plugin = Plugin {
    id: id::BETTER_FORMATTING,
    name: "Better formatting",
    about: "Turns marks around words into other styles of letters as you send. ^^small^^ goes up as small raised letters, %%caps%% as small capitals, ##wide## as wide letters, &&flip&& as upside down, ==mixed== as mixed capitals, ++leet++ as 1337, $$thick$$ as thick letters, --first-- as First Letters Big, >>upper>> as capitals and <<lower<< as small letters. Code, and marks with a backslash before them, stay as written.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| better_formatting::set(kept.on(plugin)),
    hooks: None,
};

pub(super) const DOWNLOAD_ALL: Plugin = Plugin {
    id: id::DOWNLOAD_ALL,
    name: "Download all attachments",
    about: "Adds Save all files to the menu of a message that has more than one file. It saves every picture and video of the message into your Downloads folder, and a name already there gets a number.",
    on_at_first: false,
    settings: &[off(
        "all_kinds",
        "Take every kind of file",
        "Save documents and other files too, not only pictures and videos.",
    )],
    apply: |kept, plugin| {
        download_all::set_all_kinds(kept.flag(plugin, &plugin.settings[0]));
    },
    hooks: Some(&download_all::DownloadAll),
};

pub(super) const REACTION_LOGGER: Plugin = Plugin {
    id: id::REACTION_LOGGER,
    name: "Reaction logger",
    about: "Tells you when people react to a message of yours, with one notice for each emoji instead of one for every reaction. Discord does not say who reacted, so the notice says how many. It can only tell of messages that Yapfast has loaded.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "wait",
            heading: "Wait before telling",
            note: "Reactions that come within this wait are counted in one notice.",
            kind: Kind::Slider {
                most: 120,
                step: 5,
                unit: " s",
                unless_changed: 15,
            },
        },
        Setting {
            key: "ignore_own",
            heading: "Ignore your own reactions",
            note: "Say nothing about reactions you put on your own messages.",
            kind: Kind::Switch {
                unless_changed: true,
            },
        },
    ],
    apply: |kept, plugin| {
        reaction_logger::set(
            u64::from(kept.value(plugin, &plugin.settings[0])),
            kept.flag(plugin, &plugin.settings[1]),
        );
    },
    hooks: Some(&reaction_logger::ReactionLogger),
};
