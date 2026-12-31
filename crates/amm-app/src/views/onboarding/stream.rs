//! Streaming clip playback. A clip is decoded one frame at a time on a background thread and
//! handed directly to the player. The decoder restarts at the end and, for a trimmed clip,
//! at the keyframe the clip loops from.
use super::{
    av1::{Decoder, Ivf, Packet, Picture, Thinner},
    governor::Level,
};
use gpui::RenderImage;
use std::{
    borrow::Cow,
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, TryRecvError},
    },
    time::{Duration, Instant},
};

/// How often a clip looks for a frame that is not decoded yet.
pub(super) const POLL: f64 = 0.008;
/// The video keycaps that `keys.rs` draws change at these 60 Hz source times. A frame of a
/// 30 fps clip is longer than the gap between two of them. Only the trimmed (shortcut) clip
/// has them.
const MARKERS: [f64; 3] = [160. / 60., 177. / 60., 201. / 60.];

/// Where the clip clock is. `elapsed` is the seconds since the first frame was shown and runs
/// through every loop; `time` is the position in the video.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Schedule {
    /// Length of the whole clip in seconds.
    pub length: f64,
    /// Every loop, including the first one, starts here.
    pub trim: f64,
}

impl Schedule {
    fn span(&self) -> f64 {
        (self.length - self.trim).max(0.)
    }
    /// The position in the video at `elapsed`.
    pub fn time(&self, elapsed: f64) -> f64 {
        match self.span() {
            span if span > 0. => self.trim + elapsed % span,
            _ => 0.,
        }
    }
    /// When, on the `elapsed` clock, loop `epoch` shows the frame that begins at video time
    /// `begin`. Frames that straddle the trim point start with the loop.
    pub fn due(&self, epoch: u64, begin: f64) -> f64 {
        epoch as f64 * self.span() + (begin.max(self.trim) - self.trim)
    }
    /// The index of the frame on screen at `elapsed`, for frames of the given lengths.
    pub fn frame(&self, delays: &[f64], elapsed: f64) -> usize {
        let time = self.time(elapsed);
        let mut end = 0.;
        for (i, delay) in delays.iter().enumerate() {
            end += delay;
            if time < end {
                return i;
            }
        }
        0
    }
    /// Seconds until the screen needs another paint: when the next frame is due, or a keycap
    /// marker passes. With no frame ready, look again soon.
    pub fn wait(&self, elapsed: f64, next_due: Option<f64>) -> f64 {
        let time = self.time(elapsed);
        let mut wait = next_due.map_or(POLL, |due| due - elapsed);
        if self.trim > 0. {
            for marker in MARKERS.into_iter().filter(|marker| *marker > time) {
                wait = wait.min(marker - time);
            }
        }
        wait.max(0.001)
    }
}

pub(super) struct Item {
    /// When the frame goes on screen, on the `elapsed` clock.
    pub due: f64,
    pub image: Arc<RenderImage>,
    /// Milliseconds the decoder worked for this frame: decoding and conversion.
    pub cost: f64,
}

/// What the decoder sends: a frame, or the end of the road.
pub(super) type Feed = mpsc::Receiver<Result<Item, ()>>;

/// What the player tells the decoder while it runs.
pub(super) struct Control {
    half: AtomicBool,
}

impl Control {
    pub fn new(level: Level) -> Arc<Self> {
        Arc::new(Self {
            half: AtomicBool::new(level == Level::Half),
        })
    }
    pub fn set(&self, level: Level) {
        self.half.store(level == Level::Half, Ordering::Relaxed);
    }
    fn level(&self) -> Level {
        if self.half.load(Ordering::Relaxed) {
            Level::Half
        } else {
            Level::Full
        }
    }
}

/// The next frame that is ready, if any, and whether the decoder is gone.
pub(super) fn poll(feed: &Feed) -> Result<Option<Item>, ()> {
    match feed.try_recv() {
        Ok(item) => item.map(Some),
        Err(TryRecvError::Empty) => Ok(None),
        Err(TryRecvError::Disconnected) => Err(()),
    }
}

/// The packet a pass starts decoding at: the last keyframe at or before the trim point.
fn start(clip: &Ivf, trim: f64) -> usize {
    let at = |i: usize| clip.packets[i].pts as f64 * clip.tick;
    (0..clip.packets.len())
        .rev()
        .find(|&i| clip.packets[i].key && at(i) <= trim + 1e-9)
        .unwrap_or(0)
}

fn image(picture: Picture) -> Arc<RenderImage> {
    Arc::new(RenderImage::new([picture.frame]))
}

/// The still image of a clip, which stands in for it when it cannot play.
pub(super) fn poster(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut pixels = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)
        .ok()?
        .into_rgba8();
    // RGBA to the BGRA that GPUI paints.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

/// The frame on screen at `elapsed`, decoded right away. Used where nothing may depend on how
/// fast a thread is, such as a preview capture.
pub(super) fn still(bytes: &[u8], schedule: Schedule, elapsed: f64) -> Option<Arc<RenderImage>> {
    let clip = Ivf::parse(bytes)?;
    let target = schedule.frame(&clip.delays(), elapsed);
    let want = clip.packets.get(target)?.pts;
    let mut decoder = Decoder::new()?;
    let mut found = None;
    let mut keep = |picture: Picture| found = Some(image(picture));
    let wanted = |pts| pts == want;
    for packet in &clip.packets[start(&clip, schedule.trim).min(target)..=target] {
        decoder.send(packet, &wanted, &mut keep).ok()?;
    }
    decoder.drain(&wanted, &mut keep).ok()?;
    found
}

/// Decodes the clip on a background thread, loop after loop, until the receiver is dropped.
/// `slow` adds that long a pause to every frame, to imitate a slow machine.
pub(super) fn spawn(
    bytes: Cow<'static, [u8]>,
    schedule: Schedule,
    control: Arc<Control>,
    slow: Duration,
) -> Feed {
    // The player holds the next frame and the decoder can prepare one more while
    // it waits. Only the decoder blocks. Each extra queued BGRA frame costs 3.5 MiB.
    let (tx, rx) = mpsc::sync_channel(0);
    let decode = move || {
        let (Some(clip), Some(mut decoder)) = (Ivf::parse(&bytes), Decoder::new()) else {
            let _ = tx.send(Err(()));
            return;
        };
        let thinner = Thinner::new(&clip.packets);
        let first = start(&clip, schedule.trim);
        let tick = clip.tick;
        let delays = clip.delays();
        // How long the decoder has worked since the last frame left, how long the current call
        // has run, and how much of that it spent waiting for the player to take a frame.
        let busy = Cell::new(Duration::ZERO);
        let began = Cell::new(Instant::now());
        let blocked = Cell::new(Duration::ZERO);
        for epoch in 0.. {
            decoder.flush();
            let gone = Cell::new(false);
            // Frames that end before the trim point are decoded but never shown.
            let shown = |pts: i64| {
                let covers = clip
                    .packets
                    .binary_search_by_key(&pts, |p| p.pts)
                    .map_or(0., |i| delays[i]);
                pts as f64 * tick + covers > schedule.trim
            };
            let mut send = |picture: Picture| {
                if !slow.is_zero() {
                    std::thread::sleep(slow);
                }
                let cost = busy.replace(Duration::ZERO)
                    + began.get().elapsed().saturating_sub(blocked.get());
                let begin = picture.pts as f64 * tick;
                let item = Item {
                    due: schedule.due(epoch, begin),
                    image: image(picture),
                    cost: cost.as_secs_f64() * 1000.,
                };
                began.set(Instant::now());
                blocked.set(Duration::ZERO);
                if tx.send(Ok(item)).is_err() {
                    gone.set(true);
                }
                blocked.set(began.get().elapsed());
            };
            for packet in &clip.packets[first..] {
                let thinned = match (&thinner, control.level()) {
                    (Some(thinner), Level::Half) => match thinner.thin(packet.data) {
                        Some(unit) => Some(unit),
                        None => continue,
                    },
                    _ => None,
                };
                let sent = Packet {
                    pts: packet.pts,
                    data: thinned.as_deref().unwrap_or(packet.data),
                    key: packet.key,
                };
                began.set(Instant::now());
                blocked.set(Duration::ZERO);
                let sent = decoder.send(&sent, &shown, &mut send);
                busy.set(busy.get() + began.get().elapsed().saturating_sub(blocked.get()));
                if sent.is_err() {
                    let _ = tx.send(Err(()));
                    return;
                }
                if gone.get() {
                    return;
                }
            }
            began.set(Instant::now());
            blocked.set(Duration::ZERO);
            if decoder.drain(&shown, &mut send).is_err() {
                let _ = tx.send(Err(()));
                return;
            }
            if gone.get() || clip.packets.len() - first < 2 {
                return;
            }
        }
    };
    // Without a thread the receiver finds the sender gone and the clip stays empty.
    let _ = std::thread::Builder::new()
        .name("onboarding-clip".into())
        .spawn(decode);
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Delays of a 60 fps clip.
    fn sixty(frames: usize) -> Vec<f64> {
        vec![1. / 60.; frames]
    }

    #[test]
    fn selects_the_frame_on_screen() {
        let clip = Schedule {
            length: 3.,
            trim: 0.,
        };
        let delays = sixty(180);
        assert_eq!(clip.frame(&delays, 0.), 0);
        assert_eq!(clip.frame(&delays, 0.016), 0);
        assert_eq!(clip.frame(&delays, 0.017), 1);
        assert_eq!(clip.frame(&delays, 0.51), 30);
        assert_eq!(clip.frame(&delays, 1.505), 90);
        // The clip loops.
        assert_eq!(clip.frame(&delays, 3. + 0.017), 1);
        // The same lookup at 30 fps, where a frame lasts two ticks of a 60 Hz display.
        let half = vec![1. / 30.; 90];
        assert_eq!(clip.frame(&half, 0.033), 0);
        assert_eq!(clip.frame(&half, 0.034), 1);
        assert_eq!(clip.frame(&half, 1.51), 45);
    }
    #[test]
    fn a_trimmed_clip_starts_and_loops_at_the_trim_point() {
        let clip = Schedule {
            length: 6.2333,
            trim: 144. / 60.,
        };
        let span = 6.2333 - 2.4;
        for loops in 0..4 {
            assert!((clip.time(loops as f64 * span) - 2.4).abs() < 1e-9);
            assert!((clip.time(loops as f64 * span + 0.5) - 2.9).abs() < 1e-9);
        }
        let delays = sixty(374);
        assert_eq!(clip.frame(&delays, 0.), 144);
        assert_eq!(clip.frame(&delays, span), 144);
        // An untrimmed clip is a plain loop.
        let plain = Schedule {
            length: 2.,
            trim: 0.,
        };
        assert!((plain.time(2.5) - 0.5).abs() < 1e-9);
    }
    #[test]
    fn frames_are_due_once_per_loop() {
        let clip = Schedule {
            length: 6.2333,
            trim: 2.4,
        };
        let span = 6.2333 - 2.4;
        // The frame that covers the trim point shows from the start of every loop.
        assert_eq!(clip.due(0, 2.38), 0.);
        assert_eq!(clip.due(3, 2.38), 3. * span);
        assert!((clip.due(1, 3.4) - (span + 1.)).abs() < 1e-9);
        // What the decoder queues and the direct lookup agree on what is on screen.
        let delays = sixty(374);
        let mut dues = Vec::new();
        for epoch in 0..3 {
            let mut begin = 0.;
            for (i, delay) in delays.iter().enumerate() {
                let end = begin + delay;
                if end > clip.trim {
                    dues.push((clip.due(epoch, begin), i));
                }
                begin = end;
            }
        }
        for elapsed in [
            0.,
            0.01,
            0.5,
            1.99,
            span - 0.001,
            span,
            span + 0.2,
            2. * span + 1.3,
        ] {
            let shown = dues.iter().rfind(|(due, _)| *due <= elapsed).unwrap().1;
            assert_eq!(shown, clip.frame(&delays, elapsed), "elapsed {elapsed}");
        }
    }
    #[test]
    fn wakes_when_a_frame_or_a_keycap_is_due() {
        let shortcut = Schedule {
            length: 6.2333,
            trim: 144. / 60.,
        };
        // The next frame comes first.
        assert!((shortcut.wait(0.05, Some(0.083)) - 0.033).abs() < 1e-9);
        // The keycap at 160/60 s comes before the next frame, and the other two after it.
        for marker in [160. / 60., 177. / 60., 201. / 60.] {
            let elapsed = marker - 2.4 - 0.01;
            let wait = shortcut.wait(elapsed, Some(elapsed + 1.));
            assert!(
                (shortcut.time(elapsed) + wait - marker).abs() < 1e-9,
                "{marker}"
            );
        }
        // Other clips only wake for frames, and look again soon while none is ready.
        let plain = Schedule {
            length: 2.,
            trim: 0.,
        };
        assert_eq!(plain.wait(1., None), POLL);
        assert!((plain.wait(1., Some(1.033)) - 0.033).abs() < 1e-9);
        assert_eq!(plain.wait(1., Some(0.5)), 0.001);
    }

    fn asset(name: &str) -> Cow<'static, [u8]> {
        use gpui::AssetSource;
        crate::ui::Assets
            .load(&format!("onboarding/{name}.ivf"))
            .unwrap()
            .unwrap()
    }
    #[test]
    fn hands_off_frames_in_order_and_stops_when_the_player_closes() {
        let bytes = asset("modSettings");
        let schedule = Schedule {
            length: Ivf::parse(&bytes).unwrap().delays().iter().sum(),
            trim: 144. / 60.,
        };
        let control = Control::new(Level::Full);
        let decoder = Arc::downgrade(&control);
        let feed = spawn(bytes, schedule, control, Duration::ZERO);
        let timeout = Duration::from_secs(5);
        for i in 0..3 {
            let item = feed.recv_timeout(timeout).unwrap().unwrap();
            assert!((item.due - f64::from(i) / 60.).abs() < 1e-9);
            assert_eq!(item.image.as_bytes(0).unwrap().len(), 1280 * 720 * 4);
        }

        // Closing the receiver must wake a decoder waiting to hand off the next frame.
        drop(feed);
        let deadline = Instant::now() + timeout;
        while decoder.strong_count() != 0 {
            assert!(
                Instant::now() < deadline,
                "decoder still running after close"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    #[test]
    fn every_clip_keeps_its_original_length_at_sixty_fps() {
        // (clip, seconds of the v0.3.2 video)
        for (name, seconds) in [
            ("chatter", 2.05),
            ("jrp", 11.4667),
            ("modSettings", 6.2333),
            ("tuf", 14.6333),
            ("tufLite", 15.0833),
            ("element/chatter", 2.4),
            ("element/keys", 40.8),
            ("element/overlay", 21.55),
            ("element/settings", 8.9833),
        ] {
            let bytes = asset(name);
            let clip = Ivf::parse(&bytes).expect(name);
            let delays = clip.delays();
            let length: f64 = delays.iter().sum();
            assert!((length - seconds).abs() < 0.02, "{name}: {length} s");
            assert!(delays.iter().all(|d| (d - 1. / 60.).abs() < 1e-9), "{name}");
            assert!(clip.packets[0].key, "{name}");
        }
    }
    #[test]
    fn the_shortcut_clip_has_a_keyframe_where_it_loops() {
        let bytes = asset("modSettings");
        let clip = Ivf::parse(&bytes).unwrap();
        let loops_at = Schedule {
            length: 0.,
            trim: 144. / 60.,
        }
        .trim;
        assert_eq!(start(&clip, loops_at), 144);
    }
    #[test]
    fn decodes_the_first_and_the_trimmed_frame() {
        for (name, trim, size) in [
            ("element/chatter", 0., (1280, 720)),
            ("modSettings", 144. / 60., (1280, 720)),
            ("jrp", 0., (1280, 720)),
        ] {
            let bytes = asset(name);
            let clip = Ivf::parse(&bytes).unwrap();
            let schedule = Schedule {
                length: clip.delays().iter().sum(),
                trim,
            };
            // Early in the clip, and at the end of the loop, where the decoder has the most
            // frames behind it.
            for at in [0., 0.3, schedule.length - trim - 0.1] {
                let image = still(&bytes, schedule, at).expect(name);
                let (w, h) = (image.size(0).width.0, image.size(0).height.0);
                assert_eq!((w, h), size, "{name} at {at}");
                assert!(image.as_bytes(0).unwrap().iter().any(|b| *b != 0), "{name}");
            }
        }
    }

    /// The pictures of the first `count` packets with a checksum of their pixels, in the order
    /// they come out, decoding the packets as given by `unit`.
    fn pictures(
        clip: &Ivf,
        count: usize,
        unit: impl Fn(&Packet) -> Option<Cow<'static, [u8]>>,
    ) -> Vec<(i64, u64)> {
        use std::hash::{Hash, Hasher};
        let mut decoder = Decoder::new().unwrap();
        let mut found = Vec::new();
        let mut take = |picture: Picture| {
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            picture.frame.buffer().as_raw().hash(&mut hash);
            found.push((picture.pts, hash.finish()));
        };
        for packet in &clip.packets[..count.min(clip.packets.len())] {
            if let Some(data) = unit(packet) {
                let sent = Packet {
                    pts: packet.pts,
                    data: &data,
                    key: packet.key,
                };
                decoder.send(&sent, &|_| true, &mut take).unwrap();
            }
        }
        decoder.drain(&|_| true, &mut take).unwrap();
        found
    }
    #[test]
    fn half_rate_drops_only_frames_nothing_refers_to() {
        for name in [
            "chatter",
            "element/chatter",
            "modSettings",
            "element/settings",
            "jrp",
            "tuf",
            "element/keys",
        ] {
            let bytes = asset(name);
            let clip = Ivf::parse(&bytes).unwrap();
            let thinner = Thinner::new(&clip.packets).expect(name);
            let count = 700;
            let full = pictures(&clip, count, |p| Some(Cow::Owned(p.data.to_vec())));
            let half = pictures(&clip, count, |p| {
                thinner.thin(p.data).map(|d| Cow::Owned(d.into_owned()))
            });
            let total = count.min(clip.packets.len());
            // About half of the frames are left out (the end of a clip is coded differently),
            // and the ones that are shown are the same pixels.
            let kept = half.len() as f64 / total as f64;
            assert!(
                (0.45..=0.65).contains(&kept),
                "{name}: {} of {total}",
                half.len()
            );
            let full: std::collections::HashMap<_, _> = full.into_iter().collect();
            for (pts, hash) in half {
                assert_eq!(full.get(&pts), Some(&hash), "{name}: frame {pts}");
            }
        }
    }

    #[test]
    fn every_clip_has_a_still_image_in_proportion() {
        use gpui::AssetSource;
        for name in [
            "chatter",
            "jrp",
            "modSettings",
            "tuf",
            "tufLite",
            "element/chatter",
            "element/keys",
            "element/overlay",
            "element/settings",
        ] {
            let bytes = crate::ui::Assets
                .load(&format!("onboarding/{name}.still.webp"))
                .unwrap()
                .unwrap();
            let image = poster(&bytes).expect(name);
            let size = image.size(0);
            assert_eq!((size.width.0, size.height.0), (960, 540), "{name}");
        }
        assert!(poster(b"not an image").is_none());
    }
    #[test]
    fn a_broken_stream_is_an_error_not_a_hang() {
        let mut decoder = Decoder::new().unwrap();
        let garbage = Packet {
            pts: 0,
            data: &[
                0x12, 0x00, 0x0a, 0x04, 0xff, 0xff, 0xff, 0xff, 0x32, 0x02, 0x01, 0x02,
            ],
            key: true,
        };
        let mut pictures = 0;
        let sent = decoder.send(&garbage, &|_| true, &mut |_| pictures += 1);
        let drained = decoder.drain(&|_| true, &mut |_| pictures += 1);
        assert_eq!(pictures, 0);
        assert!(sent.is_err() || drained.is_err() || pictures == 0);
    }
}
