//! Original procedural score and Foley. The synth has no decoded samples,
//! filesystem, network or input devices. Film, macOS AudioQueue and Windows
//! waveOut all use the same procedural stereo generator.
use crate::{
    sim::{Cue, Game, Pane},
    terrain::{Realm, WATER},
};
use std::{f32::consts::TAU, io::Write, path::Path};

#[path = "audio_stream.rs"]
mod stream;
pub fn golden(path: &Path) -> anyhow::Result<()> {
    stream::golden(path)
}
#[path = "patter.rs"]
mod patter;
use patter::{Exposure, Patter};
const HZ: u32 = 48_000;
const RATE: f32 = HZ as f32;
#[derive(Clone, Copy, Default)]
struct Ambience {
    level: f32,
    shore: f32,
    rain: Exposure,
    below: f32,
    realm: Realm,
}
impl Ambience {
    fn gather(g: &Game) -> Self {
        let altitude = (g.player.p.y - WATER as f32).abs();
        let activity = if g.during_title {
            0.47
        } else if g.pane == Pane::Play {
            1.
        } else {
            0.65
        };
        Self {
            level: activity * g.prefs.volume as f32 * 0.01,
            shore: (1. - altitude * 0.04).clamp(0.13, 1.),
            rain: Exposure::gather(g),
            below: g.submerged,
            realm: g.world.realm,
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Pluck {
    phase: f32,
    step: f32,
    fall: f32,
    level: f32,
    envelope: f32,
    noise: f32,
    filter: f32,
    pan: f32,
    delay: i32,
    bend: f32,
    age: u32,
}
impl Pluck {
    #[inline]
    fn sample(&mut self, noise: f32) -> [f32; 2] {
        if self.delay > 0 {
            self.delay -= 1;
            return [0.; 2];
        }
        self.age += 1;
        self.phase += self.step;
        if self.phase > TAU {
            self.phase -= TAU;
        }
        self.step = (self.step * self.bend).clamp(0.001, 1.);
        self.level *= self.fall;
        self.envelope += (1. - self.envelope) * 0.043;
        self.filter += (noise - self.filter) * (0.041 + self.step * 0.77).min(1.);
        let osc = (self.phase + 0.062 * (self.phase * 2.).sin()).sin();
        let s = (osc + (self.filter * 2.7 - osc) * self.noise) * self.level * self.envelope;
        [s * (1. - self.pan), s * (1. + self.pan)]
    }
}
struct Mixer {
    notes: [Pluck; 48],
    seed: u32,
    step: u32,
    swell: f32,
    chop: f32,
    surf: [f32; 2],
    breeze: [f32; 2],
    muffle: [f32; 2],
    room: Box<[[f32; 2]; 9497]>,
    cursor: usize,
    gain: f32,
    amb: Ambience,
    patter: Patter,
    call_in: i32,
}
impl Default for Mixer {
    fn default() -> Self {
        Self {
            notes: [Pluck::default(); 48],
            seed: 31897,
            step: 0,
            swell: 0.,
            chop: 0.,
            surf: [0.; 2],
            breeze: [0.; 2],
            muffle: [0.; 2],
            room: Box::new([[0.; 2]; 9497]),
            cursor: 0,
            gain: 0.,
            amb: Ambience::default(),
            patter: Patter::default(),
            call_in: 104_000,
        }
    }
}
impl Mixer {
    #[inline]
    fn noise(&mut self) -> f32 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x as i32 as f32) * 4.656613e-10
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "The compact score uses one ordered row per note: onset, pitch, velocity, length, noise, pan, bend."
    )]
    fn note(&mut self, at: f32, hz: f32, level: f32, len: f32, noise: f32, pan: f32, bend: f32) {
        let Some(slot) = self
            .notes
            .iter_mut()
            .min_by(|a, b| a.level.total_cmp(&b.level))
        else {
            return;
        };
        *slot = Pluck {
            step: TAU * hz / RATE,
            level,
            noise,
            pan,
            fall: (-6.1 / (len * RATE)).exp(),
            delay: (at * RATE) as i32,
            bend: (bend / (len * RATE)).exp(),
            ..Default::default()
        };
    }
    fn cue(&mut self, c: Cue) {
        use Cue::*;
        let pitch = 1. + self.noise() * 0.056;
        let side = if self.step.is_multiple_of(2) {
            0.2
        } else {
            -0.2
        };
        match c {
            Chisel => {
                self.note(0., 118. * pitch, 0.146, 0.16, 0.37, 0.11, -0.79);
                self.note(0.003, 932. * pitch, 0.054, 0.074, 0.49, -0.1, -0.8);
            }
            Break => {
                for n in 0..5 {
                    let s = n as f32;
                    self.note(
                        s * 0.015,
                        (244. - s * 23.) * pitch,
                        0.151 - s * 0.019,
                        0.20,
                        0.82,
                        s * 0.11 - 0.21,
                        -0.8,
                    );
                }
            }
            Build => {
                self.note(0., 137. * pitch, 0.184, 0.154, 0.26, -0.1, -1.18);
                self.note(0.02, 529. * pitch, 0.048, 0.102, 0.59, 0.17, -0.1);
            }
            Collect => {
                self.note(0., 659.26 * pitch, 0.091, 0.18, 0.01, -0.18, 0.36);
                self.note(0.064, 987.77, 0.071, 0.22, 0.03, 0.12, 0.1);
            }
            Water => {
                self.note(0., 157. * pitch, 0.163, 0.49, 0.98, side, 1.94);
                self.note(0.04, 526. * pitch, 0.088, 0.25, 0.95, -side, 2.4);
            }
            Steps => {
                self.step = self.step.wrapping_add(1);
                self.note(0., 84. * pitch, 0.124, 0.21, 0.61, side, -0.87);
                self.note(0.027, 510. * pitch, 0.077, 0.092, 0.93, side, -0.6);
            }
            Craft => {
                for (i, hz) in [440., 554.365, 659.26, 880.].into_iter().enumerate() {
                    self.note(
                        i as f32 * 0.061,
                        hz,
                        0.089,
                        0.39,
                        0.012,
                        i as f32 * 0.21 - 0.3,
                        0.005,
                    )
                }
            }
            Pipe(index) => {
                let base = [
                    293.665, 329.628, 369.994, 440., 493.883, 587.33, 659.255, 739.989,
                ][usize::from(index % 8)];
                // Breath, pipe and a short bronze overtone. No pitch drift in chords.
                self.note(0., base, 0.144, 0.73, 0.007, side, 0.);
                self.note(0.005, base * 2., 0.063, 0.43, 0.008, -side, 0.);
                self.note(0.008, base * 3.003, 0.035, 0.35, 0.006, side, 0.);
                self.note(0., base * 0.55, 0.047, 0.047, 0.79, -side, 0.);
            }
            Buoy(index) => {
                let base = [293.665, 369.994, 440., 587.33][usize::from(index.min(3))];
                for (i, hz) in [1., 2., 2.997, 4.01, 5.037].into_iter().enumerate() {
                    let n = i as f32;
                    self.note(
                        0.003 * n,
                        base * hz,
                        0.154 / (1. + n * 0.68),
                        3.22 - n * 0.35,
                        0.006,
                        -0.3 + n * 0.1,
                        0.,
                    );
                    self.note(
                        0.35 + 0.001 * n,
                        base * hz * 0.5,
                        0.084 / (1. + n * 0.7),
                        2.88 - n * 0.31,
                        0.003,
                        0.21,
                        0.,
                    );
                }
                if index == 3 {
                    for (i, hz) in [293.665, 369.994, 440., 587.33, 880., 1174.66]
                        .into_iter()
                        .enumerate()
                    {
                        self.note(
                            0.65 + i as f32 * 0.136,
                            hz,
                            0.082,
                            1.43,
                            0.01,
                            0.19 - i as f32 * 0.074,
                            0.001,
                        )
                    }
                }
            }
            Chime => {
                let base = match self.amb.realm {
                    Realm::Sound => 220.,
                    Realm::Hollow => 293.664,
                    Realm::Orchard => 329.628,
                };
                for (i, ratio) in [1., 2., 3.013, 4.23, 5.866, 6.].into_iter().enumerate() {
                    let n = i as f32;
                    self.note(
                        0.005 * n,
                        base * ratio,
                        0.158 / (n * 0.62 + 1.),
                        3.8 - n * 0.42,
                        0.009,
                        n * 0.09 - 0.25,
                        0.,
                    );
                    self.note(
                        0.355 + n * 0.007,
                        base * ratio * 1.4996,
                        0.073 / (n * 0.62 + 1.),
                        3.4 - n * 0.38,
                        0.,
                        0.27 - n * 0.09,
                        0.,
                    );
                }
            }
            Switch => self.note(0., 686. * pitch, 0.052, 0.065, 0.17, 0.07, -1.12),
            Eat => {
                self.note(0., 201. * pitch, 0.184, 0.17, 0.91, -0.09, -0.5);
                self.note(0.122, 115. * pitch, 0.126, 0.21, 0.89, 0.09, 0.6);
            }
            Hurt => self.note(0., 128., 0.32, 0.37, 0.16, 0., -2.9),
            Call => {
                for (i, hz) in [659.26, 880., 987.77, 1318.52, 987.77, 880.]
                    .into_iter()
                    .enumerate()
                {
                    self.note(
                        i as f32 * 0.17,
                        hz,
                        0.115,
                        0.5,
                        0.021,
                        (i as f32 - 2.5) * 0.17,
                        0.038,
                    )
                }
            }
            Open => {
                self.note(0., 141., 0.157, 0.24, 0.34, -0.07, 0.6);
                self.note(0.052, 245., 0.079, 0.25, 0.33, 0.14, 0.51);
            }
        }
    }
    fn far_call(&mut self) {
        let pan = self.noise() * 0.69;
        let shift = 1. + 0.21 * self.noise();
        match self.amb.realm {
            Realm::Sound => {
                self.note(0., 1250. * shift, 0.023, 0.25, 0.055, pan, 1.0);
                self.note(0.106, 1675. * shift, 0.018, 0.31, 0.05, pan, -0.7);
                self.note(0.31, 1460. * shift, 0.014, 0.28, 0.032, pan, 0.72);
            }
            Realm::Hollow => {
                self.note(0., 716. * shift, 0.035, 0.53, 0.023, pan, 1.62);
                self.note(0.69, 896. * shift, 0.023, 0.52, 0.025, pan, 1.62);
            }
            Realm::Orchard => {
                let k = if shift > 1. { 1.5 } else { 1. };
                for (i, hz) in [329.63, 493.88, 659.26].into_iter().enumerate() {
                    self.note(i as f32 * 0.125, hz * k, 0.021, 3.8, 0., pan, 0.);
                }
            }
        }
        self.call_in = ((5.4 + 3.1 * self.noise()) * RATE) as i32;
    }
    fn render(&mut self, dst: &mut [f32]) {
        for out in dst.as_chunks_mut::<2>().0 {
            self.call_in -= 1;
            if self.call_in <= 0 {
                self.far_call()
            }
            self.gain += (self.amb.level - self.gain) * 0.002;
            self.swell = (self.swell + 0.000018).rem_euclid(TAU);
            self.chop = (self.chop + 0.000043).rem_euclid(TAU);
            let swell = (0.5 + 0.43 * self.swell.sin() + 0.16 * self.chop.sin()).clamp(0., 1.);
            let fuzz = self.noise();
            let mut s = self.patter.sample(self.amb.rain, fuzz);
            for voice in self.notes.iter_mut().filter(|v| v.level > 0.00012) {
                let [l, r] = voice.sample(fuzz);
                s[0] += l;
                s[1] += r;
            }
            let reverb = if self.amb.realm == Realm::Hollow {
                0.38
            } else {
                0.15
            };
            let echo = self.room[self.cursor];
            for i in 0..2 {
                let n = self.noise();
                self.breeze[i] += (n - self.breeze[i]) * 0.008;
                self.surf[i] += (n - self.surf[i]) * 0.116;
                let ambient = match self.amb.realm {
                    Realm::Sound => {
                        self.surf[i]
                            * ((0.015 + swell * 0.057) * self.amb.shore
                                + 0.082 * self.patter.air.open)
                            + self.breeze[i] * (0.12 + swell * 0.05)
                    }
                    Realm::Hollow => self.breeze[i] * 0.128 + self.surf[i] * 0.007,
                    Realm::Orchard => {
                        self.breeze[i] * (0.104 + 0.12 * swell) + self.surf[i] * 0.016
                    }
                };
                let room = s[i] + echo[1 - i] * reverb;
                self.room[self.cursor][i] = s[i] + echo[1 - i] * 0.39;
                let filtered = (room + ambient) * self.gain;
                self.muffle[i] += (filtered - self.muffle[i]) * (0.87 - 0.79 * self.amb.below);
                out[i] = self.muffle[i].clamp(-0.88, 0.88);
            }
            self.cursor = (self.cursor + 1) % self.room.len();
        }
    }
}

/// A record of exactly what was sent to the game mixer on each simulated frame.
#[derive(Default)]
pub struct Track {
    mixer: Mixer,
    samples: Vec<i16>,
}
impl Track {
    pub fn frame(&mut self, g: &Game, fps: u32) {
        self.mixer.amb = Ambience::gather(g);
        for &cue in &g.cues {
            self.mixer.cue(cue);
        }
        let mut block = [0.; 3200];
        let stereo = (2 * HZ / fps) as usize;
        assert!(stereo <= block.len() && HZ.is_multiple_of(fps));
        self.mixer.render(&mut block[..stereo]);
        self.samples
            .extend(block[..stereo].iter().map(|&s| (s * 32767.) as i16));
    }
    pub fn write(&self, file: &Path) -> anyhow::Result<()> {
        let mut out = std::io::BufWriter::new(std::fs::File::create(file)?);
        let len = (self.samples.len() * 2) as u32;
        out.write_all(b"RIFF")?;
        out.write_all(&(len + 36).to_le_bytes())?;
        out.write_all(b"WAVEfmt ")?;
        out.write_all(&16u32.to_le_bytes())?;
        out.write_all(&1u16.to_le_bytes())?;
        out.write_all(&2u16.to_le_bytes())?;
        out.write_all(&HZ.to_le_bytes())?;
        out.write_all(&(HZ * 4).to_le_bytes())?;
        out.write_all(&4u16.to_le_bytes())?;
        out.write_all(&16u16.to_le_bytes())?;
        out.write_all(b"data")?;
        out.write_all(&len.to_le_bytes())?;
        #[cfg(target_endian = "little")]
        out.write_all(bytemuck::cast_slice(&self.samples))?;
        #[cfg(target_endian = "big")]
        for s in &self.samples {
            out.write_all(&s.to_le_bytes())?;
        }
        out.flush()?;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod output {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering::Relaxed},
    };
    use std::{
        ffi::c_void,
        ptr::{self, null, null_mut},
    };
    type Queue = *mut c_void;
    type Callback = unsafe extern "C" fn(*mut c_void, Queue, *mut Buffer);
    // These are AudioStreamBasicDescription and AudioQueueBuffer from
    // AudioToolbox, with their documented natural alignment on Darwin.
    #[repr(C)]
    struct Format {
        rate: f64,
        id: u32,
        flags: u32,
        packet: u32,
        frames: u32,
        frame: u32,
        channels: u32,
        bits: u32,
        reserved: u32,
    }
    #[repr(C)]
    struct Buffer {
        capacity: u32,
        data: *mut c_void,
        used: u32,
        user: *mut c_void,
        packets: u32,
        descriptions: *mut c_void,
        count: u32,
    }
    #[link(name = "AudioToolbox", kind = "framework")]
    unsafe extern "C" {
        fn AudioQueueNewOutput(
            format: *const Format,
            cb: Callback,
            user: *mut c_void,
            loop_: *const c_void,
            mode: *const c_void,
            flags: u32,
            out: *mut Queue,
        ) -> i32;
        fn AudioQueueAllocateBuffer(queue: Queue, capacity: u32, buffer: *mut *mut Buffer) -> i32;
        fn AudioQueueEnqueueBuffer(
            queue: Queue,
            buffer: *mut Buffer,
            n: u32,
            packets: *const c_void,
        ) -> i32;
        fn AudioQueueSetParameter(queue: Queue, id: u32, value: f32) -> i32;
        fn AudioQueueGetParameter(queue: Queue, id: u32, value: *mut f32) -> i32;
        fn AudioQueueStart(queue: Queue, time: *const c_void) -> i32;
        fn AudioQueueStop(queue: Queue, immediate: u8) -> i32;
        fn AudioQueueDispose(queue: Queue, immediate: u8) -> i32;
    }
    use stream::SAMPLES;
    const SIZE: u32 = (SAMPLES * std::mem::size_of::<f32>()) as u32;
    #[derive(Default)]
    struct Probe {
        callbacks: AtomicU32,
        consumed: AtomicU32,
        peak: AtomicU32,
        first: AtomicPtr<Buffer>,
        recycled: AtomicBool,
    }
    struct Feed(stream::Stream, Option<Arc<Probe>>);
    impl Feed {
        fn fill(&self, data: &mut [f32]) {
            let count = self.0.fill(data);
            if let Some(p) = &self.1 {
                p.consumed.fetch_add(count, Relaxed);
            }
        }
    }
    unsafe extern "C" fn refill(user: *mut c_void, queue: Queue, b: *mut Buffer) {
        if user.is_null() || b.is_null() {
            return;
        }
        // AudioQueue calls us only for its own dequeued buffers. The owning
        // Output keeps the boxed Feed alive until synchronous disposal.
        let feed = unsafe { &*(user as *const Feed) };
        let buffer = unsafe { &mut *b };
        if buffer.data.is_null() || buffer.capacity < SIZE {
            return;
        }
        let pcm = unsafe { std::slice::from_raw_parts_mut(buffer.data.cast::<f32>(), SAMPLES) };
        if let Some(p) = &feed.1 {
            p.callbacks.fetch_add(1, Relaxed);
            if p.first.load(Relaxed) == b {
                p.recycled.store(true, Relaxed);
            }
        }
        feed.fill(pcm);
        buffer.used = SIZE;
        let signal = feed
            .1
            .as_ref()
            .map(|_| pcm.iter().fold(0f32, |max, &s| max.max(s.abs())));
        let result = unsafe { AudioQueueEnqueueBuffer(queue, b, 0, null()) };
        if let (Some(p), Some(peak)) = (&feed.1, signal)
            && result == 0
            && p.consumed.load(Relaxed) > 0
        {
            p.peak.fetch_max(peak.to_bits(), Relaxed);
            if peak > 0.04 {
                let _ = p.first.compare_exchange(null_mut(), b, Relaxed, Relaxed);
            }
        }
    }
    pub struct Output {
        queue: Queue,
        tx: stream::Input,
        feed: *mut Feed,
    }
    impl Output {
        pub fn open() -> Option<Self> {
            Self::start(None)
        }
        fn start(probe: Option<Arc<Probe>>) -> Option<Self> {
            let silent = probe.is_some();
            let (tx, rx) = stream::channel();
            let feed = Box::into_raw(Box::new(Feed(rx, probe)));
            let format = Format {
                rate: RATE as f64,
                id: u32::from_be_bytes(*b"lpcm"),
                flags: 1 | 8,
                packet: 8,
                frames: 1,
                frame: 8,
                channels: 2,
                bits: 32,
                reserved: 0,
            };
            let mut queue = null_mut();
            // The context lives on the heap. No other state or application
            // object crosses this C boundary. Output is never an input queue.
            if unsafe {
                AudioQueueNewOutput(&format, refill, feed.cast(), null(), null(), 0, &mut queue)
            } != 0
            {
                unsafe {
                    drop(Box::from_raw(feed));
                }
                return None;
            }
            let driver = Self { queue, tx, feed };
            if silent {
                // kAudioQueueParam_Volume is local to this output queue.
                // No driver or system volume changes. Refuse to start a
                // diagnostic device if we cannot verify it is fully muted.
                let mut value = 1.;
                unsafe {
                    if AudioQueueSetParameter(queue, 1, 0.) != 0
                        || AudioQueueGetParameter(queue, 1, &mut value) != 0
                        || value != 0.
                    {
                        return None;
                    }
                }
            }
            for _ in 0..stream::DEPTH {
                let mut b = null_mut();
                unsafe {
                    if AudioQueueAllocateBuffer(queue, SIZE, &mut b) != 0 || b.is_null() {
                        return None;
                    }
                    if (*b).data.is_null() || (*b).capacity < SIZE {
                        return None;
                    }
                    ptr::write_bytes((*b).data.cast::<u8>(), 0, SIZE as usize);
                    (*b).used = SIZE;
                    if AudioQueueEnqueueBuffer(queue, b, 0, null()) != 0 {
                        return None;
                    }
                }
            }
            if unsafe { AudioQueueStart(queue, null()) } == 0 {
                Some(driver)
            } else {
                None
            }
        }
        pub fn check() -> anyhow::Result<()> {
            use std::time::{Duration, Instant};
            let probe = Arc::new(Probe::default());
            let sink = Self::start(Some(Arc::clone(&probe)))
                .ok_or_else(|| anyhow::anyhow!("No verified silent AudioQueue output available"))?;
            let mut g = Game::new(crate::terrain::SEED, false);
            g.prefs.volume = 100;
            g.cues.extend([Cue::Chisel, Cue::Chime, Cue::Build]);
            sink.push(&g);
            let stop = Instant::now() + Duration::from_secs(2);
            while Instant::now() < stop && !probe.recycled.load(Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            drop(sink);
            let count = probe.consumed.load(Relaxed);
            let peak = f32::from_bits(probe.peak.load(Relaxed));
            let finished = probe.recycled.load(Relaxed);
            println!(
                "AudioQueue output: {} callbacks, {count} cues mixed; peak {peak:.4} before queue-local mute; audible-buffer recycled: {finished}",
                probe.callbacks.load(Relaxed)
            );
            anyhow::ensure!(
                count == 3 && (0.04..=0.88).contains(&peak) && finished,
                "No confirmed buffer through output queue"
            );
            Ok(())
        }
        pub fn push(&self, g: &Game) {
            self.tx.push(g);
        }
        pub fn quiet(&self) {
            self.tx.quiet();
        }
    }
    impl Drop for Output {
        fn drop(&mut self) {
            // Stop and dispose synchronously. If the OS cannot confirm
            // disposal, retaining the callback context avoids use after free.
            unsafe {
                AudioQueueStop(self.queue, 1);
                if AudioQueueDispose(self.queue, 1) == 0 {
                    drop(Box::from_raw(self.feed));
                }
            }
        }
    }
    #[test]
    fn audio_queue_bridge_memory_layout() {
        assert_eq!(std::mem::size_of::<Format>(), 40);
        assert_eq!(std::mem::size_of::<Buffer>(), 56);
        assert_eq!(std::mem::offset_of!(Buffer, used), 16);
    }
}
#[cfg(windows)]
#[path = "audio_windows.rs"]
mod windows_audio;
#[cfg(not(any(target_os = "macos", windows)))]
mod output {
    pub struct Output;
    impl Output {
        pub fn open() -> Option<Self> {
            None
        }
        pub fn push(&self, _: &super::Game) {}
        pub fn quiet(&self) {}
    }
}
#[cfg(not(windows))]
pub use output::Output;
#[cfg(windows)]
pub use windows_audio::Output;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_effects_are_finite_audible_and_bounded() {
        use Cue::*;
        let mut m = Mixer::default();
        m.amb.level = 1.;
        let mut pcm = [0.; 6400];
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
            m.cue(cue);
            m.render(&mut pcm);
            assert!(pcm.iter().all(|v| v.is_finite() && v.abs() < 0.9));
            assert!(pcm.iter().any(|v| v.abs() > 0.01));
        }
    }
    #[test]
    fn mute_yields_silence() {
        let mut m = Mixer::default();
        m.cue(Cue::Chime);
        let mut pcm = [1.; 8192];
        m.render(&mut pcm);
        assert!(pcm.iter().all(|&s| s == 0.));
    }
}
