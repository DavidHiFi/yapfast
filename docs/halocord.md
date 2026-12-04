# HaloCord's build of Yapfast

HaloCord's copy of Yapfast keeps its own code in its own files, so the updater can
replay it onto each Yapfast release with little to conflict. Yapfast's own files
carry only the hooks listed here. When a rebase conflicts, these lines are the
whole list to carry across.

## HaloCord's own files

- `crates/yapfast-iced/src/halocord/`: the window's side of the plugins, one file
  per area, matching the core's `halocord/`.
  - `mod.rs`: the plugin ids (`id`), the plugin list (`PLUGINS`, which only names
    each plugin in the page's order), search, and the plugins' own messages
    (`Event`, carried by `Message::HaloCord`, and `update`).
  - `kept.rs`: what a plugin is, its settings (a choice, a switch, a slider or a
    text), what `layout.json` keeps (`halocord.plugins.<id>`) and `changed`.
  - `voice.rs`, `chat.rs`, `menus.rs`, `buttons.rs`, `members.rs`, `servers.rs`: the plugins of
    each area, what each tells the core, the hooks it plugs in while it's on, and
    what the window draws for it. `menus.rs` is the window's side of plug-in
    point 5 (`menu_rows`, `pick`). `buttons.rs` also shares the account card
    (`card_fit`: the room the name keeps, the plugin buttons in rows above it,
    wrapping onto a new row when one is full (`plugin_rows`), the name cut by
    `ellipsized`, from SickoHours' pull request 2).
  - `rail_top.rs`: Server list indicators (friends online and servers, at the top of
    the server list) and `rail_top`, what plugins put above the home tile: it draws
    Read all's button there too, while its "Where it sits" says the server list.
  - `folder_side.rs`: Server sidebar: an open folder's tiles in their own column beside the
    rail (`server_sidebar`), and the folders it closes (`folder_pressed`, `server_picked`,
    `home_picked`).
  - `presence.rs`: Custom RPC and Animated status, what each tells the Discord
    service (`set_custom_rpc`, `set_animated`).
  - `fake_dialog.rs`: Fake DMs' box (who says it, the text, when, Add) and its
    event; `messages.rs`: the Fake DMs and Message logger plugins, the chat's
    button for the box, and what the timeline draws for them (the danger tone and
    "Deleted" mark, earlier wordings, the folded line).
  - `port_users.rs`: the people plugins that need the window (port-users): Follow user
    (who is followed, kept until Yapfast closes; joins their voice channel when they join
    one) and Bulk friend remove (rows to pick friends, then Yapfast's own Unfriend question
    for each in turn), plus the entries of Last active, Notify user changes and Relationship
    notifier, whose work is in the core.
  - `port_calls2.rs`: the calls plugins that need the window (port-calls2): Cancel friend
    request (the menu row that takes a sent request back), Voice download (the Save button
    on a voice message's player), DM read receipt (the Seen note under your messages of a
    direct chat, with "typing..."), Notification volume (the gain applied to the message
    and mention sounds in `call::play`), Fake detector (the Faking mute and Faking deafen
    marks in the voice lists), Anti-move (`anti_move`, the voice channel it guards and the
    one join it answers), Who's watching (the tip on a LIVE pill saying who watches that
    stream), Voice buttons (Chat and Mute by a name in the voice lists, `person_buttons`),
    Solo audio (a voice menu row and the background volume the others keep, `solo_audio`),
    Random voice (the card's button that joins a channel that fits, `random_voice`) and
    Big file upload (the too-large files staged at the window go to Catbox or Litterbox
    instead, `stage_over_limit`, their links landing in the message box).
  - `port3.rs`: the third port's entries (port3): Dead members, Message latency (its least
    delay, old Android and own-message settings), More user tags (a switch per tag) and
    Pause invites forever, Sort friends, Message fetch timer (its quick-loads switch), Better
    blocked users and Direct message opener, whose work is in the core.
- `crates/yapfast-core/src/halocord/last_active.rs`, `watch_user.rs`, `relationship_notifier.rs`
  and `bulk_friend_remove.rs`: Last active (a menu row that searches `from:<id>`), Notify user
  changes (notifications when a watched person comes online, goes offline or changes voice
  channel, from what the app already holds), Relationship notifier (notifications when a
  friend, a sent request or a server goes away other than by your own hand) and Bulk friend
  remove's picks and queue.
- `crates/yapfast-core/src/halocord/mic_guard.rs` (own3): Mic spam guard. In the call's own
  20 ms frames it holds a person silent after sustained extreme loudness and brings them back
  over 1.5 s after a quiet spell, and with Balance volumes moves each voice towards one level
  within limits. `set(Some(Settings))` turns it on, `None` off.
  `spare` takes the people never touched (friends, while Leave friends alone is on) and
  `take_happened` what it did, for its notices.
- `crates/yapfast-core/src/halocord/stereo_guard.rs` (own3): Stereo guard. In the same frames
  it scores each person's stereo width, side pan and pan swing over 4 s, holds someone whose
  score stays past the level (after a second's grace from when they're first heard) and brings
  them back over 1.5 s once their sound has stayed 6 dB under the level for the wait. `set`,
  `spare` and `take_happened` as Mic spam guard's.
- `crates/yapfast-core/src/halocord/guard_notices.rs` (own3): the two guards' notices ("Muted
  X for extreme loudness.", "Muted X for stereo audio (-22 dB).", "X is back at their own
  volume."), raised in the call's room by each plugin's `Hooks::after`; names come from the
  call, then friends, then the id.
- `crates/yapfast-core/src/halocord/voice_state_fix.rs` (own3): Voice state fix. Its
  `Hooks::after` compares the mute and deafen the call's server lists for this account with
  what it should show (`halocord::voice_state`, so fake mute counts), and when they stay apart
  2.5 s sends the voice state again by waking the voice loop's `fake_changed` wait (no change to
  the fake voice code), at most every 15 s, with an optional notice.
- `crates/yapfast-core/src/halocord/auto_cam_off.rs` (own3): Auto camera off's rules, its watch
  of who is in the call (people there when the call or the camera began don't count) and its
  notice; ranks come from `halocord::staff::rank` over `Application::member_standing`.
- `crates/yapfast-iced/src/halocord/own3_voice.rs` (own3): the entries and settings of Mic spam
  guard, Stereo guard, Voice state fix and Auto camera off; `spare_friends`, which `sync.rs`'
  `sync` calls after `rejoin_call` to hand both guards the friends list; and `auto_cam_off`,
  called next, which turns the camera off with `voice::Command::Video(false)`.
  `tests/halocord_own3.rs` is their window test (and Rejoin calls').
- `crates/yapfast-core/src/halocord/last_call.rs` (own3): Rejoin calls. Keeps the call this
  account is in in `halocord-last-call.json` in the data folder, and decides, under the
  plugin's rules (wait, age, only DMs, skip an empty call), whether a start goes back in.
- `crates/yapfast-iced/src/halocord/own3_calls.rs` (own3): the entry and settings of Rejoin
  calls, and `rejoin_call`, which `sync.rs`' `sync` calls after `halocord::follow_user`: it
  feeds the core the call off the client's state and joins as `follow_user` does
  (`RequestJoinVoice` then `ConfirmVoiceSwitch`).
- `crates/yapfast-core/src/halocord/fake_dms.rs`: Fake DMs: messages kept in
  `halocord-fake-dms.json` in the data folder, merged into a chat as it is
  published, with the "Local" mark, the menu rows and `parse_when`. Never sent.
- `crates/yapfast-core/src/halocord/message_logger.rs`: Message logger: the
  bounded log (2,000 messages) of what was deleted and the earlier wordings of
  what was edited, its menu row, and the people, channels and servers its page
  says to leave alone (`ignores_place`, from SickoHours' pull request 21).
- `crates/yapfast-iced/src/settings/pages/halocord.rs`: Settings' HaloCord group: the
  overview, the Plugins page (filter, All/On/Off, area chips and the plugins as
  cards drawn from `PLUGINS`), the plugin and MochaCord dialogs, and Backup &
  Restore's page and buttons.
- `crates/yapfast-iced/src/settings/pages/halocord_themes.rs`: the Themes page: the
  theme tiles, the editor's page, the MochaCord tile's cog.
- `crates/yapfast-iced/src/halocord/areas.rs`: which area each plugin belongs to, for
  the chips (a table by id, so `Plugin` has no area field).
- `crates/yapfast-iced/src/halocord/deck.rs`: the Stream Deck plugin: a small server on
  `127.0.0.1:47830` while it's on (`subscription`), what the keys draw (`/state`) and
  each press (`/press/<key>`, answered by `asked`). Only requests with the
  `X-HaloCord-Deck: 1` header, this computer's host name and no origin get in. Screen
  keys 1 to 4 are the screens left of the main one, the main one, right of it and above
  it (`slots`). The deck's own plugin, `com.davidhifi.yapfast`, lives in
  `packaging/streamdeck/` (its README says how to build, test and install it).
- `crates/yapfast-iced/src/halocord/backup.rs`: Backup & Restore's file: the plugins,
  MochaCord's options, the person's own themes and the theme chosen.
- `crates/yapfast-iced/src/mochacord.rs`: MochaCord's look: what `layout.json` keeps
  under `mochacord` (glass on and strength, accent gradient, corner roundness, font
  and weight, and the one-time switch flag), applying it, the glass fills' alpha
  (`glass`, `Dock`), the first-start switch to the theme, and the Windows backdrop
  (direct `dwmapi` calls, so no new dependency).
- `crates/yapfast-iced/src/mochacord/blur.rs`: when the glass shows (`glass_shows`:
  glass asked, a see-through surface, and Windows blurring; never the window's
  focus), what Windows says about its effects (transparency effects, battery
  saver), and the accent policy's acrylic blur that keeps blurring behind another
  window.
- `playback.rs` and `uploads.rs` in the window crate: where Voice
  download's Save button sits on a voice message's player (`voice_save`), and where Big file
  upload takes the too-large files as they are picked, pasted or dropped (`stage_over_limit`).
- `crates/yapfast-iced/src/settings/pages/mochacord.rs`: MochaCord's options, drawn in the dialog the Themes page opens.
- `crates/yapfast-iced/src/halocord/theme_files.rs`: Appearance's Save to file and
  Load from file (a theme as the JSON `layout.json` keeps it in).
- `crates/yapfast-core/src/halocord/themes.rs`: HaloCord's themes (Catppuccin
  Macchiato and Frappé, MochaCord Blue, Green and Pink, Rosé Pine, Kanagawa,
  Everforest, One Dark) and the colour roles, with `roles` working out any a theme
  leaves clear.
- `crates/yapfast-iced-kit/src/fonts/pick.rs`: gives the chosen font Yapfast's text
  name at each weight, and keeps Yapfast's own font behind it.
- `crates/yapfast-iced-kit/icons/halo-logo.svg`, `packaging/icon.svg`,
  `packaging/windows/yapfast.ico` and `scripts/make_windows_icon.py`: the blue to
  mauve icon (`scripts/make-windows-icon` runs the script).
- `crates/yapfast-core/src/halocord.rs`: switches the core reads (flat microphone,
  bit rate, fake mute and fake deafen: `voice_state` is what others are sent), `Tag`,
  and the plug-in points: the `Hooks` a plugin writes, `plug` to put
  them in or take them out, and the calls each hook below makes.
- `crates/yapfast-core/src/halocord/staff.rs`: the staff tag plugin's hook (owner,
  admin and mod by names in chat), its crown and role-colour switches, and `tag_of`, the
  tag by a name outside chat (member list, voice channels, profiles).
- `crates/yapfast-core/src/halocord/dead_members.rs`, `message_latency.rs` and
  `more_user_tags.rs` (port3): Dead members (a greyed Left tag for an author who left the
  server, from `left_server`), Message latency (a tag for a message that reached Discord late:
  `note` keeps each live message's gap between its nonce and its id, the old Android fix and
  the amber, red and grey tones as Vencord has them) and More user tags (Owner, Admin, Staff,
  Mod, VC Mod and Chat Mod by permissions from `member_standing`, the first shown that fits).
- `crates/yapfast-core/src/halocord/pause_invites_forever.rs` (port3): Pause invites forever's
  switch and its pause with no end (`FOREVER`, 0 hours). `people_input.rs` takes it as Security
  Actions' hours only while the plugin is on; `server_settings/invites.rs` opens the dialog on it
  when the server has `INVITES_DISABLED` and sets or clears that feature once a save goes through;
  the window's `server_settings/people.rs` lists "Until I resume" after the hours; and
  `yapfast-discord`'s `service.rs` `pause_server` turns the feature on for it, off for any other
  choice, pausing DMs for a day. The test is in `application/tests/people.rs`.
- `crates/yapfast-core/src/halocord/better_blocked_users.rs` (port3): Better blocked users'
  switch and its search (`finds`). The window's `settings/pages/discord.rs` puts the box over the
  blocked accounts and lists what it finds.
- `crates/yapfast-core/src/halocord/direct_message_opener.rs` (port3): Direct message opener's
  switch and `offer`, which `discord_text/account.rs` calls on the new DM box's Discord search so
  a typed user id comes up as someone to message.
- `crates/yapfast-core/src/halocord/message_fetch_timer.rs` (port3): Message fetch timer. Hook 2
  starts a channel's clock as `Command::Open` goes out, hook 1 stops it at the `Latest` page of
  `Event::HistoryLoaded`, and the window's `header.rs` writes `shown` in the top bar.
- `crates/yapfast-core/src/halocord/sort_friends.rs` (port3): Sort friends' switch and the day a
  friend request was sent (`sent_on`). `yapfast-discord`'s `service/tracker.rs` hands each
  request its `since`, and the window's `friends/requests.rs` adds the day to the request's row.
- `crates/yapfast-core/src/halocord/copy_user_mention.rs`: Copy mention in a
  Discord user's menu.
- `crates/yapfast-core/src/halocord/copy_media_link.rs`: Copy file link in a file's
  menu.
- `crates/yapfast-core/src/halocord/copy_file_contents.rs`: Copy file text in a text
  file's menu (downloads it as Copy Image does; the window copies it as text).
- `crates/yapfast-discord/src/halocord/invites.rs`: Show hidden things' record of the
  servers whose invites are paused.
- `crates/yapfast-discord/src/halocord/song_link.rs`: Song link's buttons ask song.link's
  public API (`api.song.link/v1-alpha.1/links`) where a song is, only when pressed.
- `crates/yapfast-iced/src/halocord/song_buttons.rs`: the buttons, and song.link's answers.
- `crates/yapfast-discord/src/halocord.rs`: Show song name's switch and `song_name`, and
  Platform indicators' record of which of
  Discord's apps each person is on, from a presence's `client_status`.
  Also Platform emulator's `set_platform` and `platform`, the `os` and `browser` it signs in as.
- `crates/yapfast-discord/src/halocord/presence.rs`: Custom RPC's activity (type
  numbers, timer, pictures, buttons, the console platform), Animated status's lines, the outside
  pictures' keys, and `Watch`, which a session keeps to put both in the
  presence it sends and to say when to send again (one timer, idle while both
  are off).
- `crates/yapfast-iced-kit/icons/halo-desktop.svg`, `halo-phone.svg`, `halo-web.svg`:
  its marks; a console (`embedded`) takes the kit's own `gamepad.svg`.
- `crates/yapfast-core/src/halocord/copy_sticker_link.rs`: Copy sticker link and Open
  sticker link (512 px, lossless where the media server takes it; not for animated Lottie
  stickers) in a sticker's menu.
- `crates/yapfast-core/src/halocord/quick_mention.rs`: Mention in a message's menu
  (puts the sender's name in the message box), and `author`, whom the hover bar's @
  button mentions.
- `crates/yapfast-core/src/halocord/copy_user_url.rs`: Copy profile link in a
  Discord user's menu.
- `crates/yapfast-core/src/halocord/new_user.rs`: the new account tag plugin's hook (an amber tag by
  accounts younger than N days, read from the Discord id), its day count, and
  `new_for_days`, for the tag in the member list and on profiles.
- `crates/yapfast-core/src/halocord/send_timestamps.rs`: Send timestamps (a written
  `<t:13:30>` goes up as a Discord timestamp) and its tests.
- `crates/yapfast-core/src/halocord/no_bullets.rs`: No bullet points (a message's lines that
  start `- `, `* ` or `+ ` go up with the mark escaped, outside code blocks) and its tests.
- `crates/yapfast-iced/src/halocord/disguise.rs`: Disguise (a name you gave someone, kept in
  `halocord-disguises.json`, drawn in place of theirs) and its menu rows.
- `crates/yapfast-iced/src/halocord/port_misc.rs`: No bullet points' and Platform emulator's
  plugins (their work is in the core's `no_bullets.rs` and the discord crate's `halocord.rs`),
  and Fake connections' list and `fake_connections`.
- `crates/yapfast-core/src/halocord/notification_title.rs`: Notification title (a reply's
  notification names whom it replies to).
- `crates/yapfast-iced/src/halocord/port_media.rs`: the media group's plugins from the old
  HaloCord: Sharper pictures (Fix images quality), TIDAL links (Tidal embeds, a button under
  a message with a TIDAL link that opens the TIDAL app or tidal.com; a playable embed can't be
  drawn natively) and Notification filter (Toast notifications; the pop-up's place, time and
  opacity are the system's, so only what may notify is kept).
- `crates/yapfast-iced/src/halocord/gif_transfer.rs`: GIF transfer's Export and Import
  buttons (shown by `picker/gifs.rs` in the Favorites view), the file's format and its
  dialogs. `crates/yapfast-core/src/halocord/gif_transfer.rs` merges a file's GIFs into the
  favourites (`Action::ImportFavoriteGifs`, which keeps them on Discord; `Action::ShowNotice`
  says what a file did in the notice banner).
- `crates/yapfast-iced/src/halocord/expression_cloner.rs`: Expression cloner's "Clone to..."
  rows (one per custom emoji of a message, and one on a sticker's menu, each with the servers
  this account may add to as its submenu), their keys and the download from Discord's picture
  hosts. `menus.rs` adds the rows and starts the download. `Media::Cloned` hands the picture to
  `Action::CloneExpression`, which `crates/yapfast-core/src/application/expression_cloner.rs`
  checks (the right to add there) and sends to Discord as the server's Emoji and Stickers
  pages do.
- `crates/yapfast-iced/src/halocord/profile_copy.rs`: Profile copy button's "Copy profile to
  mine" row, which `menus.rs` adds to a person's menu while their card is open, and the
  download of their avatar and banner from Discord's picture hosts. `Media::ProfileCopied`
  hands them to `Action::CopyProfile`, which `crates/yapfast-core/src/application/profile_copy.rs`
  turns into one `DiscordCommand::SaveProfile` of the main profile.
- `crates/yapfast-iced/src/halocord/lyrics_status.rs`: Lyrics status. A one-second tick
  (`app/subscription.rs` adds it while the plugin is on) reads the "Listening to" activity
  of `state.discord_activities`, asks lrclib.net for the synced lyrics of a new song
  (`Media::LyricsFetched`) and sets the line now sung as the presence-only status line of
  `crates/yapfast-discord/src/halocord/presence.rs` (`set_animated`), never Discord's saved
  custom status.
- `crates/yapfast-iced/src/halocord/better_sessions.rs`: Better sessions. A half-minute beat
  (`app/subscription.rs` adds it while the plugin is on) sends `Action::CheckLoginSessions` at
  the chosen pace; `crates/yapfast-core/src/application/login_sessions.rs` asks Discord for
  `GET /auth/sessions` (`DiscordCommand::LoginSessions`), remembers the first answer and puts
  a notice up for each later device. Discord can't name a session, so none is offered.
- `crates/yapfast-iced/src/halocord/media_buttons.rs`: the GIF maker, Clip upload and Voice
  messages buttons before the message box's own. `composer.rs` hands the box's buttons to
  `halocord::media_row` after `timestamp_button`; each plugin's `button` shows only while it
  is on, in a Discord room where `can_attach()` is true (Voice messages keeps its stop button
  while recording).
- `crates/yapfast-iced/src/halocord/gif_maker.rs`: GIF maker. The button opens a picture
  picker (`rfd`); the pictures are joined off the window's thread by `image`'s GIF encoder
  into a looping GIF in a folder of its own under the temporary one, then `Action::Stage`
  adds it to the message. The first picture sets the size.
- `crates/yapfast-iced/src/halocord/clip_upload.rs`: Clip upload. The button opens a video
  picker and stages the file (the room's size limit is checked by `Action::Stage` as for any
  file). With "Send as a Discord clip" on it first calls `staged::mark(name, Kind::Clip)`.
- `crates/yapfast-iced/src/halocord/voice_messages.rs` and
  `crates/yapfast-core/src/voice_recording.rs`: Voice messages. The button starts a
  `Recorder` (default microphone, 20 ms Opus packets on a thread of its own, at most five
  minutes) and stops it; a half-second tick (`app/subscription.rs`, only while recording)
  picks up one that ended by itself. The file is Ogg Opus; it is staged after
  `staged::mark("voice-message.ogg", Kind::Voice { seconds, waveform })`.
- `crates/yapfast-discord/src/halocord/staged.rs`: what a staged file is to be sent as, by
  its name (a clip, or a voice message with its length and waveform). `api.rs` reads it in
  `upload` (`is_clip`), `attachments` (`is_clip`, `duration_secs`, `waveform`) and `send`
  (the voice message flag, 1 << 13); `service.rs` forgets the names once the message went.
- `crates/yapfast-discord/src/halocord/ogg_opus.rs`: the Ogg Opus writer (`OpusHead` and
  `OpusTags` pages, lacing, CRC) and Discord's waveform (up to 256 peak bytes, base64).
- `crates/yapfast-discord/src/halocord/audio_player.rs`: Better audio player's switch and its
  recording: `VoiceMessage::of` in `message.rs` asks `halocord::audio_player::of` for a message
  that isn't a voice message but starts with an `audio/*` file, so the voice message player
  (waveform, move, speed) shows in place of its file card. `port_media.rs` sets the switch.
- `crates/yapfast-discord/src/halocord/image_quality.rs`: Sharper pictures' setting and the
  size `scaled_url` asks Discord's media server for.
- `crates/yapfast-core/src/halocord/toast_notifications.rs`: Notification filter's hook, which
  drops a `Live::Notify` the page refuses (direct messages, servers, a list of people).
- `crates/yapfast-core/src/halocord/favorite_anything.rs`: Favorite anything (still
  pictures and attached videos as favourites). Turning it on or off only affects messages
  shown afterwards.
- `crates/yapfast-core/src/halocord/fix_file_extensions.rs`: Fix file extensions (a
  `.jfif` photo goes up as `.jpg`) and its tests.
- `crates/yapfast-core/src/halocord/embedded_urls.rs`: Embedded URLs (a post's link goes
  up with an embed fixer's site in its place) and its tests.
- `crates/yapfast-core/src/halocord/auto_zipper.rs`: Auto zipper (a listed file goes up
  as a stored ZIP of it, made in memory) and its tests.
- `crates/yapfast-core/src/halocord/better_forwards.rs`: Better forwards' switch (a forward
  to one conversation stays where it is).
- `crates/yapfast-core/src/halocord/universal_mention.rs`: Universal mention (the people of
  this account's DMs among `@`'s suggestions on Discord).
- `crates/yapfast-core/src/halocord/better_formatting.rs`: Better formatting (`^^small^^`,
  `%%caps%%`, `##wide##`, `&&flip&&`, `==mixed==`, `++leet++`, `$$thick$$`, `--First--`,
  `>>UPPER>>`, `<<lower<<` go up as other styles of letters; code is left alone) and its tests.
- `crates/yapfast-core/src/halocord/download_all.rs`: Download all attachments (a "Save
  all files" row in a message's menu, saving into Downloads with numbered names) and its tests.
- `crates/yapfast-core/src/halocord/reaction_logger.rs`: Reaction logger (the live hook counts
  reactions on your messages, and `after` tells of them once the wait is over) and its tests.
- `crates/yapfast-iced/src/halocord/port_messages.rs`: the plugins of the "messages"
  port (Better formatting, Download all attachments and Reaction logger): their `Plugin`
  entries and settings.
- `crates/yapfast-core/src/discord_audio/flat.rs`: the stereo loader's flat
  microphone, and the switch between it and Yapfast's own capture mid-call.

## Adding a plugin

1. If it needs the core (a hook on actions, events, commands, menus or tags), add
   `crates/yapfast-core/src/halocord/<name>.rs` with a unit struct that implements
   `Hooks` (its `id` is the plugin's id), and its tests. Name it in `halocord.rs`
   (`pub mod <name>;`).
2. Add its id to `id` in `crates/yapfast-iced/src/halocord/mod.rs`. The id is what
   `layout.json` keeps, so it never changes once shipped.
3. Add one `const` in its area's file:

   ```rust
   pub(super) const MY_PLUGIN: Plugin = Plugin {
       id: id::MY_PLUGIN,
       name: "My plugin",
       about: "What it does, in one plain sentence.",
       on_at_first: false,
       settings: &[off("my-switch", "A switch", "What the switch does.")],
       apply: |_, _| {},
       hooks: Some(&engine::my_plugin::MyPlugin),
   };
   ```

4. Put it in `PLUGINS` where it belongs on the page. If the window side needs
   messages of its own (a press on something it draws, a task's reply), add a
   variant to `Event` in `halocord/mod.rs` and its arm in `update`; buttons send
   `Message::HaloCord(..)`, so no Yapfast file changes for them.
5. Tests: one for what the hook does (core), and one that switches it on through
   `changed` and checks the window (`tests/halocord_buttons.rs` has examples).
6. If a Yapfast file has to call in, add the call and name the file under "Hooks in
   Yapfast's files". The window test `every_hook_is_in_the_docs` fails otherwise.
7. `scripts/halocord-check.ps1` must pass before a release.

## Presence plugins

Custom RPC and Animated status change only the presence the gateway is sent,
never Discord's saved settings. Each session's `Watch` holds the plugins'
settings (set by the window through `set_custom_rpc` and `set_animated`) and
adds them after the custom status, game and music are merged. A change to a
setting waits 1.5 s for more typing; switching a plugin on or off is sent at
once. Animated status has one timer, armed only while it has two or more
lines, never under 30 s. Custom RPC needs an Application ID for pictures and
buttons. An outside picture link is turned into a key with
`POST /applications/{id}/external-assets` once per link and kept for the run;
a link Discord refuses stays out. Invisible shares no activity.

## Plug-in points

A plugin writes only the `Hooks` it needs; each does nothing unless written. The
numbers match the port plan.

1. Actions and events, before and after (`application.rs`): `dispatch` and `apply`
   ask `keeps_action` / `keeps_event` first and return nothing if a plugin drops it;
   both end with `halocord::after`, which may change or add to the effects. An event
   that opens a room runs a nested `dispatch`, so `after` can see both.
2. Commands on their way out (`yapfast-iced/src/client.rs`, `execute`): a
   `Backend` effect a plugin holds back (`halocord::sends`) isn't sent.
3. Live Discord events (`discord_text/commands.rs`, `live`): `halocord::live` runs
   before the interactions and the channels see the event; a dropped one goes
   nowhere.
4. Message extras (`yapfast-iced/src/message/mod.rs`, `author_line`): the plugins'
   tags after OP or APP. `extras(message, app)` gives `Tag`s (words, crown, colour);
   `halocord::tag` draws one, in the APP chip when it has no colour.
5. Menu rows (`yapfast-iced/src/menus.rs`): `MenuAct::Plugin`; `open_menu` adds
   `halocord::menu_rows` before Delete; `carry_out` sends the row's key
   (`plugin-id/action`) to `halocord::pick`; `act` lists it with the menus' own.
   A row's pick gives actions for the app and text to copy. A person's menu takes
   rows the same way (`person_menu`, `person_pick`): `open_person_menu` adds
   `halocord::person_rows`, and `carry_out` sends a row picked in a menu with a
   `place` to `halocord::chosen`, which routes it to the person.
   A file's or sticker's menu takes rows too (`attachment_menu`, `attachment_pick`):
   a right click sends `image_viewer::Event::Attachment`, `halocord::attachment_menu`
   opens the rows, and a key ending `#<index>` goes to `halocord::attachment_pick`.
6. Setting kinds: in HaloCord's own files only. Kept values stay plain JSON (a
   number, `true`/`false` or a string), so the stereo loader's saved bit rate reads
   as before.

## Hooks in Yapfast's files

Window (`yapfast-iced`):

- `lib.rs`: `mod halocord;` and `mod mochacord;`; in `run`, `mochacord::prepare(&root);`
  before `fonts::install`.
- `layout.rs`: the `mochacord: crate::mochacord::Kept` field on `Layout`.
- `app/mod.rs`: `mochacord::first_start` after the layout is opened, and
  `layout.mochacord.apply();` after `layout.halocord.apply();`.
- `app/view.rs`: `mochacord::glass(..)` on the navigation's fill and on the window's
  clear colour (`window_style`).
- `sidebar/mod.rs`: the same on the channel list's ground. `window_bar.rs`: the same on
  the title bar's ground.
- `shell.rs`: `transparent` in `window_settings`; `mochacord::frame(window)` in
  `opened`; `mochacord::refresh_effects` in `focus_changed`.
- `rail.rs`: `HOME_ROOM` above the home tile, and `logo_tile` (the riced icon).
- `settings/pages/mod.rs`: `mod mochacord;`, `Pref::MochaCord(Change)` and its arm.
- `layout.rs`: the `halocord: crate::halocord::Kept` field on `Layout`.
- `app/mod.rs`: `layout.halocord.apply();` before `layout.voice.apply();` at start (the
  Volume booster's cap is set before people's saved volumes play).
- `settings/mod.rs`: the HaloCord group (`Section::HaloCord`, `Plugins`, `Themes`,
  `Backup`) with their titles, icons and pages, the `halo` field and
  `Event::HaloCord`, the dialog stacked over the page, Escape closing a dialog first,
  and the search (`section_found`): a plugin by `halocord::any_found`, a theme by name,
  MochaCord's option words.
- `settings/pages/mod.rs`: `mod halocord;`, `Pref::HaloCord(Change)`, and its arm in
  the change handler, which calls `halocord::changed` (keeps it under `halocord`,
  and sends the voice state again when a fake mute or deafen switch changes in a call).
- `app/mod.rs`, `app/message.rs`, `app/layers.rs`, `app/view.rs` (Fake DMs' box): the
  `fake_dm` field and its `Message::FakeDm` arm, `Layer::FakeDm` (in `LAYERS`, `moves`,
  `field_keeps_escape`, `is_open`, `layer_key` and `shut`), its line in the dialog list,
  and `fake_dms::open(client.root())` before `layout.halocord.apply()`.
- `header.rs`: `header_buttons` pushes `halocord::fake_button` (Fake DMs) after
  Jump to start.
- `message/mod.rs` (Message logger and Fake DMs): `collapsed_row` before the body,
  `message_ink` after `ink`, and `notes` after `(edited)`.
- `menus.rs`: `open_menu` lets `halocord::kept_deleted` rows open a menu, and
  `takes_apps` excludes `halocord::is_fake_row`.
- `client.rs`: plug-in point 2, one match arm in `execute`.
- `message/mod.rs`: after the cards, `halocord::song_buttons` (Song link's buttons under a
  song, and TIDAL links' buttons under a TIDAL link; `halocord/mod.rs` exports
  `port_media::message_buttons` under that name).
- `yapfast-discord/src/message.rs`: `scaled_url` asks `halocord::image_quality::scale` for a
  sharper size first (Sharper pictures).
- `message/mod.rs`: plug-in point 4, a loop in `author_line`.
- `menus.rs`: plug-in point 5, `MenuAct::Plugin` and its three lines; `open_menu`
  adds `halocord::message_rows` (the engine's rows, then Find reply's, then Song link's
  "Open on song.link" while that plugin is on and the message has a Spotify, Apple Music,
  YouTube Music or TIDAL song link). Song link's hook is `halocord::chosen`, which sends the
  pick to `menus.rs`'s `own_pick`; that opens the outside site song.link in the browser, with
  the message's first song link and the country code set in the plugin (`halocord::song_page`
  and `song_links`). The song link and the country code therefore go to song.link when it is
  clicked, and nowhere before.
- `message/hover_bar.rs`: `hover_bar` pushes `halocord::mention_button` after Edit or
  Reply (Quick mention's @, one `if let`).
- `search.rs`: a result's message goes through `halocord::search_result` (Search result
  menu's right click, one call around `found_view`).
- `person_menu.rs`: plug-in point 5, `open_person_menu` adds `halocord::person_rows`
  (two lines, `rows` is `mut`), which adds Copy status link's and Copy profile
  colors' rows after the engine's.
- `place_menus.rs`: plug-in point 5 for a server's menu: `place_menu` adds
  `halocord::server_rows` after the server's own rows (not in the channel header's menu);
  `halocord/menus.rs` prefixes each key `server:` and `halocord::chosen` sends such a pick to
  the core's `server_pick` (Mute all servers, New server settings' Apply row). Core
  `halocord.rs` has the two hooks `server_menu` and `server_pick` (default no rows).
- `app/settle.rs`: `settle` also calls `halocord::new_servers` (New server settings: a server
  that shows up in the list after the first one gets the chosen mute, level, @everyone, role
  and show-all settings, once; the known list is core state, not kept on disk, so a server
  joined while Yapfast is closed isn't seen).
- `status.rs`: the account popover's profile row, `halocord::profile_server` (Account panel
  server profile: while a server is open the row reads Edit server profile and opens
  `Action::EditServerProfile` for it).
- `crates/yapfast-core/src/halocord/mute_all_servers.rs`, `new_guild_settings.rs`: the
  engine side of Mute all servers and New server settings.
- `message/attachments.rs`: plug-in point 5, `file_card` and `stickers` wrap what they draw in a
  right click (`RightPress`, `Event::Attachment`; a few lines each).
- `picker/stickers.rs`: a sticker tile's `mouse_area` goes through `halocord::sticker_tile`,
  which adds Copy sticker link's right click while it's on (one line).
- `image_viewer.rs`: the `Event::Attachment` variant and its empty arm.
- `app/screens.rs`: one arm in `image_event` calling `halocord::attachment_menu`.
- `account.rs`: the User area plugin's options. `height(compact)` beside `HEIGHT`,
  `Event::Plugin(Change)`, and `view` reads `layout.halocord.dock()` for compact mode
  (smaller, inside the channel list), hidden dropdown arrows and the extra buttons,
  and says "Faking mute" or "Faking deafen" under the name in a call. The Game
  activity button's `Event::ShowGame` and its arm send `Action::ShowGame`. The
  plugin buttons (`plugin_buttons`, each drawn by `plugin_button`) sit in rows of
  their own above the name (the kit's `dock_button`), and `full_height` is the card's
  height with those rows. `halocord::card_fit` says how many go on each row and how
  many rows they take, and the room the name keeps, cut by `halocord::ellipsized`;
  `COMPACT_AVATAR`, `COMPACT_BUTTON`, `plugin_buttons` and `plugin_button` are
  `pub(crate)` for it. On MochaCord the card's buttons wear the friends count's face
  (`tinted_button`, the kit's `IconButton::pill`), and `card_dock` rounds the card.
- `app/view.rs`: on MochaCord with the User area compact, the card sits under the
  sidebar alone (`account::card_dock`), never over the server list.
- `profile/body.rs`: `member_since` draws both dates through `halocord::exact_day`
  (Better joined date's whole date and days ago on pointing), and `profile_top` asks
  `halocord::full_picture` what a click on the banner, or on the full profile's
  picture, sends (View icons); `role_chips` makes a chip a button when
  `halocord::role_press` gives it a message (Clickable roles).
- `image_viewer.rs`: `Viewed::zoomed`, `Event::Zoom` and its arm (Open, Close and
  Step reset it), `View::zoomed`, and the picture sized by `halocord::zoom_size`
  and wrapped by `halocord::zoomable` (Image zoom).
- `info_cards.rs` and `app/screens.rs`: `Event::ProfileRole`, its empty arm, and its
  arm in `info_event`, which opens the role's card and closes the profile
  (Clickable roles).
- Core `chat.rs`, `discord_text/render.rs`, `application/profiles.rs` and
  `yapfast-discord/src/ready.rs`: `ProfileRole::id`, which `named_roles` gives, and
  `show_role` names and colours a role from the open profile, or else from the server's own
  roles (`server_roles`) for a role clicked where nothing else names it, as a member list
  heading (Clickable roles).
- `message/mod.rs`: after the plugins' tags by an author's name, `halocord::chat_badges` (Show
  badges in chat); `sync.rs`: `sync` notes the open profiles' badges with `halocord::note_badges`,
  and asks for `halocord::badge_pictures` with a message's other pictures.
- `message/mod.rs` (`author_line`), `members.rs` (a member's row) and `sidebar/dms.rs` (a DM's
  row): a name takes `halocord::name_color` / `dm_name_color` in place of its colour and style
  when one is set (Custom user colours); `sync.rs`' `make_lists` starts with
  `halocord::load_user_colors`.
- `status.rs`: the popover's bottom uses `account::full_height`.
  Before User Settings, `halocord::popover_rows`' rows (Better user tools), each sending its
  `Press` as the top bar's buttons do.
- `sync.rs`: `sync` starts with `halocord::stop_mic_test_in_call` and `halocord::recall_radar`
  (Better user tools: Off the radar keeps what it put aside, the status and whether the game
  showed, in the data folder's `halocord-off-the-radar.json`, so a restart while off the radar
  still puts it back; the file goes once it's back) and
  `halocord::follow_majority` (Follow majority: who has been in your voice channel with
  you, kept in `Kept::voice_company`, not kept on disk; once another voice channel of the
  server holds more than half of them, two at least, it joins that one). It goes on with
  `halocord::follow_user` (port-users: Follow user joins the voice channel a followed person
  is in; Bulk friend remove opens Yapfast's Unfriend question for the next picked friend
  once the last is answered).
- `menus.rs`: `person_rows` ends with `halocord::port_users::rows` (Follow user's and Bulk friend
  remove's rows), and `own_pick` hands their picks to `port_users::pick`.
- `browser.rs`: opens the pages HaloCord's plugins ask for (a sticker at full size, a
  song's page, a profile's decorations).
- `rail.rs`: `rail_view` puts `halocord::rail_top`'s items above the home tile (Read all's
  button and Server list indicators' counts).
- `rail.rs`: `Rail::side`, Server sidebar's tiles, drawn by `side_view` beside the rail (its
  tiles don't drag); `rail::width`, the rail's width with that column, which
  `conversation::navigation`, `arrange.rs` (`finish_moving`), `sidebar/mod.rs` (`room`, the
  header's and events' menus), `account.rs` and `halocord/buttons.rs` (the compact card) use
  in place of `rail::WIDTH`; `update` asks `halocord::home_picked`, `server_picked` and
  `folder_pressed`, and gives a folder's press `halocord::server_sidebar` as `sync.rs`'
  `make_lists` does for the rail's items (`Kept::folder_side_open`, not kept, says whether
  the column shows).
- `rail.rs`: `home_tile` asks `halocord::home_face` first (Home typing's dots while someone
  types in a DM), else draws the logo; `typing.rs`: `dots`, the typing line's dots on their
  own, `pub(crate)` for it.
- `app/settle.rs`: `settle` starts with `halocord::keep_channel` (Keep current channel: the
  conversation kept in `halocord-channel` in the app's folder opens once listed, if the plugin
  was on as the window started and nothing else was opened first, and the one open is kept);
  `app/mod.rs`: the `halocord_kept` field it keeps its state in.
- `members.rs`: `heading_row` wraps the heading in `halocord::role_heading` (Clickable roles: a
  role's heading opens its card).
- `profile/body.rs`: the card (`Mode::Card`) shows the connections when
  `halocord::connections_on_card` (Show connections).
- `sync.rs`: `make_lists` starts with `halocord::note_presences` (Last online: who of the DMs
  went offline); `sidebar/dms.rs`: a DM's row says `halocord::last_online` under the name when
  nothing else is said there.
- `call/popups/person.rs`: `volumes_view` ends the sliders at `halocord::volume_cap()`
  (200 unless the Volume booster is on), in place of 200.
- `app/message.rs`: `Message::HaloCord(halocord::Event)`, the plugins' own messages
  (Click to unmute's click, and any plugin's press or reply); `app/mod.rs`: its arm in
  `update`, which calls `halocord::update`.
- `sidebar/voice.rs`: `voice_person` ends its marks with `halocord::unmute_mark`, a click-to-unmute
  mark beside someone muted for this account (one `if let`).
- `sidebar/channels.rs`: `room_row` pushes `halocord::voice_count` (the Voice count plugin's number)
  before the badge on a voice channel's row (one `if let`).
- `members.rs`: `member_row` draws the timed-out clock with `halocord::timeout_clock` (Show
  timeout duration's time left on pointing), pushes `halocord::in_voice_mark` after it, then
  `halocord::name_marks` with `Place::MemberList` (Staff tag's admins and mods,
  New account tag), then
  `halocord::platform_marks` (one `if let` each).
- `sidebar/dms.rs` (a DM's row, after its tags, through `halocord::dm_marks` by the room),
  `message/mod.rs` (`author_line`, after the
  plugins' tags), `sidebar/voice.rs` (`voice_person`, after the unmute mark) and
  `profile/body.rs` (`handle_line`, after the badges): `halocord::name_marks` with the
  place, what plugins put by a name there (Platform indicators' marks while its switch
  for that place is on, and User voice show's speaker on messages and profiles; one
  `if let` each).
- `shell.rs`: in `shell_sync`, a copied download goes through `halocord::copied_text` first:
  text Copy file text asked for goes on the clipboard as text, anything else as a picture.
- `links.rs`: `follow_link` opens a masked link with no question while Always trust links
  is on, and a spoiler click reveals the message's other spoilers while Reveal all
  spoilers is on (one `if` each).
- `rail.rs`: `folder_face` draws the open face while Plain folder icon is on.
- `header.rs`: `header_buttons` pushes `halocord::start_button` (Jump to start)
  before the search field (one `if let`).
- `timeline/view.rs`: `timeline_row` hands the row to `halocord::click_row` (Message click
  actions), which wraps it in the kit's `DoublePress`: with `halocord::double_click`'s
  message, or, while a triple or Backspace click is set, saying each press.
- `rail.rs`: a server tile's tooltip name goes through `halocord::tip_member_count` (Member
  count's "· 1,234 members", one line).
- `app/subscription.rs`: `subscription` adds `halocord::click_keys` (Backspace held and let
  go, while a Backspace click is set).
- `app/mod.rs`: the `halocord_clicks` field (Message click actions' presses counted so far).
- Kit `widgets/pointer.rs`: `DoublePress::presses`, which says each press on the same
  terms as a double press.
- `sync.rs`: `make_lists` drops friend requests from the DM home's count and the count
  beside Friends while No pending count is on (one `if` each).
- Core `application/places.rs`: `open_invite` starts a new link with
  `halocord::first_invite()` (Invite defaults) in place of 7 days and no limit.
- Core `application.rs` and `application/messages.rs`: `Action::JumpToStart`, and
  `jump_to_start` and `start_item`; `seek` shows a channel's first message when
  the item sought is the channel's own id (Jump to start).
- Core `application/tests/unread.rs`: the Jump to start test.
- Core `application/messages.rs`: `forward` opens the one conversation forwarded to unless
  `halocord::better_forwards::stays()` (Better forwards).
- Core `application.rs`: `mention_candidates` adds `halocord::universal_mention::add`'s people
  on Discord, before the groups (Universal mention), through `marked_mention_candidates`,
  which says where they are; `mention_suggestions` offers the conversation's own people
  first, then them.
- Core `application/compose.rs`: `outgoing_body` runs the text through
  `halocord::send_timestamps::wire` first (Send timestamps), then
  `halocord::embedded_urls::wire` (Embedded URLs), then
  `halocord::better_formatting::wire` (Better formatting), then
  `halocord::no_bullets::wire` (No bullet points).
- Core `discord_text/render.rs`: `notification` runs the author's name through
  `halocord::notification_title::author` (Notification title).
- Core `discord_text/gifs.rs`: `favorite_gif` asks `halocord::favorite_anything::offered`
  whether an attachment can be a favourite, and its favourite's id (Favorite anything).
- Core `discord_text/open_channel.rs`: `Rendering`'s `favorite_anything` (and its line in
  `alike`), so switching Favorite anything renders the open channel's rows again.
- Core `discord_text/tests.rs`: `Rendering`'s new field in
  `messages_render_again_once_what_they_show_changes`, and
  `halocord_favorite_anything_reaches_rows_already_shown`.
- `message/attachments.rs`: the GIF corner leaves out a still picture's favourite
  (`halocord::favorite_anything::still`). Switching Favorite anything on or off changes
  only the messages shown afterwards.
- Core `discord_text/open_channel.rs`: `upload_name` runs the name through
  `halocord::fix_file_extensions::name` first (Fix file extensions), and
  `start_send` runs each file's name and bytes through `halocord::auto_zipper::zipped`
  before naming it (Auto zipper).
- `tests/settings.rs`: `halocord_sends_stereo_at_510_unless_changed`.
- `tests/look_fixes.rs`: checks long plugin descriptions and theme names stay inside their cards.
- `yapfast-iced-kit/form.rs` (shared form fields and colour inputs used by MochaCord settings); `form.rs`.
- `call/dock.rs`: MochaCord's user dock panel (full width, one edge, a hover state).
- `tests/user_dock.rs`: the MochaCord user dock fills the foot, and Compact tightens it.
- Core `discord_voice/tests.rs`: a fake deafen shows on this account's own tile and
  leaves the real mute and deafen alone.
- `tests/calls.rs`, `tests/media.rs`, `tests/menus.rs`, `tests/navigation.rs`,
  `tests/writing.rs`: tests of the Volume booster, the copy rows, the buttons beside
  Settings and Show timeout duration, in Yapfast's own test files.
- Core `application/tests/servers.rs`: the invite test's Invite defaults lines.
- Core `application/tests/mentions.rs`: `halocord_universal_mention_suggests_the_people_of_dms`,
  `halocord_universal_mention_ranks_the_conversations_people_first`.
- `window_bar.rs`: `Event::Halo(Press)` with its arm in `update` (a plugin's button
  pressed), and the buttons `halocord::presses` lists, pushed before Inbox in
  `window_bar`.
- `account.rs`: the same buttons beside Settings, when the window has no title bar of
  its own.
- `picker/gifs.rs`: `gif_pick` asks `halocord::inserts_gif` whether a GIF goes into the
  message box (GIF paste swaps Shift's meaning), in place of reading Shift itself.
  `gifs_view` asks `halocord::gif_buttons` for GIF transfer's Export and Import buttons
  by the field in the Favorites view.
- `composer.rs`: `composer_box` pushes one slot (the counter, or a `Space`) between the field and the emoji button.
  It also hands its buttons to `halocord::chat_buttons` (Hide chat buttons' arrow, before
  them, or alone while they're hidden), and the result to `halocord::timestamp_button`
  (Send timestamps' clock, before them while its picker is on).
  `composer_look` ends the timed-out line with `halocord::timeout_note` (the time left).
  Better upload button: `plus` opens the file dialog when `halocord::uploads_first`
  (through `plus_uploads`, which also picks the +'s tip, "Attach files (right click for more)"), and the menu moved to `plus_menu`;
  `composer_box` wraps the + in `halocord::upload_button`, whose right click sends the new
  `Event::PlusMenu`, with its arm.
- `uploads.rs`: picked and dropped files go to `halocord::stage_over_limit` first (Big file upload).
- `playback.rs`: a voice message's player takes `halocord::voice_save` (Voice download's save button).
- Core `discord_voice/fakes.rs`: the fake camera's and fake stream's switches and what they send.
- `sidebar/channels.rs`: the Direct Messages heading pushes the close all button when its plugin is on.
- `message/mod.rs`: after the plugins' tags by an author's name, `halocord::message_timeout`'s
  clock (Show hidden things).
- `rail.rs`: a server's name when pointed at goes through `halocord::server_tip` (Show hidden
  things: Invites paused).
- `looks.rs`: `LooksMadeWith`'s `song_names`, so switching Show song name makes the member
  list's lines again.
- `sync.rs`: after the member list's lines are made, `halocord::add_member_count` puts the count's line first.
- `settings/mod.rs`: the `theme_file` field on `Settings`, and `return` before
  `self.theme_event` (it gives a task now).
- `settings/appearance.rs`: `Event::SaveFile`, `LoadFile`, `FileRead`, `FileDone` and
  their arms; `theme_event` returns a task. The tiles, the editor's page and `file_note`
  moved to the Themes page (`pages/halocord_themes.rs`); Appearance keeps a Theme row
  with a Change button.
- `settings/mod.rs`: `Build::halocord` and the free `build_stamp`, which wraps every line
  inside the sidebar and shows "HaloCord for Yapfast N" above the Yapfast line. The root
  crate fills it from `build_info::halocord_line`, which reads the `HALOCORD_BUILD`
  number that `build.rs` passes on (the updater can set it; without it the line has no
  number).
- Updates come from HaloCord's own releases, not Yapfast's. `halocord/updates.rs` holds
  the rules (the Stable and Nightly channels, the build numbers, which release is newer)
  and `look_up`; the root crate's `src/update/halocord.rs` asks GitHub and puts a release
  in place. Hooks: `settings/mod.rs` gives HaloCord's group the `Section::Updates` page
  (`pages/updates.rs`, moved out of About, which keeps only its card and links);
  `settings/updates.rs` heads nothing itself and its notice opens Updates;
  `desktop.rs`'s `Updates::look` takes the choices, so a look follows the channel;
  `updates.rs` opens Updates for the release notification; the root `src/desktop.rs`'s
  `Updates` impl calls `update::halocord`; `build.rs` passes `HALOCORD_NIGHTLY` on as
  `YAPFAST_BUILD_HALOCORD_NIGHTLY`; the root `Cargo.toml` adds `chrono` to `desktop`.
  The `HaloCord Nightly` workflow builds the `nightly` pre-release, with the files
  `scripts/halocord-package.py` names.
- `markdown.rs`: inline code and code blocks fill with the theme's `code` role, not
  `panel`.
- `active_now.rs`: `card_corners` gives the head's and the last row's lit edge the
  card's round corners (`lit_style` takes per-corner radii).
- `conversation.rs`: `navigation` adds `rail::side_width` for Server sidebar's folder column.
- `tests/mod.rs`: `mod halocord_buttons;`, `mod halocord_button_pictures;`,
  `mod halocord_fixes;` and `mod halocord_presence;`.

Kit (`yapfast-iced-kit`) and vendor:

- `fonts.rs`: `mod pick;`, and a call in `install` before the fallback list.
- `widgets/pointer.rs`: `DoublePress`, a left double press that leaves the child its
  presses; `widgets/mod.rs`: `Inner::interaction`, the child's pointer look.
- `style.rs`: `set_corner_scale`, read in `rounded`, `edge` and `round`; `controls.rs` `lit_style` takes its corners from `round`, and its radius may be per corner.
- `dialog.rs`: draws HaloCord's riced floating card over the theme's dialog style.
- `widgets/motion.rs`: `set_speed` scales popup open/close timings for MochaCord's motion setting.
- `widgets/smooth.rs` and `smooth/bar.rs`: `BarGradient` and `set_bar_look`, drawn in
  `Smooth::draw`.
- `renderer.rs`: `want_glass`, `glass_wanted`, `glass_active`.
- `controls.rs`: `field_style` rings a field in the theme's `focus` role; `choices_within`
  puts its options on as few even lines as hold their measured words (`choice_lines`).
- `icons.rs`: `Icon::HaloLogo`, `HaloDesktop`, `HaloPhone`, `HaloWeb`.
- `app/message.rs`: `Message::Deck(halocord::deck::Asked)`; `app/mod.rs`: its arm, which
  calls `halocord::deck::asked`; `app/subscription.rs`: `halocord::deck::subscription`
  (the Stream Deck server, while its plugin is on).
- `keybinds.rs`: `toggled` is `pub(crate)`, for the deck's voice mode key.
- `account.rs`: `shown_muted` and `shown_deafened` are `pub(crate)`, for what the deck's
  keys draw.
- `vendor/iced_wgpu`: `glass.rs` and the glass attempt in `window/compositor.rs` (see
  its `README.yapfast.md`).
- Core `theme.rs`: the `MOCHACORD` built-in theme (`pub(crate)`); HaloCord's colour
  roles at the end of `theme!` (focus to `shimmer_low`), so every theme literal ends
  `..crate::halocord::themes::UNSET`; `BUILT_IN` has HaloCord's themes
  (`halocord/themes.rs`) and takes each entry through `hc::roles`, and `chosen`
  falls back to `BUILT_IN[0].theme`. The kit's `for_theme_colours!` names the
  roles too.

Core (`yapfast-core`):

- `lib.rs`: `pub mod halocord;`.
- `voice_recording.rs`: Voice messages' recorder (`Recorder`), HaloCord's own file;
  `lib.rs` declares it.
- `application/gifs.rs`: GIF transfer's import adds the file's GIFs to Favorites with
  `halocord::gif_transfer::merge`.
- `application/tests.rs`: the `mod halocord_*;` lines for the HaloCord core tests.
- `stream_worker.rs`: `current_pick`, and `screen_places` (each screen's id as the
  share list gives it, with its place on the desktop and whether it's the main one, from
  `EnumDisplayDevicesW`), for the Stream Deck's screen keys. `Cargo.toml`: the
  `Win32_Graphics_Gdi` feature for it.
- `application.rs`: plug-in point 1, two checks and two `after` calls; `Action::Republish`
  (draws a chat again from what is held, for Fake DMs and Message logger).
- `application/server.rs`: `server_member_count(place)`, how many members a Discord server
  has (Member count's tooltip reads it).
- `chat.rs`: `DiscordCommand::Republish`, the command that arm sends.
- `discord_text/open_channel.rs`: `message_logger` calls where a message is deleted or
  edited (skipped for a message only you see and for a listed channel or server),
  `fake_dms::merge` in `publish`, and `message_logger::mark` and `message_latency::note`
  (the message's nonce) in `render`.
- `application/members.rs`: `member_standing(place, user)`, whether a member owns the
  server and what it lets them do (the staff tag reads it), and `left_server(place, user)`,
  whether Discord said a member left (Dead members reads it).
- `volume.rs`: `most()` in place of `MAX` in `set` (`MAX`, or what the Volume booster's cap
  allows), and `from_slider` / `to_slider` carry on in a line past 200.
- `discord_voice.rs`: both `set_self` calls send `halocord::voice_state(muted, deafened)`.
- `discord_text/commands.rs`: plug-in point 3, `halocord::live` in `live`; the
  `Republish` command publishes the chat again.
- `discord_audio.rs`:
  - In `mix`, while `halocord::mono()` (Force mono), a person's voice goes through
    `halocord::add_mono` and the loop moves on (four lines). Stream and Matrix
    sound are left as they are.
  - `mod flat;`.
  - In `Hearing::tick`, `halocord::mic_guard::tick` and `halocord::stereo_guard::tick` look at
    everyone's frame and each person's volume is multiplied by both guards' `multiplier` (Mic
    spam guard and Stereo guard, own3; a few lines).
  - `Gate` takes its block size as a const generic (`Gate<const N: usize = BLOCK>`),
    so the flat microphone gates stereo blocks with the same gate.
  - `MicrophoneThread::start` calls `flat::run(request, denoiser)` in place of
    `request.run(denoiser)`, and `CaptureRequest::run` takes `&self`.
  - `GateMeter` calls `flat::measure(...)` in place of `measure(...)`.
  - The loops in `CaptureRequest::run` and `measure` also end on `flat::on()`, so
    the flat path takes over within a block.
  - `Processing::pair` and the flat microphone's `talking` send nothing only while a
    push-to-mute key is held. A fake mute or deafen changes the voice state Discord
    is told and nothing else: the microphone keeps sending and the account hears
    everyone.
  - The call's tiles come from the gateway's live voice states, as the channel list
    does, and this account's own tile shows `halocord::voice_state`, what others see.

Discord (`yapfast-discord`):

- `gateway.rs`: `voice_state` takes `self_stream` so Fake stream holds up Go Live without a live stream behind it.
- `lib.rs`: `pub mod halocord;`.
- `member_list.rs`: `presence` and the member list's rows call `halocord::note` with the
  presence (one line each).
- `service/tracker.rs`: `presence` calls `halocord::note` (one line). A members chunk's
  `not_found` ids go to `Names::not_found` (Dead members).
- `message.rs`: `Names` keeps `left`, those Discord said left a server (`forget_member`,
  `not_found`; `learn_member` takes them off), read by `left`.
- `service/session.rs`: a `halo: halocord::presence::Watch` field on `Session`
  (made beside `away_changes`), a select arm that waits on `halo.due()` and sends
  the presence again, `halo.apply(&mut presence)` after `own_activity::merge` in
  `show_presence`, and `halocord::presence::identify` after the merge before the
  gateway connects (Custom RPC, Animated status). `Request::Join` says `self_deaf` as
  the yapfast-discord copy of that flag, so a call is joined showing Fake deafen from its first
  voice state.
- `api.rs`: `external_assets`, the call that gives an outside picture's `mp:`
  key (Custom RPC).
- `members.rs` (`yapfast-iced`): `member_row` draws a member's name through
  `halocord::disguised` (Disguise); `message/mod.rs` does the same for a message's author and
  `sidebar/dms.rs` for a DM's name (`halocord::dm_disguised`).
- `profile/body.rs` (`yapfast-iced`): `connections` adds `halocord::fake_connections` after
  a profile's own, when it is yours (Fake connections).
- `yapfast-discord/src/client.rs`: `properties` takes its `os` and `browser` from
  `halocord::platform` (Platform emulator), Yapfast's own while none is chosen.
- `ready.rs`: `server` notes whether invites are paused with `halocord::note_invites`
  (Show hidden things; one line).
- `activity.rs`: `subline` names the song with `halocord::song_name` in place of the app's
  name while Show song name is on (one line).

Calls (`yapfast-discord`):

- `voice.rs`: the microphone bit rate as a setting (`set_microphone_bitrate`,
  `microphone_bitrate`, 128 kbit/s unless changed, clamped to what Opus sends),
  and `Microphone` keeps interleaved stereo (`push` writes mono to both channels,
  `push_stereo` writes a pair as it came).
- `call_connection.rs`: the encoder reads the bit rate and changes it mid-call;
  `take_frame` takes interleaved stereo as it is.
- `opus.rs`: a test that the bit rate changes within what Opus takes.

## Features Yapfast asked for

Each is a small change on `david/halocord`, with a window test in
`tests/halocord_features.rs`.

- yapfast#285, Alt+Shift+Down or Up goes to the next channel with unread messages:
  `AppState::next_unread` in the core, `switcher::Event::NextUnread`, and the key in
  `app/subscription.rs`. Muted channels count only when they ping.
- yapfast#258, pings in the quick switcher: upstream's Mentions section
  (`switcher_mentions`) now lists them, so HaloCord's own reorder was dropped.
- yapfast#117 and #65, a Go Live key: `keybinds::Action::ToggleGoLive` opens Go Live in
  a call and stops a live stream (`keybinds.rs` `toggled`). Mute and deafen keys
  were there already.

## Fixes to Yapfast's own bugs

Each fix is one commit on `david/halocord`, with a window test in
`tests/halocord_fixes.rs` named for the issue. On a rebase, drop a fix once
Yapfast's own fix for it lands (its test still passes without ours).

- yapfast#287, the view doesn't follow a new message from just past the last one:
  `timeline/mod.rs` `NEAR_END` and `near_end`, used in place of `<= 2.0` in
  `sync.rs` (`timeline_scrolled`), `edit.rs` and `timeline/scroll.rs`
  (`scroll_to_row`); `sync.rs` goes to the end as messages change while
  `at_end` and `from_end > 0.5`.
- yapfast#286, a message in the DM being read makes the server bar jump:
  upstream's `rail.rs` `read_now` leaves it off the rail now; HaloCord's own
  hook in `sync.rs` was dropped.
- yapfast#263, text under the hover bar can't be selected:
  `message/hover_bar.rs` `hover_bar` gives no bar while a drag selects
  (unless its menu or picker is open).
- Yapfast's own test, not the app: `tests/timeline.rs`
  `the_history_edge_offers_earlier_messages_then_shows_them_loading` took an
  hour off a preview message's time of 0 and overflowed; it saturates now.
- The GitHub check installs the newest LLVM (`.github/workflows/halocord.yml`):
  the runner's own clang-cl is older than its Visual Studio's C++ library.
- A row of choices too narrow for its options' words (the Stereo loader's five bit
  rates in the Plugins page's 360 px, Messages' date formats, each about 2 px short)
  ran its options into one another:
  `yapfast-iced-kit/src/controls.rs` `choices_within` measures each option's words
  (`choice_words`) and, when they don't all fit, lays them out on as few even lines
  as hold them (`choice_lines`); a row that fits is drawn as before. It lays out
  from `widest`, so a page narrower than that still squeezes it. Test:
  `segmented_rows_wrap_only_when_they_dont_fit`.
- Checked, nothing to change: yapfast#257 (code blocks drawn wrong) came from
  the old Slint window; the iced window draws them right, and the ignored test
  `code_block_picture` in `tests/halocord_fixes.rs` saves a picture to check.

## Tests

- Window `tests/halocord_fixes.rs`: one test per fix to a Yapfast bug (above).
- Core `halocord::tests`: points 1 to 5 through a test plugin (each test thread
  has its own plugged list, so they don't meet).
- Core `halocord::staff::tests`: ranks, tags and options. `halocord::tests` also
  covers the fake voice state.
- Window `tests/settings.rs`: the plugins page, fake switches, the user area's dock.
- Window `tests/halocord_buttons.rs`: the button plugins (restart, read all and where it
  sits, close all DMs, the counter, the member count).
- Window `tests/halocord_rail.rs`: Server list indicators' counts and Server sidebar's
  column, and the folders it closes.
- Window `tests/halocord_follow.rs`: Follow majority, followed once most have moved and
  not for one who moves alone.
- Window `tests/halocord_users.rs`: the people plugins (their rows, joining a followed
  person's voice channel, asking about each picked friend and a no ending the run); core
  `halocord::{last_active,watch_user,relationship_notifier,bulk_friend_remove}::tests`.
- Window `halocord::tests`: point 5's rows, point 6's kinds, the stereo loader's
  saved values, and `every_hook_is_in_the_docs`, which fails when a Yapfast file
  calls into HaloCord or MochaCord and this page doesn't name it.
- Core `halocord::fake_dms::tests` and `halocord::message_logger::tests`: sorting,
  saving, time words, the send path, kept deletes, edit order, the ignore switches,
  the ignore lists and the cap.
- Window `tests/halocord_messages.rs`: Fake DMs and Message logger in a chat, their
  menu rows, and ignored tests that draw them into `audit/hc17/messages/`.
- Window `tests/halocord_menu_pictures.rs`: ignored tests that draw each right-click
  plugin's row into `audit/plugins/menus-<plugin>.png`.

## Candidates to offer upstream

- The microphone bit rate setting and stereo `Microphone` in `yapfast-discord`.
- The const-generic `Gate`.
- Push to talk's say for a block (copied into `flat.rs` from `Processing::pair`).
- The plug-in points, as a plugin layer for Yapfast.
