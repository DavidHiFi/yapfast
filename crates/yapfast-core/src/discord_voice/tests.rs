use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[test]
fn a_failed_join_shows_the_step_that_failed() {
    let failed =
        anyhow::anyhow!("the voice server didn't answer address discovery, asked 5 times over 5 s");
    assert_eq!(
        join_failed("1", Step::Connecting, failed).to_string(),
        "Couldn't connect to Discord voice: the voice server didn't answer address discovery, \
         asked 5 times over 5 s."
    );
    // The gateway's errors are sentences of their own.
    let failed = anyhow::anyhow!("Discord disconnected while joining voice.");
    assert_eq!(
        join_failed(PRIVATE, Step::Asking, failed).to_string(),
        "Discord disconnected while joining voice."
    );
}

/// Held by each test that joins a call in the fake Discord, so one runs at
/// a time: they join as the same account, which sees another's join as
/// joining elsewhere and ends its call, and the fake's voice controls are
/// for every call.
static CALLS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Posts to one of the fake Discord's controls.
async fn control(path: &str) -> String {
    let server = yapfast_discord::client::test_server().unwrap();
    let address = server.trim_start_matches("http://").trim_end_matches('/');
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    stream
        .write_all(
            format!(
                "POST {path} HTTP/1.1\r\nHost: {address}\r\n\
                 Content-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .as_bytes(),
        )
        .await
        .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs testing/fake_discord.ts and YAPFAST_DISCORD_TEST_SERVER"]
async fn a_call_that_cant_connect_says_why() {
    assert!(
        yapfast_discord::client::test_server().is_some(),
        "set YAPFAST_DISCORD_TEST_SERVER to the fake Discord"
    );
    let _alone = CALLS.lock().await;
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let discord = Discord::start(yapfast_discord::token::load().unwrap()).unwrap();
    let mut online = discord.snapshots();
    tokio::time::timeout(
        Duration::from_secs(10),
        online.wait_for(|snapshot| snapshot.status == Status::Online),
    )
    .await
    .expect("the fake Discord answers")
    .unwrap();
    assert!(
        control("/_control/voice-discovery?off")
            .await
            .contains("ignored")
    );
    let (_commands, mut received) = mpsc::unbounded_channel();
    let (snapshots, _states) = watch::channel(State::default());
    let mut state = State::default();
    let result = tokio::time::timeout(
        Duration::from_secs(20),
        call(
            &discord,
            "1400000000000000100",
            "1400000000000000103",
            &mut state,
            &mut received,
            &snapshots,
            None,
        ),
    )
    .await;
    control("/_control/voice-discovery").await;
    // What the voice worker puts in the state the UI shows.
    let error = result.expect("the call gave up").unwrap_err().to_string();
    assert!(
        error.starts_with(
            "Couldn't connect to Discord voice: the voice server didn't answer address discovery"
        ),
        "{error}"
    );
}

/// Discord's client keeps the user's own mute apart from deafening:
/// undeafening gives the microphone back to one who wasn't muted, leaves
/// one who was, and a call joined deafened and unmuted starts talking once
/// it hears.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs testing/fake_discord.ts and YAPFAST_DISCORD_TEST_SERVER"]
async fn undeafening_leaves_the_mute_as_it_was() {
    assert!(
        yapfast_discord::client::test_server().is_some(),
        "set YAPFAST_DISCORD_TEST_SERVER to the fake Discord"
    );
    let _alone = CALLS.lock().await;
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let discord = Discord::start(yapfast_discord::token::load().unwrap()).unwrap();
    let mut online = discord.snapshots();
    tokio::time::timeout(
        Duration::from_secs(10),
        online.wait_for(|snapshot| snapshot.status == Status::Online),
    )
    .await
    .expect("the fake Discord answers")
    .unwrap();
    let (commands, mut received) = mpsc::unbounded_channel();
    let (snapshots, mut states) = watch::channel(State::default());
    let mut state = State::default();
    let call = call(
        &discord,
        "1400000000000000100",
        "1400000000000000103",
        &mut state,
        &mut received,
        &snapshots,
        None,
    );
    let steps = async {
        tokio::time::timeout(
            Duration::from_secs(20),
            states.wait_for(|state| state.phase == Phase::Connected),
        )
        .await
        .expect("the call connects")
        .unwrap();
        // Each step's command, and the call after it: muted, deafened.
        // Every one differs from the one before, so none passes unanswered.
        for (step, (command, after)) in [
            (Command::Mute(false), (false, false)),
            (Command::Deafen(true), (true, true)),
            (Command::Deafen(false), (false, false)),
            (Command::Mute(true), (true, false)),
            (Command::Deafen(true), (true, true)),
            (Command::Deafen(false), (true, false)),
            (Command::DeafenUnmuted, (true, true)),
            (Command::Deafen(false), (false, false)),
            // Unmuting while deafened undeafens.
            (Command::Deafen(true), (true, true)),
            (Command::Mute(false), (false, false)),
        ]
        .into_iter()
        .enumerate()
        {
            commands.send(command).unwrap();
            let reached = tokio::time::timeout(
                Duration::from_secs(5),
                states.wait_for(|state| (state.muted, state.deafened) == after),
            )
            .await
            .is_ok();
            let now = states.borrow().clone();
            assert!(
                reached,
                "step {step}: muted {}, deafened {}, error {:?}",
                now.muted, now.deafened, now.error
            );
        }
        commands.send(Command::Leave).unwrap();
    };
    tokio::pin!(call);
    tokio::select! {
        ended = &mut call => panic!("the call ended: {ended:?}"),
        () = steps => {}
    }
    call.await.unwrap();
}

fn member(id: &str) -> yapfast_discord::service::VoiceMember {
    yapfast_discord::service::VoiceMember {
        user_id: id.into(),
        name: format!("Person {id}"),
        avatar: String::new(),
        muted: false,
        deafened: false,
        server_muted: false,
        speaking_blocked: false,
        server_deafened: false,
        streaming: false,
        video: false,
        elsewhere: false,
        style: None,
        tag: None,
    }
}

fn tiles_of(snapshot: &Snapshot, state: &State) -> Vec<Participant> {
    discord_participants(
        snapshot,
        "10",
        "1",
        state,
        &[],
        &[],
        &|_| (Some("Discord user".into()), String::new()),
        true,
        None,
        &Cameras::start(None),
    )
}

/// The tiles are the gateway's live voice states, the list the channel row
/// shows: someone who left is gone, and the voice server's roster, which can
/// keep naming them, adds no one.
#[test]
fn someone_who_left_has_no_tile() {
    let mut snapshot = Snapshot::default();
    snapshot
        .voice
        .insert("10".into(), vec![member("1"), member("3"), member("7")]);
    let state = State::default();
    let ids = |tiles: &[Participant]| -> Vec<String> {
        tiles.iter().map(|tile| tile.id.clone()).collect()
    };
    assert_eq!(ids(&tiles_of(&snapshot, &state)), ["1", "3", "7"]);
    // 7 leaves: the gateway's list drops them, and so do the tiles.
    snapshot
        .voice
        .get_mut("10")
        .unwrap()
        .retain(|m| m.user_id != "7");
    assert_eq!(ids(&tiles_of(&snapshot, &state)), ["1", "3"]);
    snapshot.voice.remove("10");
    assert!(tiles_of(&snapshot, &state).is_empty());
}

#[test]
fn missing_voice_users_show_until_gateway_reports_they_left() {
    let mut snapshot = Snapshot::default();
    let mut seen = HashSet::new();
    let present = [7, 9];
    let speaking = [7];
    let fallback = unlisted_call_users(&snapshot, "10", &present, &speaking, &mut seen);
    let tiles = discord_participants(
        &snapshot,
        "10",
        "1",
        &State::default(),
        &speaking,
        &fallback,
        &|_| (Some("Guest".into()), String::new()),
        false,
        None,
        &Cameras::start(None),
    );
    assert_eq!(tiles.len(), 2);
    assert_eq!(tiles[0].person, "7");
    assert!(tiles[0].speaking);
    assert_eq!(tiles[1].person, "9");
    assert!(!tiles[1].speaking);

    snapshot.voice.insert("10".into(), vec![member("7")]);
    assert_eq!(
        unlisted_call_users(&snapshot, "10", &present, &speaking, &mut seen),
        [9],
    );
    snapshot.voice.remove("10");
    assert_eq!(
        unlisted_call_users(&snapshot, "10", &present, &speaking, &mut seen),
        [9],
    );
}

/// Someone the voice server says joined this call shows, with a tile to mute
/// them by, though the gateway still has them in the channel they came
/// from; they go when the voice server says they left.
#[test]
fn someone_the_gateway_still_places_elsewhere_shows_here() {
    let mut snapshot = Snapshot::default();
    snapshot.voice.insert("20".into(), vec![member("7")]);
    let mut seen = HashSet::new();
    let fallback = unlisted_call_users(&snapshot, "10", &[7], &[], &mut seen);
    assert_eq!(fallback, [7]);
    let tiles = discord_participants(
        &snapshot,
        "10",
        "1",
        &State::default(),
        &[],
        &fallback,
        &|_| (Some("Guest".into()), String::new()),
        false,
        None,
        &Cameras::start(None),
    );
    assert_eq!(tiles.len(), 1);
    assert_eq!(tiles[0].person, "7");
    assert!(tiles[0].connected);
    assert!(unlisted_call_users(&snapshot, "10", &[], &[], &mut seen).is_empty());
}

/// This account's own tile says what everyone else sees, a fake deafen
/// included, while the real mute and deafen stay as they are.
#[test]
fn the_own_tile_shows_a_fake_deafen_and_the_others_their_own_flags() {
    let _alone = crate::halocord::FAKE_VOICE_TESTS
        .lock()
        .unwrap_or_else(|held| held.into_inner());
    let mut snapshot = Snapshot::default();
    let mut deaf = member("3");
    deaf.deafened = true;
    deaf.muted = true;
    snapshot
        .voice
        .insert("10".into(), vec![member("1"), deaf, member("7")]);
    let state = State {
        muted: false,
        ..State::default()
    };

    crate::halocord::set_fake_voice(false, true);
    let tiles = tiles_of(&snapshot, &state);
    crate::halocord::set_fake_voice(true, false);
    let muted_tiles = tiles_of(&snapshot, &state);
    crate::halocord::set_fake_voice(false, false);
    let plain = tiles_of(&snapshot, &state);

    assert!(
        tiles[0].local && tiles[0].deafened && tiles[0].muted,
        "fake deafen"
    );
    assert!(
        !state.deafened && !state.muted,
        "the real state is as it was"
    );
    assert!(
        muted_tiles[0].muted && !muted_tiles[0].deafened,
        "fake mute"
    );
    assert!(!plain[0].muted && !plain[0].deafened, "neither");
    let other = |tiles: &[Participant]| tiles.iter().find(|t| t.id == "3").unwrap().clone();
    assert!(other(&tiles).deafened && other(&tiles).muted, "theirs");
    assert!(!tiles.iter().find(|t| t.id == "7").unwrap().deafened);
}

/// One call in `guild`'s `channel` until it connects, then left; the next
/// call starts straight after, as switching calls leaves one and joins the
/// next.
async fn join_then_leave(discord: &Discord, guild: &str, channel: &str, what: &str) {
    let (commands, mut received) = mpsc::unbounded_channel();
    let (snapshots, mut states) = watch::channel(State::default());
    let mut state = State::default();
    let call = call(
        discord,
        guild,
        channel,
        &mut state,
        &mut received,
        &snapshots,
        None,
    );
    let steps = async {
        let reached = tokio::time::timeout(
            Duration::from_secs(20),
            states.wait_for(|state| state.phase == Phase::Connected),
        )
        .await
        .is_ok();
        let now = states.borrow().clone();
        assert!(reached, "{what}: the call didn't connect: {:?}", now.error);
        commands.send(Command::Leave).unwrap();
    };
    tokio::pin!(call);
    tokio::select! {
        ended = &mut call => panic!("{what}: the call ended: {ended:?}"),
        () = steps => {}
    }
    call.await.unwrap();
}

/// Switching calls: from a server's voice channel to another of its
/// channels, to a DM's call, back, and again after the gateway resumes; each
/// next call connects.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs testing/fake_discord.ts and YAPFAST_DISCORD_TEST_SERVER"]
async fn switching_calls_joins_each_next_one() {
    assert!(
        yapfast_discord::client::test_server().is_some(),
        "set YAPFAST_DISCORD_TEST_SERVER to the fake Discord"
    );
    let _alone = CALLS.lock().await;
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let discord = Discord::start(yapfast_discord::token::load().unwrap()).unwrap();
    let mut online = discord.snapshots();
    tokio::time::timeout(
        Duration::from_secs(10),
        online.wait_for(|snapshot| snapshot.status == Status::Online),
    )
    .await
    .expect("the fake Discord answers")
    .unwrap();
    const GUILD: &str = "1400000000000000100";
    const LOUNGE: &str = "1400000000000000103";
    const ALICES_ROOM: &str = "1400000000000000105";
    const DM_BOB: &str = "1400000000000000120";
    join_then_leave(&discord, GUILD, LOUNGE, "the Lounge").await;
    join_then_leave(
        &discord,
        GUILD,
        ALICES_ROOM,
        "another channel of the server",
    )
    .await;
    join_then_leave(&discord, PRIVATE, DM_BOB, "Bob's DM call").await;
    join_then_leave(&discord, GUILD, LOUNGE, "back to the Lounge").await;
    // Discord asks the gateway to reconnect (op 7): it resumes its session
    // (op 6), and the next joins go through the resumed connection.
    // How often the fake saw clients identify and resume.
    let sessions = || async {
        let answer = control("/_control/sessions").await;
        let body = answer.split("\r\n\r\n").nth(1).unwrap_or_default();
        let counts = serde_json::from_str::<serde_json::Value>(body).unwrap();
        (
            counts["identifies"].as_u64().unwrap(),
            counts["resumes"].as_u64().unwrap(),
        )
    };
    let (identifies_before, resumes_before) = sessions().await;
    assert!(
        control("/_control/gateway-reconnect")
            .await
            .contains("reconnect")
    );
    // The client resumes at once; a try that fails waits 2–3 s, then 4–5 s,
    // before the next, so a resume that needs retries goes past a few
    // seconds. The test waits for the resume itself, up to a deadline that
    // holds the client's whole schedule, and stops as soon as this client's
    // session ends instead of resuming.
    let resumed = async {
        while sessions().await.1 == resumes_before {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let ended = online.wait_for(|snapshot| snapshot.status != Status::Online);
    let outcome = tokio::time::timeout(Duration::from_secs(120), async {
        tokio::select! {
            () = resumed => None,
            ended = ended => Some(ended.map(|snapshot| snapshot.status.clone())),
        }
    })
    .await;
    let failure = match outcome {
        Ok(None) => None,
        Ok(Some(Ok(status))) => Some(format!("the session ended instead: {status:?}")),
        Ok(Some(Err(_))) => Some("the client stopped".to_owned()),
        Err(_) => Some("no resume within 120 s".to_owned()),
    };
    let (identifies, resumes) = sessions().await;
    assert!(
        failure.is_none(),
        "the gateway resumed: {}; the fake's resumes went {resumes_before} -> {resumes}, \
         identifies {identifies_before} -> {identifies}",
        failure.unwrap_or_default()
    );
    join_then_leave(&discord, GUILD, LOUNGE, "the Lounge after a resume").await;
    join_then_leave(&discord, PRIVATE, DM_BOB, "Bob's DM call after a resume").await;
}

/// What everyone in `channel` sees of this account's camera and Go Live:
/// (camera, live), or nothing while it isn't there.
fn others_see(snapshot: &Snapshot, channel: &str) -> Option<(bool, bool)> {
    let me = snapshot.user_id.as_deref()?;
    snapshot
        .voice
        .get(channel)?
        .iter()
        .find(|person| person.user_id == me && !person.elsewhere)
        .map(|person| (person.video, person.streaming))
}

/// Waits until everyone in `channel` sees this account's camera and Go
/// Live as `shown`.
async fn until_others_see(discord: &Discord, channel: &str, shown: (bool, bool), what: &str) {
    let mut snapshots = discord.snapshots();
    let reached = tokio::time::timeout(
        Duration::from_secs(10),
        snapshots.wait_for(|snapshot| others_see(snapshot, channel) == Some(shown)),
    )
    .await
    .is_ok();
    let now = others_see(&snapshots.borrow(), channel);
    assert!(
        reached,
        "{what}: others should see (camera, live) as {shown:?}; they see {now:?}"
    );
}

/// Cameras the fake Discord heard calls announce with voice opcode 12, and
/// how many times calls said theirs ended.
async fn call_cameras() -> (usize, u64) {
    let answer = control("/_control/call-video").await;
    let body = answer.split("\r\n\r\n").nth(1).unwrap_or_default();
    let video = serde_json::from_str::<serde_json::Value>(body).unwrap();
    let cameras = video["cameras"].as_array().cloned().unwrap_or_default();
    let stops = cameras
        .iter()
        .map(|camera| camera["stops"].as_u64().unwrap_or(0))
        .sum();
    (cameras.len(), stops)
}

/// Waits until the fake Discord's cameras pass `seen`.
async fn until_cameras(seen: impl Fn((usize, u64)) -> bool, what: &str) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    let mut now = call_cameras().await;
    while !seen(now) && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(100)).await;
        now = call_cameras().await;
    }
    assert!(seen(now), "{what}: announced cameras and ends {now:?}");
}

/// Turns HaloCord's fakes off when the test that set them ends.
struct FakesOff;

impl Drop for FakesOff {
    fn drop(&mut self) {
        crate::halocord::set_fake_media(false, false);
    }
}

/// HaloCord's Fake camera and Fake stream show to everyone in the call:
/// the voice state Discord sends them says the camera is on and the account
/// is live, from a join with both already on, as each is turned off and on
/// again, and after a move to another channel on another voice server. The
/// fake camera is announced on the voice connection, and its end too.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs testing/fake_discord.ts and YAPFAST_DISCORD_TEST_SERVER"]
#[allow(
    clippy::await_holding_lock,
    reason = "the lock keeps the fakes' switches this test's for its whole run"
)]
async fn the_fake_camera_and_stream_show_to_everyone() {
    assert!(
        yapfast_discord::client::test_server().is_some(),
        "set YAPFAST_DISCORD_TEST_SERVER to the fake Discord"
    );
    let _alone = CALLS.lock().await;
    let _fakes = crate::halocord::FAKE_VOICE_TESTS
        .lock()
        .unwrap_or_else(|held| held.into_inner());
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let discord = Discord::start(yapfast_discord::token::load().unwrap()).unwrap();
    let mut online = discord.snapshots();
    tokio::time::timeout(
        Duration::from_secs(10),
        online.wait_for(|snapshot| snapshot.status == Status::Online),
    )
    .await
    .expect("the fake Discord answers")
    .unwrap();
    const GUILD: &str = "1400000000000000100";
    const LOUNGE: &str = "1400000000000000103";
    const ALICES_ROOM: &str = "1400000000000000105";
    let (cameras, stops) = call_cameras().await;
    let _off = FakesOff;
    crate::halocord::set_fake_media(true, true);
    let (commands, mut received) = mpsc::unbounded_channel();
    let (snapshots, mut states) = watch::channel(State::default());
    let mut state = State::default();
    let call = call(
        &discord,
        GUILD,
        LOUNGE,
        &mut state,
        &mut received,
        &snapshots,
        None,
    );
    let steps = async {
        tokio::time::timeout(
            Duration::from_secs(20),
            states.wait_for(|state| state.phase == Phase::Connected),
        )
        .await
        .expect("the call connects")
        .unwrap();
        until_others_see(&discord, LOUNGE, (true, true), "joined with both on").await;
        until_cameras(|(now, _)| now > cameras, "the fake camera announced").await;
        crate::halocord::set_fake_media(false, true);
        until_others_see(&discord, LOUNGE, (false, true), "Fake camera off").await;
        until_cameras(|(_, now)| now > stops, "the fake camera's end announced").await;
        crate::halocord::set_fake_media(false, false);
        until_others_see(&discord, LOUNGE, (false, false), "Fake stream off").await;
        crate::halocord::set_fake_media(true, true);
        until_others_see(&discord, LOUNGE, (true, true), "both on again").await;
        // Moved to another channel on another voice server, as a member who
        // drags this account there does: the fakes follow.
        assert!(
            control(&format!("/_control/voice-move?channel={ALICES_ROOM}"))
                .await
                .contains("moved")
        );
        until_others_see(&discord, ALICES_ROOM, (true, true), "moved to Alice's room").await;
        commands.send(Command::Leave).unwrap();
    };
    tokio::pin!(call);
    tokio::select! {
        ended = &mut call => panic!("the call ended: {ended:?}"),
        () = steps => {}
    }
    call.await.unwrap();
}
