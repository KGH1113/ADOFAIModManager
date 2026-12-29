//! The clip player. Each clip streams from its AV1 file (`stream.rs`) and keeps only the frame
//! on screen, the next one and a few queued ones. The shortcut preview loops from frame 144 of
//! its 60 Hz source, and shares this clock with the keycaps.
//!
//! A clip that cannot be decoded in time plays at half its frame rate, and when even that is
//! too much, or when the system asks for less motion, it shows its still image (`governor.rs`).
//! Nothing here blocks painting: a frame that is late leaves the one before it on screen.
use super::{
    av1::Ivf,
    governor::{Governor, Level, Verdict},
    stream::{self, Control, Feed, Item, Schedule},
    *,
};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU32, AtomicUsize, Ordering},
    },
};

/// A clip that falls this far behind its frames, because the decoder was late, waits for them
/// instead of racing through the missed ones. This also is how a window that was not drawn
/// (minimized, covered) picks up where it stopped when it is drawn again.
const LATE: f64 = 0.25;
/// A frame that goes on screen this many frame intervals after its time counts as late.
const LATE_FRAMES: f64 = 2.;
/// A preview shows this moment of the clip: where a capture lands after its default delay.
const PREVIEW: f64 = 0.3;

#[derive(Default)]
pub(super) struct Clips(HashMap<&'static str, Clock>);
#[derive(Default)]
struct Clock {
    /// When the first frame went on screen.
    started: Option<Instant>,
    wake: Option<Task<()>>,
    play: Play,
    /// Why the clip stopped playing was written to the log.
    logged: bool,
}
#[derive(Default)]
enum Play {
    #[default]
    Idle,
    Live(Box<Live>),
    /// One fixed frame: a preview, which must not depend on timing, or the still image of a
    /// clip that does not play.
    Still {
        image: Arc<RenderImage>,
        time: f64,
    },
    Unavailable,
}
struct Live {
    schedule: Schedule,
    feed: Feed,
    control: Arc<Control>,
    governor: Governor,
    /// The level is fixed from outside, for measurements.
    pinned: bool,
    /// When the first frame went on screen; the governor's clock starts there.
    born: Option<Instant>,
    /// What the paint reports about the newest frame.
    upload: Arc<Upload>,
    /// Stands in for the first frame, so that nothing is blank or spinning while it decodes.
    poster: Option<Arc<RenderImage>>,
    shown: Option<Item>,
    next: Option<Item>,
    /// The frame shown before `shown`. The atlas keeps it one more frame, so that the new
    /// frame never lands on the tile the last painted frame may still be read from.
    retired: Option<Arc<RenderImage>>,
    /// The decoder stopped. A clip is never over, so this is a failure.
    failed: bool,
    /// Not even the lowest level keeps up.
    stopped: bool,
}
/// Written by the paint, read by the next render.
#[derive(Default)]
struct Upload {
    /// Microseconds the newest frame took to reach the atlas.
    micros: AtomicU32,
    /// The image that was painted last, to tell a new one from a repaint.
    seen: AtomicUsize,
}
fn path(name: &str) -> String {
    format!("onboarding/{name}.ivf")
}
fn trim(name: &str) -> f64 {
    if name == "modSettings" {
        144. / 60.
    } else {
        0.
    }
}

impl Clips {
    pub fn retain(&mut self, step: Step, topic: usize, window: &mut Window, _cx: &mut App) {
        self.0.retain(|name, clock| {
            let keep = match step {
                Step::ModSettings => *name == "modSettings",
                Step::Element => *name == tour::CLIPS[topic],
                Step::Tuf => matches!(*name, "tuf" | "tufLite"),
                Step::Jrp => *name == "jrp",
                Step::Chatter => *name == "chatter",
                _ => false,
            };
            if !keep {
                clock.release(window);
            }
            keep
        });
    }

    /// Stops every clip and gives its painted frames back to the atlas. Called once the guide
    /// closes: its render no longer runs, so `retain` would never see the last step's clips.
    /// Whether anything was playing, so the caller knows the heap is worth trimming.
    pub fn release_all(&mut self, window: &mut Window) -> bool {
        let playing = !self.0.is_empty();
        for (_, mut clock) in self.0.drain() {
            clock.release(window);
        }
        playing
    }
}
impl Clock {
    /// Gives the frames that were painted back to the atlas and stops decoding.
    fn release(&mut self, window: &mut Window) {
        match std::mem::take(&mut self.play) {
            Play::Live(live) => {
                let live = *live;
                let painted = live.shown.into_iter().map(|item| item.image);
                for image in painted.chain(live.retired).chain(live.poster) {
                    let _ = window.drop_image(image);
                }
            }
            Play::Still { image, .. } => {
                let _ = window.drop_image(image);
            }
            Play::Idle | Play::Unavailable => {}
        }
        self.wake = None;
    }
    /// Swaps the playing clip for its still image.
    fn settle(&mut self, name: &str, why: Option<&str>, window: &mut Window, cx: &App) {
        if let Some(why) = why
            && !std::mem::replace(&mut self.logged, true)
        {
            eprintln!("Onboarding clip {name}: {why}. Showing its still image.");
        }
        self.release(window);
        self.started = None;
        self.play = match still_image(name, cx) {
            Some(image) => Play::Still {
                image,
                time: trim(name),
            },
            None => Play::Unavailable,
        };
    }
    fn open(&mut self, name: &str, offline: bool, reduced: bool, cx: &App) {
        let live_preview = stats::live_preview();
        let bytes = match cx.asset_source().load(&path(name)) {
            Ok(Some(bytes)) => bytes,
            _ => return self.settle_open(name, "the video is missing", cx),
        };
        let Some(clip) = Ivf::parse(&bytes) else {
            return self.settle_open(name, "the video is not valid AV1 in IVF", cx);
        };
        let delays = clip.delays();
        let schedule = Schedule {
            length: delays.iter().sum(),
            trim: trim(name),
        };
        self.play = if (offline && !live_preview) || delays.len() < 2 {
            let at = if offline { PREVIEW } else { 0. };
            match stream::still(&bytes, schedule, at) {
                Some(image) => Play::Still {
                    image,
                    time: schedule.time(at),
                },
                None => return self.settle_open(name, "the video does not decode", cx),
            }
        } else if reduced {
            return self.settle_open(name, "", cx);
        } else {
            let level = stats::forced().unwrap_or(Level::Full);
            let control = Control::new(level);
            let feed = stream::spawn(bytes, schedule, control.clone(), stats::slow());
            Play::Live(Box::new(Live {
                schedule,
                feed,
                control,
                governor: Governor::new(level),
                pinned: stats::forced().is_some(),
                born: None,
                upload: Arc::default(),
                poster: still_poster(name, cx),
                shown: None,
                next: None,
                retired: None,
                failed: false,
                stopped: false,
            }))
        };
    }
    /// Opens straight onto the still image. An empty reason means that is what was asked for.
    fn settle_open(&mut self, name: &str, why: &str, cx: &App) {
        if !why.is_empty() && !std::mem::replace(&mut self.logged, true) {
            eprintln!("Onboarding clip {name}: {why}. Showing its still image.");
        }
        self.play = match still_image(name, cx) {
            Some(image) => Play::Still {
                image,
                time: trim(name),
            },
            None => Play::Unavailable,
        };
    }
}
/// The clip's still image as the embedded poster, or else its first frame decoded.
fn still_image(name: &str, cx: &App) -> Option<Arc<RenderImage>> {
    still_poster(name, cx).or_else(|| {
        let bytes = cx.asset_source().load(&path(name)).ok()??;
        let schedule = Schedule {
            length: 0.,
            trim: trim(name),
        };
        stream::still(&bytes, schedule, 0.)
    })
}
fn still_poster(name: &str, cx: &App) -> Option<Arc<RenderImage>> {
    let bytes = cx
        .asset_source()
        .load(&format!("onboarding/{name}.still.webp"))
        .ok()??;
    stream::poster(&bytes)
}
impl Live {
    /// Puts every frame that is due on screen. Returns the clock, which sits at zero until the
    /// first frame arrives.
    fn advance(&mut self, name: &str, started: &mut Option<Instant>, window: &mut Window) -> f64 {
        let now = Instant::now();
        let elapsed = |started: &Option<Instant>| {
            started.map_or(0., |at| now.duration_since(at).as_secs_f64())
        };
        while !self.failed && !self.stopped {
            let item = match self.next.take() {
                Some(item) => item,
                None => match stream::poll(&mut self.feed) {
                    Ok(Some(item)) => item,
                    Ok(None) => break,
                    Err(()) => {
                        self.failed = true;
                        break;
                    }
                },
            };
            let clock = *started.get_or_insert(now);
            let at = now.duration_since(clock).as_secs_f64();
            if item.due > at {
                self.next = Some(item);
                break;
            }
            let behind = at - item.due;
            if behind > LATE {
                *started = now.checked_sub(Duration::from_secs_f64(item.due));
            }
            self.judge(name, &item, behind, now);
            if let Some(poster) = self.poster.take() {
                let _ = window.drop_image(poster);
            }
            if let Some(old) = self.shown.replace(item)
                && let Some(older) = self.retired.replace(old.image)
            {
                let _ = window.drop_image(older);
            }
        }
        elapsed(started)
    }
    /// Tells the governor what the frame that went on screen cost, and acts on its verdict.
    fn judge(&mut self, name: &str, item: &Item, behind: f64, now: Instant) {
        let level = self.governor.level();
        let upload = f64::from(self.upload.micros.load(Ordering::Relaxed)) / 1000.;
        stats::sample(name, level, item.cost, upload, behind);
        if self.pinned {
            return;
        }
        // A gap longer than `LATE` is not a slow decoder: the window was not being drawn (it
        // was still opening, minimized or covered) and the clock has just been moved on.
        let late = behind > LATE_FRAMES * level.interval() && behind <= LATE;
        let born = *self.born.get_or_insert(now);
        let at = now.duration_since(born).as_secs_f64();
        match self.governor.observe(at, item.cost + upload, late) {
            Verdict::Hold => {}
            Verdict::Down | Verdict::Up => {
                self.control.set(self.governor.level());
                stats::moved(name, self.governor.level());
            }
            Verdict::Stop => self.stopped = true,
        }
    }
}
fn frame(image: Arc<RenderImage>, upload: Option<Arc<Upload>>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let target = ObjectFit::Contain.get_bounds(bounds, image.size(0));
            let id = Arc::as_ptr(&image) as usize;
            let fresh = upload
                .as_ref()
                .is_some_and(|upload| upload.seen.swap(id, Ordering::Relaxed) != id);
            let began = Instant::now();
            let _ = w.paint_image(
                target,
                Corners::all(w.rem_size() * (11. / 16.)),
                image.clone(),
                0,
                false,
            );
            if fresh && let Some(upload) = &upload {
                let micros = began.elapsed().as_micros().min(u128::from(u32::MAX)) as u32;
                upload.micros.store(micros, Ordering::Relaxed);
                stats::presented();
            }
        },
    )
    .size_full()
}
/// The clip as an element, and its position in the video in seconds (for what is drawn on top).
pub(super) fn clip(
    s: &mut Store,
    name: &'static str,
    window: &mut Window,
    cx: &mut Context<Store>,
) -> (Div, f64) {
    let offline = s.offline();
    let reduced = s.view.onboarding.reduced || stats::reduced();
    let unavailable = s.t(if name == "modSettings" {
        "onboarding.modSettings.open"
    } else {
        "onboarding.video.unavailable"
    });
    let mut view = row()
        .justify_center()
        .size_full()
        .overflow_hidden()
        .bg(rgb(BACKGROUND));
    let mut time = 0.;
    let clock = s.view.onboarding.clips.0.entry(name).or_default();
    if matches!(clock.play, Play::Idle) {
        clock.open(name, offline, reduced, cx);
    }
    let mut wait = None;
    match &mut clock.play {
        Play::Idle => {}
        Play::Unavailable => {
            view = view.child(muted(unavailable));
        }
        Play::Still { image, time: at } => {
            time = *at;
            view = view.child(frame(image.clone(), None));
        }
        Play::Live(live) => {
            let elapsed = live.advance(name, &mut clock.started, window);
            time = live.schedule.time(elapsed);
            let why = if live.failed {
                Some("decoding stopped")
            } else if live.stopped {
                Some("this machine cannot decode it fast enough")
            } else {
                None
            };
            if reduced || why.is_some() {
                clock.settle(name, why, window, cx);
                if let Play::Still { image, time: at } = &clock.play {
                    time = *at;
                    view = view.child(frame(image.clone(), None));
                } else {
                    view = view.child(muted(unavailable));
                }
            } else {
                let shown = live.shown.as_ref().map(|item| &item.image);
                match shown.or(live.poster.as_ref()) {
                    Some(image) => {
                        view = view.child(frame(image.clone(), Some(live.upload.clone())))
                    }
                    None => view = view.child(icon("loading", 20., MUTED)),
                }
                wait = Some(
                    live.schedule
                        .wait(elapsed, live.next.as_ref().map(|n| n.due)),
                );
            }
        }
    }
    if let (Some(delay), None) = (wait, &clock.wake) {
        clock.wake = Some(cx.spawn(async move |this, cx| {
            Timer::after(Duration::from_secs_f64(delay)).await;
            let _ = this.update(cx, |s, cx| {
                if let Some(clock) = s.view.onboarding.clips.0.get_mut(name) {
                    clock.wake = None;
                    cx.notify();
                }
            });
        }));
    }
    (view, time)
}
pub(super) fn panel(width: f32, height: f32) -> Div {
    div()
        .w(u(width))
        .h(u(height))
        .overflow_hidden()
        .rounded(u(12.))
        .border_1()
        .border_color(rgba(BORDER))
}

/// Measurements and switches for trying the player out (`--features clip-stats`). Without the
/// feature, every one of these does nothing.
#[cfg(feature = "clip-stats")]
mod stats {
    use super::*;
    use std::sync::{Mutex, atomic::AtomicU64};

    static PRESENTED: AtomicU64 = AtomicU64::new(0);
    #[derive(Default)]
    struct Window {
        since: Option<Instant>,
        frames: u32,
        decode: f64,
        upload: f64,
        late: f64,
        late_max: f64,
    }
    static WINDOW: Mutex<Option<Window>> = Mutex::new(None);

    /// `AMM_CLIP_LEVEL=full|half` pins the level.
    pub fn forced() -> Option<Level> {
        match std::env::var("AMM_CLIP_LEVEL").ok()?.as_str() {
            "full" => Some(Level::Full),
            "half" => Some(Level::Half),
            _ => None,
        }
    }
    /// `AMM_CLIP_SLEEP_MS=n` makes every frame take n ms longer to decode.
    pub fn slow() -> Duration {
        let ms = std::env::var("AMM_CLIP_SLEEP_MS").ok();
        Duration::from_millis(ms.and_then(|ms| ms.parse().ok()).unwrap_or(0))
    }
    /// `AMM_CLIP_REDUCED=1` behaves as if the system asked for less motion.
    pub fn reduced() -> bool {
        std::env::var_os("AMM_CLIP_REDUCED").is_some()
    }
    /// `AMM_CLIP_LIVE=1` plays clips in an offline preview too.
    pub fn live_preview() -> bool {
        std::env::var_os("AMM_CLIP_LIVE").is_some()
    }
    pub fn presented() {
        PRESENTED.fetch_add(1, Ordering::Relaxed);
    }
    pub fn sample(name: &str, level: Level, decode: f64, upload: f64, late: f64) {
        let mut guard = WINDOW.lock().unwrap();
        let window = guard.get_or_insert_with(Window::default);
        let now = Instant::now();
        let since = *window.since.get_or_insert(now);
        window.frames += 1;
        window.decode += decode;
        window.upload += upload;
        window.late += late * 1000.;
        window.late_max = window.late_max.max(late * 1000.);
        let secs = now.duration_since(since).as_secs_f64();
        if secs >= 2. {
            let n = f64::from(window.frames);
            eprintln!(
                "clip {name} level={level:?} presented_fps={:.1} decode_ms={:.2} upload_ms={:.2} late_ms_avg={:.1} late_ms_max={:.1}",
                PRESENTED.swap(0, Ordering::Relaxed) as f64 / secs,
                window.decode / n,
                window.upload / n,
                window.late / n,
                window.late_max,
            );
            *window = Window::default();
        }
    }
    pub fn moved(name: &str, level: Level) {
        eprintln!("clip {name} level -> {level:?}");
    }
}
#[cfg(not(feature = "clip-stats"))]
mod stats {
    use super::*;
    pub fn forced() -> Option<Level> {
        None
    }
    pub fn slow() -> Duration {
        Duration::ZERO
    }
    pub fn live_preview() -> bool {
        false
    }
    pub fn reduced() -> bool {
        false
    }
    pub fn presented() {}
    pub fn sample(_: &str, _: Level, _: f64, _: f64, _: f64) {}
    pub fn moved(_: &str, _: Level) {}
}
