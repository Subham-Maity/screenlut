//! The filter on one display: capture, draw, show, again. Each display has its own thread, its
//! own connection to the graphics card and its own pace.

use super::black::BlackWatch;
use super::capture::{self, Capture, Next};
use super::gpu::{self, is_reset, Gpu, Output, Shape};
use super::overlay::Overlay;
use super::protected::{Advice, Judge, Sight};
use super::renderer::{is_hdr, Renderer, Scene};
use super::timing::{now, GpuClock, Meter, Patience};
use super::window;
use crate::ipc::{Anchor, FromFilter, Phase, Quality, Setup, Stats};
use crate::presets::Library;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Result, HSTRING};
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};

/// What the main thread and the workers share.
pub struct Shared {
    setup: Mutex<Arc<Setup>>,
    version: AtomicU64,
    pub stop: AtomicBool,
    started: Instant,
}

impl Shared {
    pub fn new(setup: Setup) -> Self {
        Self {
            setup: Mutex::new(Arc::new(setup)),
            version: AtomicU64::new(1),
            stop: AtomicBool::new(false),
            started: Instant::now(),
        }
    }

    pub fn change(&self, setup: Setup) {
        *self.setup.lock().unwrap() = Arc::new(setup);
        self.version.fetch_add(1, Relaxed);
    }

    fn time(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
}

/// One worker as the main thread sees it.
pub struct Worker {
    beat: AtomicU64,
    pub stats: Mutex<Stats>,
}

impl Worker {
    pub fn new(display: &str) -> Self {
        Self {
            beat: AtomicU64::new(0),
            stats: Mutex::new(Stats {
                display: display.into(),
                ..Default::default()
            }),
        }
    }

    /// Frozen for too long? Starting and waiting may take longer than drawing.
    pub fn is_stuck(&self, shared: &Shared) -> bool {
        let most = match self.stats.lock().unwrap().phase {
            Phase::Failed => return false,
            Phase::Starting | Phase::Waiting => 6000,
            // A busy graphics card can take a moment, and starting again would be seen
            _ => 1500,
        };
        shared.time().saturating_sub(self.beat.load(Relaxed)) > most
    }

    fn set(&self, phase: Phase) {
        self.stats.lock().unwrap().phase = phase;
    }
}

enum End {
    Stop,
    /// The display changed, so everything is made again
    Again,
}

/// Capturing ends for a moment when a player goes to full screen. The last picture stays on the
/// screen for so long, because without it the normal colours would flash up.
const BRIDGE: Duration = Duration::from_millis(700);
/// The light quality waits this long between two pictures. Films have fewer than that.
const LIGHT_PAUSE: Duration = Duration::from_millis(30);

pub fn run(output: Output, shared: Arc<Shared>, me: Arc<Worker>, tell: Sender<FromFilter>) {
    while !shared.stop.load(Relaxed) {
        me.beat.store(shared.time(), Relaxed);
        if shared.setup.lock().unwrap().skip.contains(&output.name) {
            me.set(Phase::Skipped);
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        me.set(Phase::Starting);
        match session(&output, &shared, &me, &tell) {
            Ok(End::Stop) => return,
            Ok(End::Again) => me.set(Phase::Waiting),
            Err(e) if is_reset(e.code()) => {
                let _ = tell.send(FromFilter::DriverReset);
                return;
            }
            Err(e) if capture::is_temporary(e.code()) => {
                me.set(Phase::Waiting);
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => {
                let mut stats = me.stats.lock().unwrap();
                stats.phase = Phase::Failed;
                stats.problem = e.message();
                return;
            }
        }
    }
}

struct Session<'a> {
    output: &'a Output,
    shared: &'a Shared,
    me: &'a Worker,
    tell: &'a Sender<FromFilter>,
    shape: Shape,
    library: Library,
    renderer: Renderer,
    capture: Box<dyn Capture>,
    /// Made with the first picture, because its format decides
    overlay: Option<Overlay>,
    scene: Scene,
    clock: GpuClock,
    meter: Meter,
    patience: Patience,
    black: BlackWatch,
    judge: Judge,
    refresh_ms: f32,
    version: u64,
    /// The processor does the graphics too
    shared_memory: bool,
    /// The automatic quality found out that this PC is too slow for the full one
    tired: bool,
    drawn: Instant,
}

fn session(
    output: &Output,
    shared: &Shared,
    me: &Worker,
    tell: &Sender<FromFilter>,
) -> Result<End> {
    let shape = output.shape()?;
    let gpu = Gpu::on(&output.adapter)?;
    let wanted = shared.setup.lock().unwrap().method;
    let capture = capture::open(&gpu, output, &shape, wanted)?;
    let clock = GpuClock::new(&gpu)?;
    let black = BlackWatch::new(&gpu)?;
    let shared_memory = gpu.shares_memory();
    let area = shape.area;
    let scene = Scene {
        width: (area.right - area.left) as u32,
        height: (area.bottom - area.top) as u32,
        rotation: capture.rotation(),
        split: false,
        anchor: 0.0,
        peak: shape.peak_nits,
    };
    Session {
        output,
        shared,
        me,
        tell,
        shape,
        library: Library::load(),
        renderer: Renderer::new(gpu)?,
        capture,
        overlay: None,
        scene,
        clock,
        meter: Meter::default(),
        patience: Patience::default(),
        black,
        judge: Judge::default(),
        refresh_ms: refresh_ms(&output.name),
        version: 0,
        shared_memory,
        tired: false,
        drawn: Instant::now(),
    }
    .run()
}

impl Session<'_> {
    fn run(mut self) -> Result<End> {
        let mut picture_time = 0;
        let mut drawn_version = 0;
        let mut raised = Instant::now();
        loop {
            self.me.beat.store(self.shared.time(), Relaxed);
            if self.shared.stop.load(Relaxed) {
                return Ok(End::Stop);
            }
            if let Some(overlay) = &mut self.overlay {
                overlay.read_messages();
                overlay.wait(100);
            }
            let mut fresh = false;
            let mut flag = None;
            let visible = self.overlay.as_ref().is_some_and(Overlay::is_visible);
            match self.capture.next(50, visible)? {
                Next::Lost => {
                    if !self.capture_again()? {
                        return Ok(End::Again);
                    }
                }
                Next::Nothing => {}
                Next::Picture {
                    time,
                    missed,
                    protected,
                } => {
                    fresh = true;
                    flag = Some(protected);
                    picture_time = time;
                    self.meter.picture(missed);
                }
            }
            let Some(picture) = self.capture.texture().cloned() else {
                continue;
            };
            if fresh {
                self.black
                    .picture(&mut self.renderer, &picture, &self.scene, !visible)?;
            }
            let sight = Sight {
                now: Instant::now(),
                visible,
                flag,
                seen: self.black.seen(self.renderer.gpu()),
            };
            let area = self.shape.area;
            let advice = self.judge.look(sight, |(x, y)| {
                let along =
                    |from: i32, to: i32, part: f32| from + ((to - from) as f32 * part) as i32;
                window::at(
                    along(area.left, area.right, x),
                    along(area.top, area.bottom, y),
                )
            });
            self.update(is_hdr(&picture))?;
            if self
                .shared
                .setup
                .lock()
                .unwrap()
                .skip
                .contains(&self.output.name)
            {
                return Ok(End::Again);
            }

            if advice != Advice::Show {
                if let Some(overlay) = &mut self.overlay {
                    overlay.hide();
                }
                if let Advice::Aside(phase) = advice {
                    self.me.set(phase);
                }
            } else {
                let hidden = self.overlay.as_ref().is_none_or(|o| !o.is_visible());
                if fresh || hidden || drawn_version != self.version {
                    self.rest();
                    self.show(&picture, fresh.then_some(picture_time))?;
                    drawn_version = self.version;
                    self.me.set(Phase::Running);
                }
            }
            if raised.elapsed() > Duration::from_millis(500) {
                raised = Instant::now();
                if let Some(overlay) = &self.overlay {
                    overlay.stay_on_top();
                }
            }
            let times = self.clock.results(&self.renderer.gpu().context);
            self.meter.gpu(times);
            self.report();
        }
    }

    /// Opens the capture once more and keeps everything else. False when the display itself is
    /// different now, or when it takes too long.
    fn capture_again(&mut self) -> Result<bool> {
        let start = Instant::now();
        while start.elapsed() < BRIDGE && !self.shared.stop.load(Relaxed) {
            self.me.beat.store(self.shared.time(), Relaxed);
            // Old descriptions of a display don't follow changes
            let output = gpu::outputs()?
                .into_iter()
                .find(|o| o.name == self.output.name);
            let Some(output) = output else {
                return Ok(false);
            };
            let shape = output.shape()?;
            if shape.area != self.shape.area || shape.hdr != self.shape.hdr {
                return Ok(false);
            }
            let wanted = self.shared.setup.lock().unwrap().method;
            match capture::open(self.renderer.gpu(), &output, &shape, wanted) {
                Ok(new) => {
                    self.scene.rotation = new.rotation();
                    self.capture = new;
                    self.shape = shape;
                    return Ok(true);
                }
                Err(e) if capture::is_temporary(e.code()) => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(false)
    }

    /// Keeps the light quality at a pace that is enough for films.
    fn rest(&mut self) {
        if self.renderer.light {
            let pause = LIGHT_PAUSE.saturating_sub(self.drawn.elapsed());
            if !pause.is_zero() {
                std::thread::sleep(pause);
            }
        }
        self.drawn = Instant::now();
    }

    fn show(
        &mut self,
        picture: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
        time: Option<i64>,
    ) -> Result<()> {
        if self.overlay.is_none() {
            let hdr = self.scene.anchor > 0.0;
            self.overlay = Some(Overlay::new(self.renderer.gpu(), self.shape.area, hdr)?);
        }
        let Some(overlay) = &mut self.overlay else {
            return Ok(());
        };
        let context = self.renderer.gpu().context.clone();
        self.clock.start(&context);
        self.renderer
            .draw(picture, overlay.target(), &self.scene, self.meter.total)?;
        self.clock.stop(&context);
        overlay.present()?;
        if let Some(time) = time {
            self.meter.presented(overlay.swap(), time.min(now()));
        }
        Ok(())
    }

    /// Takes over new settings. The look depends on whether the picture is HDR.
    fn update(&mut self, hdr: bool) -> Result<()> {
        let version = self.shared.version.load(Relaxed);
        if version == self.version {
            return Ok(());
        }
        self.version = version;
        let setup = Arc::clone(&self.shared.setup.lock().unwrap());
        self.scene.split = setup.split;
        self.renderer.light = match setup.quality {
            Quality::Light => true,
            Quality::Automatic => self.shared_memory || self.tired,
            Quality::Full | Quality::Basic => false,
        };
        self.scene.anchor = match (hdr, setup.anchor) {
            (false, _) => 0.0,
            (true, Anchor::Film) => 203.0,
            (true, Anchor::Windows) => {
                crate::display::white_nits(&self.output.name).unwrap_or(203.0)
            }
        };
        let look = setup.look(&self.output.name, hdr);
        if self.library.find(&look.filter).is_none() {
            // Saved a moment ago in the window
            self.library = Library::load();
        }
        match self.library.prepare(look) {
            Some(ready) => self.renderer.set_look(&ready)?,
            None => {
                let _ = self.tell.send(FromFilter::Failed(
                    "This filter can't be loaded. Pick another one.".into(),
                ));
            }
        }
        Ok(())
    }

    fn report(&mut self) {
        let Some(second) = self.meter.second() else {
            return;
        };
        let light = self.renderer.light;
        if self.patience.is_over(&second, self.refresh_ms, light) {
            self.patience.start_again();
            if light {
                let _ = self.tell.send(FromFilter::Slow);
            } else {
                (self.renderer.light, self.tired) = (true, true);
            }
        }
        let mut stats = self.me.stats.lock().unwrap();
        stats.hdr = self.scene.anchor > 0.0;
        stats.method = self.capture.method();
        stats.frames_per_second = second.frames_per_second;
        stats.frames = self.meter.total;
        stats.dropped = self.meter.total_missed;
        if second.pictures > 0 {
            stats.gpu_ms = second.gpu_ms;
            stats.delay_ms = second.delay_ms;
        }
        stats.light = self.renderer.light;
    }
}

fn refresh_ms(display: &str) -> f32 {
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    let known =
        unsafe { EnumDisplaySettingsW(&HSTRING::from(display), ENUM_CURRENT_SETTINGS, &mut mode) };
    if known.as_bool() && mode.dmDisplayFrequency > 1 {
        1000.0 / mode.dmDisplayFrequency as f32
    } else {
        1000.0 / 60.0
    }
}
