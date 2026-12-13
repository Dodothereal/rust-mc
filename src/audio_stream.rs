//! The event queue and exact stereo sample path for both desktop outputs.
//! Device drivers own lifetime/transport only. Their first three buffers are
//! silence; every subsequent callback uses these same 512-frame f32 blocks.
use super::{Ambience, Cue, Game, Mixer, Realm};
use anyhow::{Result, ensure};
use std::{
    io::{BufWriter, Write},
    path::Path,
    sync::{
        Mutex,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
};

pub(super) const SAMPLES: usize = 512 * 2;
pub(super) const DEPTH: usize = 3;
pub(super) type Pcm = [f32; SAMPLES];

enum Message {
    Cue(Cue),
    Room(Ambience),
}
struct State {
    mix: Mixer,
    inbox: Receiver<Message>,
}
pub(super) struct Input(SyncSender<Message>);
pub(super) struct Stream(Mutex<State>);

pub(super) fn channel() -> (Input, Stream) {
    let (tx, inbox) = sync_channel(192);
    (
        Input(tx),
        Stream(Mutex::new(State {
            mix: Mixer::default(),
            inbox,
        })),
    )
}
impl Input {
    fn send(&self, room: Ambience, cues: &[Cue]) {
        let _ = self.0.try_send(Message::Room(room));
        for &cue in cues {
            let _ = self.0.try_send(Message::Cue(cue));
        }
    }
    pub(super) fn push(&self, g: &Game) {
        self.send(Ambience::gather(g), &g.cues)
    }
    pub(super) fn quiet(&self) {
        self.send(Ambience::default(), &[])
    }
}
impl Stream {
    pub(super) fn fill(&self, data: &mut [f32]) -> u32 {
        let Ok(mut state) = self.0.try_lock() else {
            data.fill(0.);
            return 0;
        };
        let mut count = 0;
        for _ in 0..96 {
            match state.inbox.try_recv() {
                Ok(Message::Cue(c)) => {
                    state.mix.cue(c);
                    count += 1;
                }
                Ok(Message::Room(a)) => state.mix.amb = a,
                Err(_) => break,
            }
        }
        state.mix.render(data);
        count
    }
}

// One independent event per segment: the first 0.512 s covers delayed
// strikes, reverb, room differences and all four buoy and eight pipe variants.
// No sound device, user world or nondeterministic thread timing is involved.
fn fixture(mut out: impl Write) -> Result<()> {
    use Cue::*;
    for realm in [Realm::Sound, Realm::Hollow, Realm::Orchard] {
        for cue in [
            Chisel,
            Break,
            Build,
            Collect,
            Water,
            Steps,
            Craft,
            Chime,
            Switch,
            Eat,
            Hurt,
            Call,
            Open,
            Buoy(0),
            Buoy(1),
            Buoy(2),
            Buoy(3),
            Pipe(0),
            Pipe(1),
            Pipe(2),
            Pipe(3),
            Pipe(4),
            Pipe(5),
            Pipe(6),
            Pipe(7),
        ] {
            let room = Ambience {
                level: 1.,
                shore: 0.65,
                realm,
                ..Default::default()
            };
            let (tx, live) = channel();
            tx.send(room, &[cue]);
            let mut reference = Mixer {
                amb: room,
                ..Default::default()
            };
            reference.cue(cue);
            let mut pcm: Pcm = [0.; SAMPLES];
            let mut direct: Pcm = [0.; SAMPLES];
            let mut peak = 0f32;
            for step in 0..48 {
                let mixed = live.fill(&mut pcm);
                ensure!(
                    mixed == u32::from(step == 0),
                    "Missed or repeated audio cue"
                );
                reference.render(&mut direct);
                ensure!(pcm == direct, "Stream differs from direct synth rendering");
                for v in pcm {
                    ensure!(v.is_finite() && v.abs() <= 0.88, "Invalid sample");
                    peak = peak.max(v.abs());
                    out.write_all(&v.to_le_bytes())?;
                }
            }
            ensure!(peak > 0.01, "Unexpectedly silent event");
        }
    }
    out.flush()?;
    Ok(())
}

pub(super) fn golden(path: &Path) -> Result<()> {
    let file = std::fs::File::create_new(path)?;
    fixture(BufWriter::new(file))?;
    println!("75 stereo cases, 48 kHz f32le, 14,745,600 bytes, no playback");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_cues_in_all_rooms_match_unqueued_output() {
        let mut bytes = Vec::new();
        fixture(&mut bytes).unwrap();
        assert_eq!(bytes.len(), 14_745_600);
        let chunks: std::collections::HashSet<_> =
            bytes.as_chunks::<{ 48 * SAMPLES * 4 }>().0.iter().collect();
        assert_eq!(chunks.len(), 75);
    }

    #[test]
    fn full_queue_is_bounded_and_drained_once_per_event() {
        let (tx, live) = channel();
        tx.send(Ambience::default(), &[Cue::Build; 256]);
        let mut pcm = [1.; SAMPLES];
        assert_eq!(live.fill(&mut pcm), 95);
        assert_eq!(live.fill(&mut pcm), 96);
        assert_eq!(live.fill(&mut pcm), 0);
        assert!(pcm.iter().all(|&x| x == 0.));
    }

    #[test]
    fn busy_callback_does_not_stall_or_replay_and_quiet_fades() {
        let (tx, live) = channel();
        let mut pcm = [1.; SAMPLES];
        let lock = live.0.lock().unwrap();
        tx.send(
            Ambience {
                level: 1.,
                ..Default::default()
            },
            &[Cue::Chime],
        );
        assert_eq!(live.fill(&mut pcm), 0);
        assert!(pcm.iter().all(|&x| x == 0.));
        drop(lock);
        assert_eq!(live.fill(&mut pcm), 1);
        assert!(pcm.iter().any(|&x| x.abs() > 0.01));
        tx.quiet();
        for _ in 0..24 {
            assert_eq!(live.fill(&mut pcm), 0);
        }
        assert!(pcm.iter().all(|&x| x.abs() < 1e-8));
    }
}
