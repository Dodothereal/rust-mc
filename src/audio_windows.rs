//! Windows renderer for the same 48 kHz procedural score used by the film and
//! macOS. WinMM is output-only and built into desktop Windows. The game loop
//! never calls a driver; the worker owns the device from open through reset.
//! No sample files, COM apartment, global device settings or master gain edits.
use super::{
    Cue,
    stream::{self, DEPTH, Input, Pcm, SAMPLES, Stream},
};

pub use win::Output;

mod win {
    use super::*;
    use crate::{audio::HZ, sim::Game};
    use anyhow::{Result, ensure};
    use std::{
        mem::{offset_of, size_of},
        ptr::{self, null, null_mut},
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Media::{
            Audio::{
                CALLBACK_EVENT, HWAVEOUT, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE,
                waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset,
                waveOutUnprepareHeader, waveOutWrite,
            },
            MMSYSERR_NOERROR,
            Multimedia::WAVE_FORMAT_IEEE_FLOAT,
        },
        System::Threading::{CreateEventW, WaitForSingleObject},
    };

    const HEADER_SIZE: u32 = size_of::<WAVEHDR>() as u32;

    // WAVEHDR is packed in the generated bindings. Its dwFlags word is
    // naturally aligned on both x86 and AMD64 when the header starts here.
    #[repr(C, align(8))]
    struct Block {
        header: WAVEHDR,
        pcm: Pcm,
    }
    const _: () = assert!(offset_of!(Block, header) == 0 && offset_of!(WAVEHDR, dwFlags) % 4 == 0);

    struct Device {
        event: HANDLE,
        output: HWAVEOUT,
        // Transferred to raw storage before registration: WinMM retains both
        // addresses until unprepare, and no Rust reference aliases its work.
        blocks: Vec<*mut Block>,
        submitted: usize,
        next: usize,
    }

    impl Device {
        fn open() -> Result<Self> {
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
                nChannels: 2,
                nSamplesPerSec: HZ,
                nAvgBytesPerSec: HZ * 8,
                nBlockAlign: 8,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            // SAFETY: unnamed, initially clear, auto-reset event. No callback
            // ever enters Rust or borrows game data from the driver's thread.
            let event = unsafe { CreateEventW(null(), 0, 0, null()) };
            ensure!(!event.is_null(), "Could not create audio completion event");
            let mut handle = null_mut();
            // SAFETY: format and output handle are valid for the open call;
            // this worker retains the event until after waveOutClose.
            let result = unsafe {
                waveOutOpen(
                    &mut handle,
                    WAVE_MAPPER,
                    &format,
                    event as usize,
                    0,
                    CALLBACK_EVENT,
                )
            };
            if result != MMSYSERR_NOERROR {
                unsafe { CloseHandle(event) };
                anyhow::bail!("waveOutOpen failed ({result})");
            }
            let mut device = Self {
                event,
                output: handle,
                blocks: Vec::with_capacity(DEPTH),
                submitted: 0,
                next: 0,
            };
            for _ in 0..DEPTH {
                let ptr = Box::into_raw(Box::new(Block {
                    header: WAVEHDR::default(),
                    pcm: [0.; SAMPLES],
                }));
                // SAFETY: fresh, exclusively owned heap allocation. lpData and
                // the header stay in place until the driver relinquishes them.
                let code = unsafe {
                    (*ptr).header.lpData = ptr::addr_of_mut!((*ptr).pcm).cast();
                    (*ptr).header.dwBufferLength = size_of::<Pcm>() as u32;
                    waveOutPrepareHeader(handle, ptr.cast(), HEADER_SIZE)
                };
                if code != MMSYSERR_NOERROR {
                    // Not registered. Earlier registered blocks belong to Drop.
                    unsafe { drop(Box::from_raw(ptr)) };
                    anyhow::bail!("Preparing a stereo buffer failed ({code})");
                }
                device.blocks.push(ptr);
            }
            Ok(device)
        }

        fn ready(&self) -> Result<bool> {
            if self.submitted < DEPTH {
                return Ok(true);
            }
            let ptr = self.blocks[self.next];
            // Events may coalesce. Always inspect the exact FIFO head, even
            // after a timeout; never infer completion from an unrelated wake.
            let complete = || {
                // SAFETY: the aligned registered word remains live. WHDR_DONE
                // is WinMM's documented completion flag for this specific block.
                let flags = unsafe { ptr::read_volatile(ptr::addr_of!((*ptr).header.dwFlags)) };
                flags & WHDR_DONE != 0
            };
            if complete() {
                return Ok(true);
            }
            // SAFETY: the event stays valid throughout the wait.
            let result = unsafe { WaitForSingleObject(self.event, 25) };
            ensure!(
                matches!(result, WAIT_OBJECT_0 | WAIT_TIMEOUT),
                "Audio wait failed"
            );
            Ok(complete())
        }

        fn submit(&mut self, block: &Pcm) -> Result<()> {
            let ptr = self.blocks[self.next];
            // SAFETY: called only for a never-submitted or completed slot.
            // Source and destination are disjoint, equally sized PCM arrays.
            let code = unsafe {
                ptr::copy_nonoverlapping(block, ptr::addr_of_mut!((*ptr).pcm), 1);
                waveOutWrite(self.output, ptr.cast(), HEADER_SIZE)
            };
            ensure!(
                code == MMSYSERR_NOERROR,
                "Writing a stereo buffer failed ({code})"
            );
            self.submitted = (self.submitted + 1).min(DEPTH);
            self.next = (self.next + 1) % DEPTH;
            Ok(())
        }
    }

    impl Drop for Device {
        fn drop(&mut self) {
            // SAFETY: solely owned handles and allocations. Reset returns all
            // outstanding blocks. Never free a buffer or close an event still
            // owned by a failed driver. At most three blocks are retained on
            // an unconfirmed release, and this worker does not reopen in a loop.
            unsafe {
                waveOutReset(self.output);
                for ptr in self.blocks.drain(..) {
                    if waveOutUnprepareHeader(self.output, ptr.cast(), HEADER_SIZE)
                        == MMSYSERR_NOERROR
                    {
                        drop(Box::from_raw(ptr));
                    }
                }
                if waveOutClose(self.output) == MMSYSERR_NOERROR {
                    CloseHandle(self.event);
                }
            }
        }
    }

    fn play(feed: Stream, stop: &AtomicBool, probe: bool) -> Result<()> {
        let mut driver = Device::open()?;
        let mut samples: Pcm = [0.; SAMPLES];
        // Prime the queue identically to AudioQueue (three silent blocks).
        for _ in 0..DEPTH {
            driver.submit(&samples)?;
        }
        let mut last = Instant::now();
        let mut peak = 0f32;
        let mut writes = 0usize;
        let mut count = 0;
        while !stop.load(Ordering::Acquire) {
            ensure!(
                last.elapsed() < Duration::from_secs(2),
                "Audio device stopped consuming frames"
            );
            if !driver.ready()? {
                continue;
            }
            // Two complete rounds of refills; the first diagnostic signal's
            // now-muted buffer must have come back through the FIFO.
            if probe && writes == 2 * DEPTH {
                ensure!(
                    count == 3 && (0.04..=0.88).contains(&peak),
                    "Expected three mixed cues, got {count}; pre-mute level {peak}"
                );
                println!(
                    "waveOut: 3 startup buffers, 6 refills, {count} cues mixed; peak {peak:.4} before mute; submitted silence"
                );
                return Ok(());
            }
            let consumed = feed.fill(&mut samples);
            if probe {
                count += consumed;
                for &v in &samples {
                    ensure!(v.is_finite(), "Invalid sample");
                    peak = peak.max(v.abs());
                }
                // Never alter the user's system volume. The diagnostic sends
                // only zero bytes, while normal operation submits the f32 mix.
                samples.fill(0.);
            }
            driver.submit(&samples)?;
            writes = writes.saturating_add(1);
            last = Instant::now();
        }
        Ok(())
    }

    pub struct Output {
        tx: Input,
        stop: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }
    impl Output {
        pub fn open() -> Option<Self> {
            let (tx, rx) = stream::channel();
            let stop = Arc::new(AtomicBool::new(false));
            let worker_stop = Arc::clone(&stop);
            let worker = thread::Builder::new()
                .name("cairncurrent-output".into())
                .spawn(move || {
                    if let Err(err) = play(rx, &worker_stop, false) {
                        worker_stop.store(true, Ordering::Release);
                        eprintln!("Windows audio disabled: {err:#}");
                    }
                })
                .ok()?;
            Some(Self {
                tx,
                stop,
                worker: Some(worker),
            })
        }

        pub fn push(&self, g: &Game) {
            self.tx.push(g);
        }

        pub fn quiet(&self) {
            self.tx.quiet();
        }

        pub fn check() -> Result<()> {
            let (tx, rx) = stream::channel();
            let mut g = Game::new(crate::terrain::SEED, false);
            g.prefs.volume = 100;
            g.cues.extend([Cue::Chisel, Cue::Chime, Cue::Build]);
            tx.push(&g);
            play(rx, &AtomicBool::new(false), true)
        }
    }
    impl Drop for Output {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }
}
