//! HaloCord's Fake camera and Fake stream in a Discord call. They take the
//! steps the real camera and Go Live take, with nothing filmed or shared:
//! the camera is announced on the voice connection (voice opcode 12) and in
//! the voice state (`self_video`), and the stream is started on the gateway
//! (opcode 18, then unpaused with opcode 22) and ended with opcode 19, as
//! TestCord's Fake Voice States plugin does. Discord sets `self_stream`, and
//! the LIVE badge with it, only for a stream it started.

use yapfast_discord::{call_video::CameraSender, service::Discord, voice::Call};

use super::Starting;
use crate::{camera, voice::State};

/// The fakes in one call: the plan, and what its steps hold.
#[derive(Default)]
pub(super) struct FakeMedia {
    pub plan: Fakes,
    /// The fake camera, announced while it's held, never sent a frame.
    camera: Option<CameraSender>,
    /// Asking Discord to start the fake stream; its answer goes unused but
    /// for a refusal.
    pub starting: Starting,
}

impl FakeMedia {
    /// Takes the plan's steps in the call in `guild`'s `channel`.
    pub fn take(
        &mut self,
        steps: Vec<Step>,
        discord: &Discord,
        guild: &str,
        channel: &str,
        state: &State,
        call: &mut Call,
    ) {
        for step in steps {
            tracing::debug!(?step, "HaloCord fake camera or stream");
            match step {
                Step::Film => {
                    self.camera = Some(call.film(camera::WIDTH, camera::HEIGHT, camera::FPS));
                }
                Step::StopFilming { clear } => {
                    self.camera = None;
                    if clear {
                        call.stop_filming();
                    }
                }
                Step::GoLive => {
                    let (discord, guild, channel) =
                        (discord.clone(), guild.to_owned(), channel.to_owned());
                    self.starting =
                        Some(Box::pin(
                            async move { discord.go_live(&guild, &channel).await },
                        ));
                }
                Step::EndStream(key) => {
                    self.starting = None;
                    discord.end_stream(&key);
                }
                Step::SendState => super::send_self(discord, guild, channel, state),
            }
        }
    }
}

/// What the call does next for the fakes to show as wanted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Step {
    /// Announces a camera on the voice connection, with no frames behind it.
    Film,
    /// Stops announcing it; `clear` tells the voice connection the camera is
    /// off, which a real camera that took over keeps from happening.
    StopFilming { clear: bool },
    /// Asks Discord to start this account's stream in the channel it's in.
    GoLive,
    /// Ends the fake stream with this key.
    EndStream(String),
    /// Sends this account's voice state again, with the fake flags.
    SendState,
}

/// How things stand in the call, for [`Fakes::plan`].
#[derive(Debug, Clone, Copy)]
pub(super) struct Now<'a> {
    /// Fake camera is on.
    pub camera: bool,
    /// Fake stream is on.
    pub stream: bool,
    /// Fake mute or fake deafen is on.
    pub voice: bool,
    /// The real camera films.
    pub filming: bool,
    /// The real Go Live shares the screen.
    pub sharing: bool,
    /// This account's stream key in the channel it's in, which a move to
    /// another channel changes.
    pub key: &'a str,
    /// Which voice connection the call is on: one more after each
    /// reconnect to another voice server.
    pub link: u32,
}

/// What the fakes hold up in one call.
#[derive(Debug, Default)]
pub(super) struct Fakes {
    /// The fake camera is announced.
    filming: bool,
    /// The fake stream's key, from asking Discord until it ends.
    stream: Option<String>,
    /// Discord refused or ended the fake stream here, on this connection;
    /// not asked again until Fake stream is turned on again, the call moves,
    /// or the voice connection is a new one.
    refused: Option<(String, u32)>,
    /// Fake stream was on at the last plan, so a fresh turn-on tries again.
    streaming_wanted: bool,
    /// Where the voice state was last sent from: key and link.
    state_for: Option<(String, u32)>,
    link: u32,
}

impl Fakes {
    /// The steps that bring the call to `now`: run after each thing the
    /// call does. Each step happens once; the next plan knows it did.
    pub fn plan(&mut self, now: Now<'_>) -> Vec<Step> {
        let mut steps = Vec::new();
        self.link = now.link;
        // The real camera takes the voice connection's camera over.
        let camera = now.camera && !now.filming;
        if camera != self.filming {
            self.filming = camera;
            steps.push(if camera {
                Step::Film
            } else {
                Step::StopFilming {
                    clear: !now.filming,
                }
            });
        }
        if now.stream && !self.streaming_wanted {
            self.refused = None;
        }
        self.streaming_wanted = now.stream;
        let refused = self
            .refused
            .as_ref()
            .is_some_and(|(key, link)| key == now.key && *link == now.link);
        // A real share takes the same key: the fake one ends first.
        let stream = now.stream && !now.sharing && !refused;
        if let Some(key) = self
            .stream
            .take_if(|key| !stream || key.as_str() != now.key)
        {
            steps.push(Step::EndStream(key));
        }
        if stream && self.stream.is_none() {
            self.stream = Some(now.key.to_owned());
            steps.push(Step::GoLive);
        }
        // Joined, moved or reconnected: Discord hears the fakes from here.
        let here = (now.key.to_owned(), now.link);
        if self.state_for.as_ref() != Some(&here) {
            if now.camera || now.stream || now.voice {
                steps.push(Step::SendState);
            }
            self.state_for = Some(here);
        }
        steps
    }

    /// Discord ended a stream. The fake one, ended by Discord rather than by
    /// this client, isn't asked for again on this connection. Ending it here
    /// already forgot it, and its echo can come after a new one started.
    pub fn ended(&mut self, key: &str, reason: Option<&str>) -> bool {
        if self.stream.as_deref() != Some(key) || reason == Some("user_requested") {
            return false;
        }
        self.refused(key);
        true
    }

    /// Discord didn't start the fake stream.
    pub fn failed(&mut self) {
        if let Some(key) = self.stream.clone() {
            self.refused(&key);
        }
    }

    fn refused(&mut self, key: &str) {
        self.stream = None;
        self.refused = Some((key.to_owned(), self.link));
    }

    /// What leaving the call ends.
    pub fn leave(&mut self) -> Vec<Step> {
        let mut steps = Vec::new();
        if std::mem::take(&mut self.filming) {
            steps.push(Step::StopFilming { clear: true });
        }
        if let Some(key) = self.stream.take() {
            steps.push(Step::EndStream(key));
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::{Fakes, Now, Step};

    const LOUNGE: &str = "guild:10:20:1";
    const ROOM: &str = "guild:10:21:1";

    fn now() -> Now<'static> {
        Now {
            camera: false,
            stream: false,
            voice: false,
            filming: false,
            sharing: false,
            key: LOUNGE,
            link: 0,
        }
    }

    #[test]
    fn nothing_fake_sends_nothing() {
        let mut fakes = Fakes::default();
        assert!(fakes.plan(now()).is_empty());
        assert!(fakes.plan(now()).is_empty());
        assert!(fakes.leave().is_empty());
    }

    #[test]
    fn turning_fake_camera_on_and_off_announces_and_clears_it() {
        let mut fakes = Fakes::default();
        fakes.plan(now());
        let on = Now {
            camera: true,
            ..now()
        };
        assert_eq!(fakes.plan(on), [Step::Film]);
        assert!(fakes.plan(on).is_empty(), "once");
        assert_eq!(fakes.plan(now()), [Step::StopFilming { clear: true }]);
        assert!(fakes.plan(now()).is_empty());
    }

    #[test]
    fn turning_fake_stream_on_and_off_starts_and_ends_it() {
        let mut fakes = Fakes::default();
        fakes.plan(now());
        let on = Now {
            stream: true,
            ..now()
        };
        assert_eq!(fakes.plan(on), [Step::GoLive]);
        assert!(fakes.plan(on).is_empty(), "once");
        assert_eq!(fakes.plan(now()), [Step::EndStream(LOUNGE.into())]);
        assert!(fakes.plan(now()).is_empty());
    }

    #[test]
    fn joining_with_the_fakes_on_starts_them_and_sends_the_voice_state() {
        let mut fakes = Fakes::default();
        let on = Now {
            camera: true,
            stream: true,
            ..now()
        };
        assert_eq!(fakes.plan(on), [Step::Film, Step::GoLive, Step::SendState]);
        assert!(fakes.plan(on).is_empty());
        // Fake mute alone, at join, sends the voice state too.
        let mut muted = Fakes::default();
        let fake_mute = Now {
            voice: true,
            ..now()
        };
        assert_eq!(muted.plan(fake_mute), [Step::SendState]);
    }

    #[test]
    fn a_reconnect_sends_the_voice_state_again_and_keeps_the_fakes() {
        let mut fakes = Fakes::default();
        let on = Now {
            camera: true,
            stream: true,
            ..now()
        };
        fakes.plan(on);
        // The voice connection re-announces the camera by itself.
        let again = Now { link: 1, ..on };
        assert_eq!(fakes.plan(again), [Step::SendState]);
        assert!(fakes.plan(again).is_empty());
    }

    #[test]
    fn moving_channel_ends_the_stream_there_and_starts_one_here() {
        let mut fakes = Fakes::default();
        let on = Now {
            camera: true,
            stream: true,
            ..now()
        };
        fakes.plan(on);
        let moved = Now { key: ROOM, ..on };
        assert_eq!(
            fakes.plan(moved),
            [
                Step::EndStream(LOUNGE.into()),
                Step::GoLive,
                Step::SendState
            ]
        );
        assert_eq!(
            fakes.leave(),
            [
                Step::StopFilming { clear: true },
                Step::EndStream(ROOM.into())
            ]
        );
        assert!(fakes.leave().is_empty(), "once");
    }

    #[test]
    fn leaving_ends_the_fakes() {
        let mut fakes = Fakes::default();
        fakes.plan(Now {
            camera: true,
            stream: true,
            ..now()
        });
        assert_eq!(
            fakes.leave(),
            [
                Step::StopFilming { clear: true },
                Step::EndStream(LOUNGE.into())
            ]
        );
    }

    #[test]
    fn the_real_camera_and_share_take_over_and_hand_back() {
        let mut fakes = Fakes::default();
        let on = Now {
            camera: true,
            stream: true,
            ..now()
        };
        fakes.plan(on);
        let real = Now {
            filming: true,
            sharing: true,
            ..on
        };
        // The real camera's announcement replaced the fake one: not cleared.
        assert_eq!(
            fakes.plan(real),
            [
                Step::StopFilming { clear: false },
                Step::EndStream(LOUNGE.into())
            ]
        );
        assert!(fakes.plan(real).is_empty());
        assert_eq!(fakes.plan(on), [Step::Film, Step::GoLive]);
    }

    #[test]
    fn a_stream_discord_ended_isnt_asked_for_again_until_turned_on_again() {
        let mut fakes = Fakes::default();
        let on = Now {
            stream: true,
            ..now()
        };
        fakes.plan(on);
        // The echo of ending it here, or of another key, is no refusal.
        assert!(!fakes.ended(LOUNGE, Some("user_requested")));
        assert!(!fakes.ended(ROOM, None));
        assert!(fakes.ended(LOUNGE, Some("unauthorized")));
        assert!(fakes.plan(on).is_empty(), "no loop");
        // Turned off and on again, it's asked again.
        assert!(fakes.plan(now()).is_empty());
        assert_eq!(fakes.plan(on), [Step::GoLive]);
        // Refused when asked; a new voice connection asks again.
        fakes.failed();
        assert!(fakes.plan(on).is_empty());
        assert_eq!(
            fakes.plan(Now { link: 1, ..on }),
            [Step::GoLive, Step::SendState]
        );
        // So does a move.
        fakes.failed();
        assert_eq!(
            fakes.plan(Now {
                key: ROOM,
                link: 1,
                ..on
            }),
            [Step::GoLive, Step::SendState]
        );
    }
}
