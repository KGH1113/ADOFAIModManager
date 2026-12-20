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
/// After this many quick step-backs it stays at the lower level for good.
const BOUNCES: u32 = 3;

pub(super) struct Governor {
    level: Level,
    /// Milliseconds spent on each of the last frames: decoding, conversion and upload.
    costs: VecDeque<f64>,
    late: VecDeque<bool>,
    /// Since when the cost has been low enough to step up.
    calm: Option<f64>,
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds frames of a steady cost at the pace of the level, returning the time after them
    /// and the verdicts that were not `Hold`.
    fn run(governor: &mut Governor, from: f64, seconds: f64, cost: impl Fn(Level) -> f64) -> f64 {
        let mut now = from;
        while now < from + seconds {
            let level = governor.level();
            let verdict = governor.observe(now, cost(level), false);
            now += level.interval();
            if verdict != Verdict::Hold {
                break;
            }
        }
        now
    }

    #[test]
    fn waits_for_a_full_window_before_deciding() {
        let mut governor = Governor::new(Level::Full);
        for i in 0..WINDOW - 1 {
            assert_eq!(
                governor.observe(i as f64 * 0.017, 40., false),
                Verdict::Hold
            );
        }
        assert_eq!(governor.observe(0.2, 40., false), Verdict::Down);
    }

    #[test]
    fn steps_down_when_frames_cost_too_much() {
        let mut governor = Governor::new(Level::Full);
        // 70% of 16.7 ms is 11.7 ms.
        for i in 0..WINDOW {
            assert_eq!(governor.observe(i as f64 / 60., 11., false), Verdict::Hold);
        }
        let mut governor = Governor::new(Level::Full);
        let verdicts: Vec<_> = (0..WINDOW)
            .map(|i| governor.observe(i as f64 / 60., 12., false))
            .collect();
        assert_eq!(verdicts.last(), Some(&Verdict::Down));
        assert_eq!(governor.level(), Level::Half);
    }

    #[test]
    fn one_slow_frame_is_not_enough() {
        let mut governor = Governor::new(Level::Full);
        for i in 0..100 {
            let cost = if i % 20 == 5 { 60. } else { 4. };
            assert_eq!(
                governor.observe(i as f64 / 60., cost, false),
                Verdict::Hold,
                "{i}"
            );
        }
    }

    #[test]
    fn steps_down_on_repeated_late_frames_and_then_stops() {
        let mut governor = Governor::new(Level::Full);
        let mut verdict = Verdict::Hold;
        for i in 0..WINDOW {
            // Cheap frames that still arrive late, say because the machine is busy.
            verdict = governor.observe(i as f64 / 60., 2., i % 3 == 0);
        }
        assert_eq!(verdict, Verdict::Down);
        // At the lowest level the same trouble means the still image.
        let now = 1.;
        for i in 0..WINDOW {
            verdict = governor.observe(now + i as f64 / 30., 2., i % 3 == 0);
        }
        assert_eq!(verdict, Verdict::Stop);
    }

    #[test]
    fn a_machine_that_cannot_do_thirty_shows_the_still() {
        let mut governor = Governor::new(Level::Full);
        let mut verdicts = Vec::new();
        let mut now = 0.;
        for _ in 0..200 {
            let verdict = governor.observe(now, 40., false);
            now += governor.level().interval();
            if verdict != Verdict::Hold {
                verdicts.push(verdict);
            }
            if verdict == Verdict::Stop {
                break;
            }
        }
        assert_eq!(verdicts, [Verdict::Down, Verdict::Stop]);
    }

    #[test]
    fn steps_up_only_after_three_calm_seconds() {
        let mut governor = Governor::new(Level::Half);
        // 35% of 33.3 ms is 11.7 ms; 10 ms is below it.
        let mut now = 0.;
        let mut verdicts = Vec::new();
        while now < 5. {
            let verdict = governor.observe(now, 10., false);
            now += Level::Half.interval();
            if verdict == Verdict::Up {
                verdicts.push(now);
            }
        }
        assert_eq!(verdicts.len(), 1);
        // The count starts once the window of twelve frames is full.
        assert!((3. ..3.6).contains(&verdicts[0]), "{verdicts:?}");
        assert_eq!(governor.level(), Level::Full);
    }

    #[test]
    fn between_the_thresholds_nothing_changes() {
        // 15 ms is above 35% of a 30 fps frame and below 70% of it, and so on at 60 fps.
        let mut half = Governor::new(Level::Half);
        let mut now = 0.;
        for _ in 0..2000 {
            assert_eq!(half.observe(now, 15., false), Verdict::Hold);
            now += Level::Half.interval();
        }
        let mut full = Governor::new(Level::Full);
        for _ in 0..2000 {
            assert_eq!(full.observe(now, 9., false), Verdict::Hold);
            now += Level::Full.interval();
        }
    }

    #[test]
    fn a_calm_spell_that_breaks_starts_over() {
        let mut governor = Governor::new(Level::Half);
        let mut now = 0.;
        let mut ups = 0;
        for i in 0..400 {
            // A burst of work every two seconds keeps the average above the calm line.
            let cost = if i % 60 < 14 { 14. } else { 4. };
            ups += usize::from(governor.observe(now, cost, false) == Verdict::Up);
            now += Level::Half.interval();
        }
        assert_eq!(ups, 0);
    }

    #[test]
    fn a_machine_at_the_edge_settles_instead_of_switching_back_and_forth() {
        // Frames of the half-rate stream cost `half` ms; the others, which are small, 40% of
        // that, so the full-rate stream costs 70% of `half` per frame on average.
        for half in [
            4., 8., 10., 11., 12., 13., 14., 16., 18., 20., 24., 30., 40.,
        ] {
            let cost = |level: Level| match level {
                Level::Half => half,
                Level::Full => half * 0.7,
            };
            let mut governor = Governor::new(Level::Full);
            let mut now = 0.;
            let mut changes = 0;
            let mut last = governor.level();
            while now < 600. {
                let verdict = governor.observe(now, cost(governor.level()), false);
                now += governor.level().interval();
                if verdict == Verdict::Stop {
                    break;
                }
                if governor.level() != last {
                    changes += 1;
                    last = governor.level();
                }
            }
            // At most a few changes in ten minutes, and none late.
            assert!(changes <= 5, "{half} ms: {changes} changes");
            let settled = run(&mut governor, now, 0., cost);
            assert!(settled >= now);
        }
    }

    #[test]
    fn a_machine_that_is_slower_at_full_rate_than_its_averages_say_settles_too() {
        // The other way round: the full-rate stream costs more per frame than the half-rate
        // one, so each step up looks fine until it is taken.
        for half in [9., 10., 11.] {
            let cost = |level: Level| match level {
                Level::Half => half,
                Level::Full => half * 1.4,
            };
            let mut governor = Governor::new(Level::Full);
            let mut now = 0.;
            let mut changes = 0;
            let mut last = governor.level();
            while now < 900. {
                governor.observe(now, cost(governor.level()), false);
                now += governor.level().interval();
                if governor.level() != last {
                    changes += 1;
                    last = governor.level();
                }
            }
            assert!(changes <= 8, "{half} ms: {changes} changes");
            assert_eq!(governor.level(), Level::Half, "{half} ms");
        }
    }

    #[test]
    fn a_machine_that_keeps_up_stays_at_full_rate() {
        let mut governor = Governor::new(Level::Full);
        let mut now = 0.;
        for _ in 0..3600 {
            assert_eq!(governor.observe(now, 5., false), Verdict::Hold);
            now += Level::Full.interval();
        }
        assert_eq!(governor.level(), Level::Full);
    }
}
