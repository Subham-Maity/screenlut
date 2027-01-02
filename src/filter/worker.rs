//! The filter on one display: capture, draw, show, again. Each display has its own thread, its
//! own connection to the graphics card and its own pace.

use super::black::BlackWatch;
use super::blind::{self, Blind};
use super::capture::{self, Capture, Next};
use super::gpu::{self, is_reset, Gpu, Shape};
use super::overlay::Overlay;
use super::protected::{Advice, Judge, Sight};
use super::renderer::{is_hdr, Renderer, Scene};
use super::shared::{Shared, Worker};
use super::timing::{now, refresh_ms, GpuClock, Meter, Patience};
use super::window;
use crate::ipc::{Anchor, FromFilter, Method, Phase, Quality};
use crate::presets::{Library, Ready};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Graphics::Dxgi::IDXGIFactory1;

enum End {
    Stop,
    /// This display has to do without the filter now
    Skip,
    /// The display changed, so everything is made again
    Again,
    /// The capture gives nothing although the screen shows something
    Blind,
}

/// Capturing ends for a moment when a player goes to full screen. The last picture stays on the
/// screen for so long, because without it the normal colours would flash up.
const BRIDGE: Duration = Duration::from_millis(700);
/// The light quality waits this long between two pictures. Films have fewer than that.
const LIGHT_PAUSE: Duration = Duration::from_millis(30);
/// After a change of the display nothing touches it until it has stayed the same for so long. A
/// graphics driver that is busy with HDR can crash otherwise.
const QUIET: Duration = Duration::from_millis(1500);
/// A capture that ends this soon wasn't a good one
const SHORT: Duration = Duration::from_millis(300);
const MOST_SHORT: u32 = 3;
const LOOK_AT_DISPLAY: Duration = Duration::from_millis(250);
/// So many bad sessions one after another, and this display goes on without the filter
const MOST_TRIES: u32 = 4;
/// A session that lasted this long was a good one
const GOOD: Duration = Duration::from_secs(60);

pub fn run(name: String, shared: Arc<Shared>, me: Arc<Worker>, tell: Sender<FromFilter>) {
    let fail = |problem: String| {
        let mut stats = me.stats.lock().unwrap();
        stats.phase = Phase::Failed;
        stats.problem = problem;
    };
    let (mut tries, mut blind, mut was_reset) = (0, 0, false);
    while !shared.stop.load(Relaxed) {
        me.beat.store(shared.time(), Relaxed);
        if shared.setup.lock().unwrap().skip.contains(&name) {
            me.set(Phase::Skipped);
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        me.set(Phase::Starting);
        let began = Instant::now();
        let before = gpu::factory();
        // The other way to capture, when this one gave nothing twice
        let end = session(&name, blind >= 2, &shared, &me, &tell);
        if began.elapsed() > GOOD {
            (tries, blind) = (0, 0);
        }
        match end {
            Ok(End::Stop) => return,
            Ok(End::Skip) => continue,
            Ok(End::Again) => {}
            Ok(End::Blind) => {
                (tries, blind) = (tries + 1, blind + 1);
                if tries >= MOST_TRIES {
                    return fail("Windows gives only black pictures of this screen.".into());
                }
            }
            Err(e) if is_reset(e.code()) => {
                // A switch to HDR can do this once. Everything else is for `core` to decide.
                let moved = before.is_ok_and(|f| unsafe { !f.IsCurrent().as_bool() });
                if was_reset || !moved {
                    let _ = tell.send(FromFilter::DriverReset);
                    return;
                }
                was_reset = true;
            }
            Err(e) if capture::is_temporary(e.code()) => {
                me.set(Phase::Waiting);
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            Err(e) => {
                tries += 1;
                if tries >= MOST_TRIES {
                    return fail(e.message());
                }
            }
        }
        me.set(Phase::Waiting);
        wait_for_quiet(&name, &shared, &me);
    }
}

fn shape(name: &str) -> Option<Shape> {
    gpu::output(name).ok()??.shape().ok()
}

/// Waits until the display has stopped changing.
fn wait_for_quiet(name: &str, shared: &Shared, me: &Worker) {
    let (mut last, mut since) = (shape(name), Instant::now());
    while !shared.stop.load(Relaxed) && (last.is_none() || since.elapsed() < QUIET) {
        me.beat.store(shared.time(), Relaxed);
        std::thread::sleep(Duration::from_millis(150));
        let now = shape(name);
        if now != last {
            (last, since) = (now, Instant::now());
        }
    }
}

struct Session<'a> {
    name: &'a str,
    /// Tells when this session no longer knows the display
    factory: IDXGIFactory1,
    factory_seen: Instant,
    shared: &'a Shared,
    me: &'a Worker,
    tell: &'a Sender<FromFilter>,
    shape: Shape,
    library: Library,
    renderer: Renderer,
    capture: Box<dyn Capture>,
    opened: Instant,
    short: u32,
    blind: Blind,
    /// A new look that is being calculated, with its version
    coming: Option<(u64, Receiver<Option<Ready>>)>,
    /// The version of the look on the screen
    look: u64,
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
    name: &str,
    other_way: bool,
    shared: &Shared,
    me: &Worker,
    tell: &Sender<FromFilter>,
) -> Result<End> {
    let factory = gpu::factory()?;
    let Some(output) = gpu::output(name)? else {
        return Ok(End::Again);
    };
    let shape = output.shape()?;
    let gpu = Gpu::on(&output.adapter)?;
    let wanted = match other_way {
        true => Method::GraphicsCapture,
        false => shared.setup.lock().unwrap().method,
    };
    let capture = capture::open(&gpu, &output, &shape, wanted)?;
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
        name,
        factory,
        factory_seen: Instant::now(),
        shared,
        me,
        tell,
        shape,
        library: Library::load(),
        renderer: Renderer::new(gpu)?,
        capture,
        opened: Instant::now(),
        short: 0,
        blind: Blind::default(),
        coming: None,
        look: 0,
        overlay: None,
        scene,
        clock,
        meter: Meter::default(),
        patience: Patience::default(),
        black,
        judge: Judge::default(),
        refresh_ms: refresh_ms(name),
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
            if self.display_changed()? {
                return Ok(End::Again);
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
                    // Opening it in the middle of a change can crash the graphics driver
                    let moved = unsafe { !self.factory.IsCurrent().as_bool() };
                    if moved || !self.capture_again()? {
                        return Ok(End::Again);
                    }
                    continue;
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
            let hdr = is_hdr(&picture);
            if fresh {
                self.black
                    .picture(&mut self.renderer, &picture, &self.scene, !visible)?;
            }
            let seen = self.black.seen(self.renderer.gpu());
            let area = self.shape.area;
            let share = seen.map_or(0.0, |s| s.share);
            if self
                .blind
                .is(Instant::now(), share, || blind::bright_points(area))
            {
                return Ok(End::Blind);
            }
            let sight = Sight {
                now: Instant::now(),
                visible,
                flag,
                seen,
            };
            let advice = self.judge.look(sight, |(x, y)| {
                let along =
                    |from: i32, to: i32, part: f32| from + ((to - from) as f32 * part) as i32;
                window::at(
                    along(area.left, area.right, x),
                    along(area.top, area.bottom, y),
                )
            });
            self.update(hdr)?;
            if self
                .shared
                .setup
                .lock()
                .unwrap()
                .skip
                .iter()
                .any(|n| n == self.name)
            {
                return Ok(End::Skip);
            }
            // The first look is still being calculated, or the capture may still be empty. Until
            // that is clear, the normal picture stays.
            if self.look == 0 || (!visible && (seen.is_none() || self.blind.is_unsure())) {
                continue;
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
                if fresh || hidden || drawn_version != self.look {
                    self.rest();
                    self.show(&picture, fresh.then_some(picture_time))?;
                    drawn_version = self.look;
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

    /// Asked several times a second. Another size, place or HDR state needs a new beginning.
    fn display_changed(&mut self) -> Result<bool> {
        if self.factory_seen.elapsed() < LOOK_AT_DISPLAY {
            return Ok(false);
        }
        self.factory_seen = Instant::now();
        if unsafe { self.factory.IsCurrent() }.as_bool() {
            return Ok(false);
        }
        self.factory = gpu::factory()?;
        Ok(shape(self.name) != Some(self.shape))
    }

    /// Opens the capture once more and keeps everything else. False when the display itself is
    /// different now, or when it takes too long.
    fn capture_again(&mut self) -> Result<bool> {
        self.short = match self.opened.elapsed() < SHORT {
            true => self.short + 1,
            false => 0,
        };
        if self.short >= MOST_SHORT {
            return Ok(false);
        }
        let start = Instant::now();
        while start.elapsed() < BRIDGE && !self.shared.stop.load(Relaxed) {
            self.me.beat.store(self.shared.time(), Relaxed);
            let output = gpu::output(self.name).ok().flatten();
            let Some(output) = output.filter(|o| o.shape().is_ok_and(|s| s == self.shape)) else {
                return Ok(false);
            };
            let wanted = self.shared.setup.lock().unwrap().method;
            match capture::open(self.renderer.gpu(), &output, &self.shape, wanted) {
                Ok(new) => {
                    self.scene.rotation = new.rotation();
                    self.capture = new;
                    self.opened = Instant::now();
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
        self.take_look()?;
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
            (true, Anchor::Windows) => crate::display::white_nits(self.name).unwrap_or(203.0),
        };
        let look = setup.look(self.name, hdr).clone();
        if self.library.find(&look.filter).is_none() {
            // Saved a moment ago in the window
            self.library = Library::load();
        }
        // The film goes on with the old look until the new one is ready
        let (send, ready) = channel();
        let library = self.library.clone();
        std::thread::spawn(move || {
            let _ = send.send(library.prepare(&look));
        });
        self.coming = Some((version, ready));
        Ok(())
    }

    fn take_look(&mut self) -> Result<()> {
        let Some((version, ready)) = &self.coming else {
            return Ok(());
        };
        let Ok(ready) = ready.try_recv() else {
            return Ok(());
        };
        match ready {
            Some(ready) => {
                self.look = *version;
                self.renderer.set_look(&ready)?;
            }
            None => {
                let _ = self.tell.send(FromFilter::Failed(
                    "This filter can't be loaded. Pick another one.".into(),
                ));
            }
        }
        self.coming = None;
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
