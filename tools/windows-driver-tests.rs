#[test]
fn simulated_driver_does_not_count_spurious_or_coalesced_events_as_queued_audio() {
    crate::winmock::with(|s| *s = Default::default());
    Output::check().unwrap();
    crate::winmock::with(|s| {
        assert!(!s.device && !s.event && s.live.is_empty() && s.prepared.is_empty());
        assert_eq!((s.sent, s.resets, s.unprepared), (9, 1, 3));
        assert_eq!(s.completions, 8);
    });
}
#[test]
fn simulated_event_open_prepare_write_and_wait_failures_close_only_owned_objects() {
    for fault in 1..=5 {
        crate::winmock::with(|s| {
            *s = Default::default();
            s.failure = fault;
        });
        assert!(Output::check().is_err());
        crate::winmock::with(|s| {
            assert!(!s.device && !s.event && s.live.is_empty() && s.prepared.is_empty());
            assert_eq!(s.unprepared, [0, 0, 0, 1, 3, 3][fault as usize]);
            assert_eq!(s.resets, usize::from(fault > 2));
        });
    }
}

#[test]
fn live_driver_submits_exact_synth_pcm_for_all_75_cue_room_cases() {
    use crate::{
        audio::{Ambience, Mixer},
        terrain::Realm,
    };
    use Cue::*;
    let mut g = Game::new(crate::terrain::SEED, false);
    g.prefs.volume = 100;
    for realm in [Realm::Sound, Realm::Hollow, Realm::Orchard] {
        g.world.realm = realm;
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
            crate::winmock::with(|s| {
                *s = Default::default();
                s.failure = 6;
            });
            g.cues.clear();
            g.cues.push(cue);
            let (tx, rx) = stream::channel();
            tx.push(&g);
            let error = play(rx, &AtomicBool::new(false), false).unwrap_err();
            assert!(error.to_string().contains("Writing a stereo buffer failed"));
            let mut reference = Mixer {
                amb: Ambience::gather(&g),
                ..Default::default()
            };
            reference.cue(cue);
            let mut pcm = [0.; SAMPLES];
            crate::winmock::with(|s| {
                assert!(!s.device && !s.event && s.live.is_empty() && s.prepared.is_empty());
                assert_eq!(s.bytes.len(), 51 * 4096);
                assert!(s.bytes[..3 * 4096].iter().all(|&x| x == 0));
                for block in s.bytes[3 * 4096..].chunks_exact(4096) {
                    reference.render(&mut pcm);
                    assert!(
                        block == bytemuck::cast_slice::<f32, u8>(&pcm),
                        "nonidentical native sample"
                    );
                }
            });
        }
    }
}
