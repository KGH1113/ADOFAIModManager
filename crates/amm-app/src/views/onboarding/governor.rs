//! Picks how many of a clip's frames to play. The clips are encoded so that half of their
//! frames can be skipped without breaking the rest (`av1::Thinner`). A machine that cannot decode
//! 60 frames a second plays 30, and one that cannot do that either shows a still image.
//!
//! This is only the decision: pure numbers in, a verdict out, so that it can be tested without a
//! window or a clock.
use std::collections::VecDeque;

/// How much of the clip is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Level {
    /// Every frame, 60 a second.
    Full,
    /// Every other frame, 30 a second.
    Half,
}

impl Level {
    /// Seconds between two frames at this level.
    pub fn interval(self) -> f64 {
        match self {
            Self::Full => 1. / 60.,
            Self::Half => 1. / 30.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Hold,
    /// Play fewer frames.
    Down,
    /// Play more frames.
    Up,
    /// Not even the lowest level keeps up: show the still image.
    Stop,
}

/// Frames looked at when deciding.
pub(super) const WINDOW: usize = 12;
/// Step down when the average cost of a frame is above this part of the time it has.
const DOWN: f64 = 0.70;
/// Late frames among the last [`WINDOW`] that also make it step down.
const LATE: usize = 4;
/// Step up when the average cost has stayed below this part of the time a frame has...
const UP: f64 = 0.35;
/// ...for this many seconds.
const CALM: f64 = 3.;
/// Stepping down again within this many seconds of stepping up doubles the wait for the next
/// step up, so that a machine at the edge settles instead of switching back and forth.
const SETTLE: f64 = 10.;
const BACKOFF_MAX: f64 = 8.;
/// Frames in the first second of a clip are not judged: the decoder is starting up, the first
/// frame is a keyframe, and the page has just been laid out.
const WARMUP: f64 = 1.;
/// Trouble has to last this long before it moves the level down (seconds). A window that is
/// being dragged or a busy moment of the system passes sooner.
const PERSIST: f64 = 0.5;
/// ...and this long before it gives up on the video altogether.
const PERSIST_STOP: f64 = 3.;
/// After this many quick step-backs it stays at the lower level for good.
const BOUNCES: u32 = 3;

pub(super) struct Governor {
    level: Level,
    /// Milliseconds spent on each of the last frames: decoding, conversion and upload.
    costs: VecDeque<f64>,
    late: VecDeque<bool>,
    /// Since when the cost has been low enough to step up.
    calm: Option<f64>,
    /// Since when the frames have cost too much or arrived late.
    trouble: Option<f64>,
    /// When it last stepped up.
    raised: Option<f64>,
    backoff: f64,
    /// Step downs soon after a step up.
    bounces: u32,
}

impl Governor {
    pub fn new(level: Level) -> Self {
        Self {
            level,
            costs: VecDeque::new(),
            late: VecDeque::new(),
            calm: None,
            trouble: None,
            raised: None,
            backoff: 1.,
            bounces: 0,
        }
    }

    pub fn level(&self) -> Level {
        self.level
    }

    /// Takes the cost in milliseconds of the frame that just went on screen, whether it was
    /// late, and the time in seconds, and says what to do.
    pub fn observe(&mut self, now: f64, cost: f64, late: bool) -> Verdict {
        if now < WARMUP {
            return Verdict::Hold;
        }
        self.costs.push_back(cost);
        self.late.push_back(late);
        if self.costs.len() > WINDOW {
            self.costs.pop_front();
            self.late.pop_front();
        }
        if self.costs.len() < WINDOW {
            return Verdict::Hold;
        }
        let average = self.costs.iter().sum::<f64>() / WINDOW as f64;
        let budget = self.level.interval() * 1000.;
        let lates = self.late.iter().filter(|late| **late).count();
        if average > budget * DOWN || lates >= LATE {
            let since = *self.trouble.get_or_insert(now);
            let patience = if self.level == Level::Full {
                PERSIST
            } else {
                PERSIST_STOP
            };
            if now - since < patience {
                self.calm = None;
                return Verdict::Hold;
            }
            self.restart();
            if self.raised.is_some_and(|at| now - at < SETTLE) {
                self.backoff = (self.backoff * 2.).min(BACKOFF_MAX);
                self.bounces += 1;
            }
            return match self.level {
                Level::Full => {
                    self.level = Level::Half;
                    Verdict::Down
                }
                Level::Half => Verdict::Stop,
            };
        }
        self.trouble = None;
        if self.level == Level::Half
            && self.bounces < BOUNCES
            && average < budget * UP
            && lates == 0
        {
            let since = *self.calm.get_or_insert(now);
            if now - since >= CALM * self.backoff {
                self.restart();
                self.level = Level::Full;
                self.raised = Some(now);
                return Verdict::Up;
            }
        } else {
            self.calm = None;
            // A long time at one level proves it was the right one.
            if self.raised.is_some_and(|at| now - at > SETTLE * 3.) {
                self.backoff = 1.;
            }
        }
        Verdict::Hold
    }

    /// Forgets the frames seen at the old level: they say nothing about the new one.
    fn restart(&mut self) {
        self.costs.clear();
        self.late.clear();
        self.calm = None;
        self.trouble = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays frames at the pace of the governor's level for `seconds`, from the time `from`, and
    /// returns the time reached and each verdict that was not `Hold` with its time. The cost and
    /// lateness may depend on the time and the level.
    fn play(
        governor: &mut Governor,
        from: f64,
        seconds: f64,
        frame: impl Fn(f64, Level) -> (f64, bool),
    ) -> (f64, Vec<(f64, Verdict)>) {
        let mut now = from;
        let mut verdicts = Vec::new();
        while now < from + seconds {
            let level = governor.level();
            let (cost, late) = frame(now, level);
            let verdict = governor.observe(now, cost, late);
            now += level.interval();
            if verdict != Verdict::Hold {
                verdicts.push((now, verdict));
            }
            if verdict == Verdict::Stop {
                break;
            }
        }
        (now, verdicts)
    }
    fn costing(ms: f64) -> impl Fn(f64, Level) -> (f64, bool) {
        move |_, _| (ms, false)
    }

    #[test]
    fn the_first_second_is_not_judged() {
        let mut governor = Governor::new(Level::Full);
        let (end, verdicts) = play(&mut governor, 0., 1., costing(80.));
        assert!(end >= 1.);
        assert!(verdicts.is_empty());
        assert_eq!(governor.level(), Level::Full);
    }

    #[test]
    fn steps_down_when_frames_keep_costing_too_much() {
        // 70% of 16.7 ms is 11.7 ms: 11 ms is fine, 12 ms is not.
        let mut governor = Governor::new(Level::Full);
        let (_, verdicts) = play(&mut governor, 0., 20., costing(11.));
        assert!(verdicts.is_empty());
        let mut governor = Governor::new(Level::Full);
        let (_, verdicts) = play(&mut governor, 0., 20., costing(12.));
        let (at, verdict) = verdicts[0];
        assert_eq!(verdict, Verdict::Down);
        // After the warm-up, a window of frames and the patience.
        assert!((1.5..2.5).contains(&at), "{at}");
        assert_eq!(governor.level(), Level::Half);
    }

    #[test]
    fn a_short_stall_does_not_move_the_level() {
        // A window being dragged: a third of a second of slow and late frames every few
        // seconds.
        let mut governor = Governor::new(Level::Full);
        let stall = |now: f64, _| {
            if now % 4. < 0.3 {
                (60., true)
            } else {
                (4., false)
            }
        };
        let (_, verdicts) = play(&mut governor, 0., 120., stall);
        assert!(verdicts.is_empty(), "{verdicts:?}");
        assert_eq!(governor.level(), Level::Full);
    }

    #[test]
    fn steps_down_on_repeated_late_frames_and_stops_only_after_a_long_time() {
        let mut governor = Governor::new(Level::Full);
        // Cheap frames that still arrive late, say because the machine is busy.
        let late = |now: f64, _| (2., ((now * 60.) as u64).is_multiple_of(3));
        let (_, verdicts) = play(&mut governor, 0., 30., late);
        assert_eq!(verdicts.len(), 2, "{verdicts:?}");
        assert_eq!(verdicts[0].1, Verdict::Down);
        assert_eq!(verdicts[1].1, Verdict::Stop);
        // The video is only given up on after three seconds of trouble at the lowest level.
        assert!(
            verdicts[1].0 - verdicts[0].0 >= PERSIST_STOP,
            "{verdicts:?}"
        );
    }

    #[test]
    fn a_machine_that_cannot_do_thirty_shows_the_still() {
        let mut governor = Governor::new(Level::Full);
        let (_, verdicts) = play(&mut governor, 0., 60., costing(40.));
        let kinds: Vec<_> = verdicts.iter().map(|(_, verdict)| *verdict).collect();
        assert_eq!(kinds, [Verdict::Down, Verdict::Stop]);
    }

    #[test]
    fn steps_up_only_after_three_calm_seconds() {
        // 35% of 33.3 ms is 11.7 ms; 10 ms is below it.
        let mut governor = Governor::new(Level::Half);
        let (_, verdicts) = play(&mut governor, 0., 8., costing(10.));
        assert_eq!(verdicts.len(), 1, "{verdicts:?}");
        let (at, verdict) = verdicts[0];
        assert_eq!(verdict, Verdict::Up);
        // The warm-up, a window of frames and the three seconds.
        assert!((4. ..4.6).contains(&at), "{at}");
        assert_eq!(governor.level(), Level::Full);
    }

    #[test]
    fn between_the_thresholds_nothing_changes() {
        // 15 ms is above 35% of a 30 fps frame and below 70% of it, and so on at 60 fps.
        let mut half = Governor::new(Level::Half);
        let (_, verdicts) = play(&mut half, 0., 120., costing(15.));
        assert!(verdicts.is_empty());
        let mut full = Governor::new(Level::Full);
        let (_, verdicts) = play(&mut full, 0., 120., costing(9.));
        assert!(verdicts.is_empty());
    }

    #[test]
    fn a_calm_spell_that_breaks_starts_over() {
        let mut governor = Governor::new(Level::Half);
        // A burst of work every two seconds keeps the average above the calm line.
        let burst = |now: f64, _| (if now % 2. < 0.45 { 14. } else { 4. }, false);
        let (_, verdicts) = play(&mut governor, 0., 60., burst);
        assert!(verdicts.is_empty(), "{verdicts:?}");
    }

    #[test]
    fn a_machine_at_the_edge_settles_instead_of_switching_back_and_forth() {
        // Frames of the half-rate stream cost `half` ms; the others, which are small, 40% of
        // that, so the full-rate stream costs 70% of `half` per frame on average.
        for half in [
            4., 8., 10., 11., 12., 13., 14., 16., 18., 20., 24., 30., 40.,
        ] {
            let cost = move |_, level| match level {
                Level::Half => (half, false),
                Level::Full => (half * 0.7, false),
            };
            let mut governor = Governor::new(Level::Full);
            let mut now = 0.;
            let mut changes = 0;
            while now < 600. {
                let before = governor.level();
                let (end, verdicts) = play(&mut governor, now, 10., cost);
                now = end;
                changes += usize::from(governor.level() != before);
                if verdicts
                    .iter()
                    .any(|(_, verdict)| *verdict == Verdict::Stop)
                {
                    break;
                }
            }
            // At most a few changes in ten minutes.
            assert!(changes <= 5, "{half} ms: {changes} changes");
        }
    }

    #[test]
    fn a_machine_that_is_slower_at_full_rate_than_its_averages_say_settles_too() {
        // The other way round: the full-rate stream costs more per frame than the half-rate
        // one, so each step up looks fine until it is taken.
        for half in [9., 10., 11.] {
            let cost = move |_, level| match level {
                Level::Half => (half, false),
                Level::Full => (half * 1.4, false),
            };
            let mut governor = Governor::new(Level::Full);
            let mut now = 0.;
            let mut changes = 0;
            while now < 900. {
                let before = governor.level();
                now = play(&mut governor, now, 10., cost).0;
                changes += usize::from(governor.level() != before);
            }
            assert!(changes <= 8, "{half} ms: {changes} changes");
            assert_eq!(governor.level(), Level::Half, "{half} ms");
        }
    }

    #[test]
    fn a_machine_that_keeps_up_stays_at_full_rate() {
        let mut governor = Governor::new(Level::Full);
        let (_, verdicts) = play(&mut governor, 0., 120., costing(5.));
        assert!(verdicts.is_empty());
        assert_eq!(governor.level(), Level::Full);
    }
}
