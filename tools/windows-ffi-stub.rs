//! Test-only model of the documented Windows waveOut FIFO. No native OS calls.
//! Never compiled into a release binary. This does not constitute a native
//! Windows runtime test or a device quality check.
#![allow(non_snake_case, non_camel_case_types, dead_code)]
use std::{cell::RefCell, collections::VecDeque, ffi::c_void, ptr};
pub(crate) type HANDLE = *mut c_void;
pub(crate) type HWAVEOUT = HANDLE;
pub(crate) const WAVE_MAPPER: u32 = u32::MAX;
pub(crate) const WAVE_FORMAT_IEEE_FLOAT: u32 = 3;
pub(crate) const WHDR_DONE: u32 = 1;
pub(crate) const PREPARED: u32 = 2;
pub(crate) const QUEUED: u32 = 16;
pub(crate) const CALLBACK_EVENT: u32 = 0x50000;
pub(crate) const MMSYSERR_NOERROR: u32 = 0;
pub(crate) const WAIT_OBJECT_0: u32 = 0;
pub(crate) const WAIT_TIMEOUT: u32 = 258;
#[repr(C, packed(1))]
#[derive(Default, Copy, Clone)]
pub(crate) struct WAVEHDR {
    pub lpData: *mut u8,
    pub dwBufferLength: u32,
    pub dwBytesRecorded: u32,
    pub dwUser: usize,
    pub dwFlags: u32,
    pub dwLoops: u32,
    pub lpNext: *mut WAVEHDR,
    pub reserved: usize,
}
#[repr(C, packed(1))]
pub(crate) struct WAVEFORMATEX {
    pub wFormatTag: u16,
    pub nChannels: u16,
    pub nSamplesPerSec: u32,
    pub nAvgBytesPerSec: u32,
    pub nBlockAlign: u16,
    pub wBitsPerSample: u16,
    pub cbSize: u16,
}
#[derive(Default)]
pub(crate) struct State {
    pub(crate) failure: u8,
    pub(crate) event: bool,
    pub(crate) device: bool,
    pub(crate) prepared: Vec<*mut WAVEHDR>,
    pub(crate) live: VecDeque<*mut WAVEHDR>,
    pub(crate) completions: usize,
    pub(crate) sent: usize,
    pub(crate) wake: usize,
    pub(crate) resets: usize,
    pub(crate) bytes: Vec<u8>,
    pub(crate) unprepared: usize,
}
thread_local! { static STATE:RefCell<State> = RefCell::new(State::default()); }
pub(crate) fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(f)
}
pub(crate) unsafe fn CreateEventW(_: *const u8, m: i32, i: i32, _: *const u16) -> HANDLE {
    assert_eq!((m, i), (0, 0));
    with(|s| {
        if s.failure == 1 {
            return ptr::null_mut();
        }
        s.event = true;
        1usize as HANDLE
    })
}
pub(crate) unsafe fn CloseHandle(_: HANDLE) -> i32 {
    with(|s| {
        assert!(s.event && !s.device);
        s.event = false;
        1
    })
}
pub(crate) unsafe fn waveOutOpen(
    h: *mut HWAVEOUT,
    id: u32,
    p: *const WAVEFORMATEX,
    ev: usize,
    _: usize,
    flags: u32,
) -> u32 {
    assert_eq!((id, ev, flags), (WAVE_MAPPER, 1, CALLBACK_EVENT));
    unsafe {
        assert_eq!(
            (
                (*p).wFormatTag,
                (*p).nChannels,
                (*p).nSamplesPerSec,
                (*p).nBlockAlign,
                (*p).wBitsPerSample
            ),
            (3, 2, 48000, 8, 32)
        )
    }
    with(|s| {
        assert!(s.event && !s.device);
        if s.failure == 2 {
            return 1;
        }
        unsafe { *h = 2usize as HWAVEOUT };
        s.device = true;
        0
    })
}
pub(crate) unsafe fn waveOutPrepareHeader(_: HWAVEOUT, p: *mut WAVEHDR, sz: u32) -> u32 {
    assert_eq!(sz, 48);
    with(|s| {
        assert!(s.event && s.device);
        if s.failure == 3 && s.prepared.len() == 1 {
            return 1;
        }
        unsafe {
            assert!((*p).dwFlags == 0 && !(*p).lpData.is_null() && (*p).dwBufferLength == 4096);
            (*p).dwFlags = PREPARED;
        }
        s.prepared.push(p);
        0
    })
}
pub(crate) unsafe fn waveOutWrite(_: HWAVEOUT, p: *mut WAVEHDR, sz: u32) -> u32 {
    assert_eq!(sz, 48);
    with(|s| {
        assert_eq!(s.prepared.len(), 3);
        assert!(!s.live.contains(&p));
        assert_eq!(s.prepared[s.sent % 3], p);
        if s.failure == 4 && s.sent == 2 {
            return 1;
        }
        unsafe {
            assert!((*p).dwFlags & PREPARED != 0);
            let block = std::slice::from_raw_parts((*p).lpData, 4096);
            if s.failure == 6 {
                if s.sent == 51 {
                    return 1;
                }
                s.bytes.extend_from_slice(block);
            } else {
                assert!(
                    block.iter().all(|&b| b == 0),
                    "diagnostic leaked a nonzero sample"
                );
            }
            (*p).dwFlags = PREPARED | QUEUED;
        }
        s.live.push_back(p);
        s.sent += 1;
        0
    })
}
pub(crate) unsafe fn WaitForSingleObject(_: HANDLE, ms: u32) -> u32 {
    assert_eq!(ms, 25);
    with(|s| {
        assert_eq!(s.live.len(), 3);
        s.wake += 1;
        if s.failure == 5 {
            return u32::MAX;
        }
        if s.wake == 1 {
            return WAIT_OBJECT_0;
        } // unrelated opening wake
        if s.wake == 2 {
            return WAIT_TIMEOUT;
        }
        // One signal can cover more than one completed buffer.
        for _ in 0..2 {
            let p = s.live.pop_front().unwrap();
            unsafe {
                (*p).dwFlags = PREPARED | WHDR_DONE;
            }
            s.completions += 1;
        }
        WAIT_OBJECT_0
    })
}
pub(crate) unsafe fn waveOutReset(_: HWAVEOUT) -> u32 {
    with(|s| {
        assert!(s.device);
        s.resets += 1;
        for p in s.live.drain(..) {
            unsafe { (*p).dwFlags = PREPARED | WHDR_DONE }
        }
        0
    })
}
pub(crate) unsafe fn waveOutUnprepareHeader(_: HWAVEOUT, p: *mut WAVEHDR, _: u32) -> u32 {
    with(|s| {
        assert!(s.live.is_empty());
        assert_eq!(s.resets, 1);
        assert!(s.prepared.contains(&p));
        assert!(unsafe { (*p).dwFlags & QUEUED } == 0);
        s.prepared.retain(|&b| b != p);
        s.unprepared += 1;
        0
    })
}
pub(crate) unsafe fn waveOutClose(_: HWAVEOUT) -> u32 {
    with(|s| {
        assert!(s.event && s.device && s.prepared.is_empty() && s.live.is_empty());
        s.device = false;
        0
    })
}
pub(crate) mod api {
    pub(crate) mod Foundation {
        pub(crate) use super::super::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    }
    pub(crate) mod Media {
        pub(crate) mod Multimedia {
            pub(crate) use super::super::super::WAVE_FORMAT_IEEE_FLOAT;
        }
        pub(crate) use super::super::MMSYSERR_NOERROR;
        pub(crate) mod Audio {
            pub(crate) use super::super::super::{
                CALLBACK_EVENT, HWAVEOUT, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE,
                waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset,
                waveOutUnprepareHeader, waveOutWrite,
            };
        }
    }
    pub(crate) mod System {
        pub(crate) mod Threading {
            pub(crate) use super::super::super::{CreateEventW, WaitForSingleObject};
        }
    }
}
