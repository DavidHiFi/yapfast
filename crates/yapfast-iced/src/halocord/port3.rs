//! The third port (port3): plugins from the owner's other Discord clients
//! that Yapfast still lacked.
//!
//! - Dead members: a greyed Left tag after the name of someone who has left
//!   the server.
//! - Message latency: a tag after the name on a message that took a while
//!   to reach Discord.
//! - More user tags: Owner, Admin, Staff, Mod, VC Mod and Chat Mod tags by
//!   what a member may do in the server.
//! - Pause invites forever: "Until I resume" in a server's Security Actions.
//! - Sort friends: the day each friend request was sent, on its row.
//! - Message fetch timer: how long a channel's messages took to load, in
//!   its top bar.
//! - Better blocked users: a search box over Settings' blocked accounts.
//! - Direct message opener: the new DM box takes a Discord user id.

use yapfast_core::halocord::{self as engine, more_user_tags::Kind as TagKind};

use super::{Kind, Plugin, Setting, id, kept::off};

const fn on_switch(key: &'static str, heading: &'static str, note: &'static str) -> Setting {
    Setting {
        key,
        heading,
        note,
        kind: Kind::Switch {
            unless_changed: true,
        },
    }
}

pub(super) const DEAD_MEMBERS: Plugin = Plugin {
    id: id::DEAD_MEMBERS,
    name: "Dead members",
    about: "A greyed Left tag after the name of someone in a server's chat who is no longer in that server, so old messages from people who left stand out.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: Some(&engine::dead_members::DeadMembers),
};

pub(super) const MESSAGE_LATENCY: Plugin = Plugin {
    id: id::MESSAGE_LATENCY,
    name: "Message latency",
    about: "A tag after the name on a message that took a while to reach Discord, like \"4s late\": amber when it's a little late, red when it's very late, grey when the sender's clock is off. It works on messages that arrive while the app is open.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "threshold",
            heading: "Least delay",
            note: "How late a message must be before it gets a tag.",
            kind: Kind::Slider {
                most: 30,
                step: 1,
                unit: "s",
                unless_changed: 2,
            },
        },
        on_switch(
            "old_android",
            "Spot old Android apps",
            "Old Discord apps on Android stamp messages days behind. Tag them as Old Android in place of a huge delay.",
        ),
        off(
            "ignore_self",
            "Leave your own messages",
            "No tag on messages you sent.",
        ),
    ],
    apply: |kept, plugin| {
        engine::message_latency::set(
            kept.value(plugin, &plugin.settings[0]),
            kept.flag(plugin, &plugin.settings[1]),
            kept.flag(plugin, &plugin.settings[2]),
        );
    },
    hooks: Some(&engine::message_latency::MessageLatency),
};

pub(super) const MORE_USER_TAGS: Plugin = Plugin {
    id: id::MORE_USER_TAGS,
    name: "More user tags",
    about: "A tag after a name in a server's chat for what that member may do there: Owner, Admin, Staff (runs the server, its channels or roles), Mod (deletes messages, kicks or bans), VC Mod (moves or mutes people in calls) or Chat Mod (times people out). Each one can be turned off. Use it in place of Staff tag, not beside it.",
    on_at_first: false,
    settings: &[
        on_switch("owner", "Owner", "Whoever owns the server."),
        on_switch("admin", "Admin", "Members with every permission."),
        on_switch(
            "staff",
            "Staff",
            "Members who may change the server, its channels or roles.",
        ),
        on_switch(
            "mod",
            "Mod",
            "Members who may delete others' messages, kick or ban.",
        ),
        on_switch(
            "vc_mod",
            "VC Mod",
            "Members who may move, mute or deafen people in calls.",
        ),
        on_switch("chat_mod", "Chat Mod", "Members who may time people out."),
    ],
    apply: |kept, plugin| {
        for (kind, setting) in TagKind::ALL.into_iter().zip(plugin.settings) {
            engine::more_user_tags::set_shown(kind, kept.flag(plugin, setting));
        }
    },
    hooks: Some(&engine::more_user_tags::MoreUserTags),
};

pub(super) const PAUSE_INVITES_FOREVER: Plugin = Plugin {
    id: id::PAUSE_INVITES_FOREVER,
    name: "Pause invites forever",
    about: "Adds \"Until I resume\" to a server's Security Actions, beside its hours, so invites stay paused until you turn them back on. You need to be able to manage the server.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| engine::pause_invites_forever::set(kept.on(plugin)),
    hooks: None,
};

pub(super) const MESSAGE_FETCH_TIMER: Plugin = Plugin {
    id: id::MESSAGE_FETCH_TIMER,
    name: "Message fetch timer",
    about: "Shows how long a channel's messages took to load when you opened it, like \"Loaded in 312 ms\", in the channel's top bar.",
    on_at_first: false,
    settings: &[off(
        "show_all",
        "Show quick loads",
        "Show the time even when the messages came in under a tenth of a second.",
    )],
    apply: |kept, plugin| {
        engine::message_fetch_timer::set(kept.flag(plugin, &plugin.settings[0]));
    },
    hooks: Some(&engine::message_fetch_timer::MessageFetchTimer),
};

pub(super) const BETTER_BLOCKED_USERS: Plugin = Plugin {
    id: id::BETTER_BLOCKED_USERS,
    name: "Better blocked users",
    about: "Adds a search box to the blocked accounts in Settings, Discord. It finds people by name, username or user id, and shows every match at once.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| engine::better_blocked_users::set(kept.on(plugin)),
    hooks: None,
};

pub(super) const DIRECT_MESSAGE_OPENER: Plugin = Plugin {
    id: id::DIRECT_MESSAGE_OPENER,
    name: "Direct message opener",
    about: "Lets the new DM box open a DM with anyone by their Discord user id, even someone Yapfast has never seen. Paste the id and pick them.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| engine::direct_message_opener::set(kept.on(plugin)),
    hooks: None,
};

pub(super) const SORT_FRIENDS: Plugin = Plugin {
    id: id::SORT_FRIENDS,
    name: "Sort friends",
    about: "Friend requests already come newest first. This adds the day each one was sent to its row on the Requests screen.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| engine::sort_friends::set(kept.on(plugin)),
    hooks: None,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tag_has_its_own_switch() {
        assert_eq!(MORE_USER_TAGS.settings.len(), TagKind::ALL.len());
        for (kind, setting) in TagKind::ALL.into_iter().zip(MORE_USER_TAGS.settings) {
            assert_eq!(kind.words(), setting.heading);
        }
    }

    #[test]
    fn the_new_tags_are_listed_with_their_settings() {
        for plugin in [DEAD_MEMBERS, MESSAGE_LATENCY, MORE_USER_TAGS] {
            assert!(super::super::PLUGINS.iter().any(|p| p.id == plugin.id));
            assert!(plugin.hooks.is_some());
        }
        assert_eq!(MESSAGE_LATENCY.settings.len(), 3);
        assert!(
            super::super::PLUGINS
                .iter()
                .any(|p| p.id == PAUSE_INVITES_FOREVER.id)
        );
        assert!(
            super::super::PLUGINS
                .iter()
                .any(|p| p.id == SORT_FRIENDS.id)
        );
        assert!(
            super::super::PLUGINS
                .iter()
                .any(|p| p.id == MESSAGE_FETCH_TIMER.id && p.hooks.is_some())
        );
        assert!(
            super::super::PLUGINS
                .iter()
                .any(|p| p.id == BETTER_BLOCKED_USERS.id)
        );
        assert!(
            super::super::PLUGINS
                .iter()
                .any(|p| p.id == DIRECT_MESSAGE_OPENER.id)
        );
    }
}
