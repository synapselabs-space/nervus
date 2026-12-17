//! The speed test. Only runs when the user starts it, against the public test server of Cloudflare.

use crate::net;
use nervus_core::LinkKind;
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::w;

/// Several connections at once, because one alone does not fill a fast line.
const CONNECTIONS: usize = 8;
/// The server refuses much more than this per request.
const REQUEST: u32 = 25_000_000;
/// Seconds in each direction. The first ones do not count, the speed has to build up.
const SECONDS: f64 = 7.0;
const WARM_UP: f64 = 2.0;
const STEP: Duration = Duration::from_millis(200);
/// Upload and download may each end early if nothing at all gets through.
const TIMEOUT: i32 = 4000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Ping,
    Down,
    Up,
    Failed,
}

/// A finished test. Speeds in Mbit/s, pings in milliseconds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Speed {
    /// Local time, `2026-12-17 14:03:09`.
    pub at: String,
    pub link: LinkKind,
    pub down: f64,
    pub up: f64,
    /// Ping while the line is free and while it is full.
    pub idle: Option<u32>,
    pub busy: Option<u32>,
}

/// The test that is running, or the last one.
#[derive(Clone, Debug, Default)]
pub struct Live {
    pub stage: Stage,
    /// How much of the whole test is done, from 0 to 1.
    pub share: f32,
    pub now: Speed,
    /// Mbit/s every 200 ms.
    pub down: Vec<f32>,
    pub up: Vec<f32>,
}

impl Live {
    pub fn runs(&self) -> bool {
        matches!(self.stage, Stage::Ping | Stage::Down | Stage::Up)
    }
}

struct Handle(*mut c_void);

// Handles of WinHTTP may be used from every thread.
unsafe impl Sync for Handle {}

impl Handle {
    fn new(raw: *mut c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Runs the whole test and reports about five times a second how far it is. Takes about 16 seconds.
pub fn run(link: LinkKind, at: String, show: impl Fn(Live)) -> Live {
    let mut live = Live { stage: Stage::Ping, now: Speed { at, link, ..Speed::default() }, ..Live::default() };
    show(live.clone());
    let pings = Mutex::new(Vec::new());
    for _ in 0..8 {
        pings.lock().unwrap_or_else(|e| e.into_inner()).extend(net::ping_once());
        std::thread::sleep(STEP / 2);
    }
    live.now.idle = middle(&pings);

    let session = unsafe { Handle::new(WinHttpOpen(w!("Nervus"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0)) };
    let server = session.as_ref().and_then(|s| unsafe {
        WinHttpSetTimeouts(s.0, TIMEOUT, TIMEOUT, TIMEOUT, TIMEOUT);
        Handle::new(WinHttpConnect(s.0, w!("speed.cloudflare.com"), INTERNET_DEFAULT_HTTPS_PORT, 0))
    });
    let Some(server) = server else { return Live { stage: Stage::Failed, ..live } };
    for (stage, done) in [(Stage::Down, 0.06), (Stage::Up, 0.53)] {
        live.stage = stage;
        let reached = measure(&server, stage, &pings, |mbit, share| {
            live.share = done + 0.47 * share;
            let (curve, speed) = if stage == Stage::Down { (&mut live.down, &mut live.now.down) } else { (&mut live.up, &mut live.now.up) };
            if let Some(mbit) = mbit {
                curve.push(mbit);
                *speed = f64::from(mbit);
            }
            show(live.clone());
        });
        if reached <= 0.0 {
            return Live { stage: Stage::Failed, ..live };
        }
        *(if stage == Stage::Down { &mut live.now.down } else { &mut live.now.up }) = reached;
    }
    live.now.busy = middle(&pings);
    Live { stage: Stage::Rest, share: 1.0, ..live }
}

/// The middle value, and starts over with an empty list.
fn middle(pings: &Mutex<Vec<u32>>) -> Option<u32> {
    let mut list = std::mem::take(&mut *pings.lock().unwrap_or_else(|e| e.into_inner()));
    list.sort_unstable();
    list.get(list.len() / 2).copied()
}

/// Fills the line in one direction and returns the average speed after the warm up.
fn measure(server: &Handle, stage: Stage, pings: &Mutex<Vec<u32>>, mut step: impl FnMut(Option<f32>, f32)) -> f64 {
    let (bytes, stop) = (AtomicU64::new(0), AtomicBool::new(false));
    let start = Instant::now();
    std::thread::scope(|s| {
        for _ in 0..CONNECTIONS {
            s.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    let done = if stage == Stage::Down { download(server, &bytes, &stop) } else { upload(server, &bytes, &stop) };
                    if done.is_none() {
                        // Do not hammer a server that refuses.
                        std::thread::sleep(STEP);
                    }
                }
            });
        }
        s.spawn(|| {
            while !stop.load(Ordering::Relaxed) {
                if start.elapsed().as_secs_f64() > WARM_UP
                    && let Some(ms) = net::ping_once()
                {
                    pings.lock().unwrap_or_else(|e| e.into_inner()).push(ms);
                }
                std::thread::sleep(STEP);
            }
        });
        // Time and bytes at every step, beginning with nothing.
        let mut steps = vec![(0.0, 0u64)];
        while start.elapsed().as_secs_f64() < SECONDS {
            std::thread::sleep(STEP);
            let now = (start.elapsed().as_secs_f64(), bytes.load(Ordering::Relaxed));
            let share = (now.0 / SECONDS).min(1.0) as f32;
            if stage == Stage::Up && now.0 < 1.0 {
                // Windows takes the first megabytes at once, they have not left the PC yet.
                steps = vec![now];
                step(None, share);
                continue;
            }
            steps.push(now);
            // The last second, otherwise the number would jump around.
            step(Some(mbit(steps[steps.len().saturating_sub(6)], now) as f32), share);
        }
        stop.store(true, Ordering::Relaxed);
        let first = steps.iter().copied().find(|s| s.0 >= WARM_UP).unwrap_or_default();
        steps.last().map_or(0.0, |last| mbit(first, *last))
    })
}

fn mbit(from: (f64, u64), to: (f64, u64)) -> f64 {
    (to.1 - from.1) as f64 * 8.0 / 1e6 / (to.0 - from.0).max(0.001)
}

fn request(server: &Handle, down: bool) -> Option<Handle> {
    let path: Vec<u16> = if down { format!("/__down?bytes={REQUEST}") } else { "/__up".into() }.encode_utf16().chain([0]).collect();
    let verb = if down { w!("GET") } else { w!("POST") };
    Handle::new(unsafe { WinHttpOpenRequest(server.0, verb, path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE) })
}

/// The server takes the request, errors count as refused.
fn accepted(request: &Handle) -> Option<()> {
    let (mut status, mut size) = (0u32, 4u32);
    unsafe {
        let answered = WinHttpReceiveResponse(request.0, null_mut()) != 0;
        let read = WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&raw mut status).cast(), &mut size, null_mut()) != 0;
        (answered && read && status == 200).then_some(())
    }
}

fn download(server: &Handle, bytes: &AtomicU64, stop: &AtomicBool) -> Option<()> {
    let request = request(server, true)?;
    if unsafe { WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) } == 0 {
        return None;
    }
    accepted(&request)?;
    let mut buffer = vec![0u8; 128 * 1024];
    while !stop.load(Ordering::Relaxed) {
        let mut read = 0;
        if unsafe { WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read) } == 0 {
            return None;
        }
        if read == 0 {
            break;
        }
        bytes.fetch_add(read.into(), Ordering::Relaxed);
    }
    Some(())
}

fn upload(server: &Handle, bytes: &AtomicU64, stop: &AtomicBool) -> Option<()> {
    let request = request(server, false)?;
    if unsafe { WinHttpSendRequest(request.0, null(), 0, null(), 0, REQUEST, 0) } == 0 {
        return None;
    }
    let buffer = vec![0u8; 64 * 1024];
    let mut left = REQUEST;
    while left > 0 {
        if stop.load(Ordering::Relaxed) {
            return Some(());
        }
        let mut written = 0;
        if unsafe { WinHttpWriteData(request.0, buffer.as_ptr().cast(), left.min(buffer.len() as u32), &mut written) } == 0 || written == 0 {
            return None;
        }
        left -= written;
        bytes.fetch_add(written.into(), Ordering::Relaxed);
    }
    accepted(&request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_worked_out() {
        assert_eq!(mbit((1.0, 1_000_000), (2.0, 26_000_000)), 200.0);
        let pings = Mutex::new(vec![30, 10, 20]);
        assert_eq!((middle(&pings), middle(&pings)), (Some(20), None));
    }

    /// Uses the real line: `cargo test -- --ignored --nocapture real_line`
    #[test]
    #[ignore]
    fn real_line() {
        let steps = AtomicU64::new(0);
        let live = run(LinkKind::Lan, String::new(), |_| {
            steps.fetch_add(1, Ordering::Relaxed);
        });
        println!("{:?} {:?}, {} steps", live.stage, live.now, steps.load(Ordering::Relaxed));
        assert!(live.stage == Stage::Rest && live.now.down > 0.0 && live.now.up > 0.0);
    }
}
