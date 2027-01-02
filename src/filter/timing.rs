//! Measures what the filter costs: graphics card time, dropped pictures and delay.

use super::gpu::{made, Gpu};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::{IDXGISwapChain1, DXGI_FRAME_STATISTICS};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

pub fn frequency() -> i64 {
    static VALUE: OnceLock<i64> = OnceLock::new();
    *VALUE.get_or_init(|| {
        let mut v = 0;
        unsafe {
            let _ = QueryPerformanceFrequency(&mut v);
        }
        v.max(1)
    })
}

pub fn now() -> i64 {
    let mut v = 0;
    unsafe {
        let _ = QueryPerformanceCounter(&mut v);
    }
    v
}

pub fn ms(ticks: i64) -> f32 {
    (ticks as f64 * 1000.0 / frequency() as f64) as f32
}

/// Asks the graphics card how long it worked, without ever waiting for the answer.
struct Timer {
    valid: ID3D11Query,
    start: ID3D11Query,
    end: ID3D11Query,
    waiting: bool,
}

pub struct GpuClock {
    timers: Vec<Timer>,
    active: Option<usize>,
}

impl GpuClock {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let query = |kind| {
            let desc = D3D11_QUERY_DESC {
                Query: kind,
                MiscFlags: 0,
            };
            let mut query = None;
            unsafe { gpu.device.CreateQuery(&desc, Some(&mut query))? };
            made(query)
        };
        let timer = |_| {
            Ok(Timer {
                valid: query(D3D11_QUERY_TIMESTAMP_DISJOINT)?,
                start: query(D3D11_QUERY_TIMESTAMP)?,
                end: query(D3D11_QUERY_TIMESTAMP)?,
                waiting: false,
            })
        };
        Ok(Self {
            timers: (0..4).map(timer).collect::<Result<_>>()?,
            active: None,
        })
    }

    pub fn start(&mut self, context: &ID3D11DeviceContext) {
        self.active = self.timers.iter().position(|t| !t.waiting);
        if let Some(t) = self.active.map(|i| &self.timers[i]) {
            unsafe {
                context.Begin(&t.valid);
                context.End(&t.start);
            }
        }
    }

    pub fn stop(&mut self, context: &ID3D11DeviceContext) {
        if let Some(t) = self.active.take().map(|i| &mut self.timers[i]) {
            unsafe {
                context.End(&t.end);
                context.End(&t.valid);
            }
            t.waiting = true;
        }
    }

    /// Finished measurements in milliseconds.
    pub fn results(&mut self, context: &ID3D11DeviceContext) -> Vec<f32> {
        const DONT_FLUSH: u32 = D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32;
        let mut out = Vec::new();
        for t in self.timers.iter_mut().filter(|t| t.waiting) {
            let mut valid = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
            let (mut start, mut end) = (0u64, 0u64);
            let read = |query: &ID3D11Query, to: *mut c_void, size: usize| unsafe {
                // "Not ready yet" is also a success, so the value itself has to tell
                context
                    .GetData(query, Some(to), size as u32, DONT_FLUSH)
                    .is_ok()
            };
            let done = read(&t.valid, (&raw mut valid).cast(), size_of_val(&valid))
                && read(&t.start, (&raw mut start).cast(), 8)
                && read(&t.end, (&raw mut end).cast(), 8)
                && valid.Frequency != 0
                && start != 0
                && end != 0;
            if done {
                t.waiting = false;
                if !valid.Disjoint.as_bool() {
                    out.push(end.saturating_sub(start) as f32 * 1000.0 / valid.Frequency as f32);
                }
            }
        }
        out
    }
}

/// Collects everything over one second.
pub struct Meter {
    since: Instant,
    pictures: u32,
    missed: u32,
    gpu: Vec<f32>,
    delay: Vec<f32>,
    /// Our number for a picture, and when Windows had finished the picture it shows
    shown: VecDeque<(u32, i64)>,
    pub total: u64,
    pub total_missed: u64,
}

pub struct Second {
    pub frames_per_second: f32,
    pub missed: u32,
    pub pictures: u32,
    pub gpu_ms: f32,
    pub delay_ms: f32,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            pictures: 0,
            missed: 0,
            gpu: Vec::new(),
            delay: Vec::new(),
            shown: VecDeque::new(),
            total: 0,
            total_missed: 0,
        }
    }
}

impl Meter {
    pub fn picture(&mut self, missed: u32) {
        self.pictures += 1;
        self.missed += missed;
        self.total += 1;
        self.total_missed += missed as u64;
    }

    pub fn gpu(&mut self, times: Vec<f32>) {
        self.gpu.extend(times);
    }

    /// Called after each picture was handed to Windows.
    pub fn presented(&mut self, swap: &IDXGISwapChain1, time: i64) {
        unsafe {
            if let Ok(count) = swap.GetLastPresentCount() {
                self.shown.push_back((count, time));
            }
            let mut stats = DXGI_FRAME_STATISTICS::default();
            if swap.GetFrameStatistics(&mut stats).is_ok() {
                while let Some((count, time)) = self.shown.front().copied() {
                    if count > stats.PresentCount {
                        break;
                    }
                    self.shown.pop_front();
                    let delay = ms(stats.SyncQPCTime - time);
                    if count == stats.PresentCount && (0.0..500.0).contains(&delay) {
                        self.delay.push(delay);
                    }
                }
            }
            self.shown.truncate(64);
        }
    }

    /// The sums, once a second.
    pub fn second(&mut self) -> Option<Second> {
        let time = self.since.elapsed();
        if time < Duration::from_secs(1) {
            return None;
        }
        let out = Second {
            frames_per_second: self.pictures as f32 / time.as_secs_f32(),
            missed: self.missed,
            pictures: self.pictures,
            gpu_ms: middle(&mut self.gpu),
            delay_ms: middle(&mut self.delay),
        };
        self.since = Instant::now();
        (self.pictures, self.missed) = (0, 0);
        self.gpu.clear();
        self.delay.clear();
        Some(out)
    }
}

/// The median: one long pause doesn't change it.
fn middle(values: &mut [f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}

/// More pictures a second than any film has
const ENOUGH: u32 = 50;

/// Decides when a PC is too slow: two bad seconds in a row, and only while something moves.
#[derive(Default)]
pub struct Patience {
    bad: u32,
}

impl Patience {
    /// The light quality leaves out pictures on purpose, so there only the time counts.
    pub fn is_over(&mut self, second: &Second, light: bool) -> bool {
        let moving = second.pictures + second.missed >= 20;
        let share = second.missed as f32 / (second.pictures + second.missed).max(1) as f32;
        let slow = match light {
            true => second.gpu_ms > 25.0,
            // Another quality looks different, so only what can be seen counts. On a fast monitor
            // many pictures may be left out before anybody notices.
            false => {
                let busy = second.gpu_ms * second.pictures as f32 > 800.0;
                busy || (share > 0.25 && second.pictures < ENOUGH)
            }
        };
        if moving && slow {
            self.bad += 1;
        } else {
            self.bad = 0;
        }
        self.bad >= 2
    }

    pub fn start_again(&mut self) {
        self.bad = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn second(pictures: u32, missed: u32, gpu_ms: f32) -> Second {
        Second {
            frames_per_second: pictures as f32,
            missed,
            pictures,
            gpu_ms,
            delay_ms: 0.0,
        }
    }

    #[test]
    fn one_bad_second_is_forgiven() {
        let mut p = Patience::default();
        assert!(!p.is_over(&second(30, 30, 1.0), false));
        assert!(!p.is_over(&second(60, 0, 1.0), false));
        assert!(!p.is_over(&second(60, 0, 15.0), false));
        assert!(p.is_over(&second(60, 0, 15.0), false));
    }

    #[test]
    fn a_fast_monitor_is_no_reason_for_another_look() {
        let mut p = Patience::default();
        for _ in 0..5 {
            // 180 Hz while something big moves, and then a film
            assert!(!p.is_over(&second(90, 90, 5.0), false));
            assert!(!p.is_over(&second(24, 0, 8.0), false));
        }
    }

    #[test]
    fn the_light_quality_may_leave_pictures_out() {
        let mut p = Patience::default();
        for _ in 0..5 {
            assert!(!p.is_over(&second(30, 30, 8.0), true));
        }
        assert!(!p.is_over(&second(30, 30, 30.0), true));
        assert!(p.is_over(&second(30, 30, 30.0), true));
    }

    #[test]
    fn a_still_screen_is_never_slow() {
        let mut p = Patience::default();
        for _ in 0..5 {
            assert!(!p.is_over(&second(2, 3, 50.0), false));
        }
    }

    #[test]
    fn middle_ignores_one_long_pause() {
        assert_eq!(middle(&mut [1.0, 2.0, 400.0]), 2.0);
        assert_eq!(middle(&mut []), 0.0);
    }
}
