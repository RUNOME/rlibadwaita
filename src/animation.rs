//! Values that move over time.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// Whether values arrive at once, which some people need.
static IS_STILL: AtomicBool = AtomicBool::new(false);

/// Makes everything in this program change at once instead of moving.
pub fn set_reduced_motion(is_wanted: bool) {
    IS_STILL.store(is_wanted, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    Linear,
    /// Starts fast and settles slowly.
    OutCubic,
    /// Starts and settles slowly.
    InOutCubic,
}

impl Easing {
    /// Returns how far the value has come after a share of the time.
    pub fn apply(self, time: f32) -> f32 {
        let time = time.clamp(0.0, 1.0);
        let out_cubic = |time: f32| 1.0 - (1.0 - time).powi(3);
        match self {
            Easing::Linear => time,
            Easing::OutCubic => out_cubic(time),
            Easing::InOutCubic if time < 0.5 => (time * 2.0).powi(3) / 2.0,
            Easing::InOutCubic => (1.0 + out_cubic(time * 2.0 - 1.0)) / 2.0,
        }
    }
}

/// A number on its way from one value to another.
#[derive(Clone, Copy, Debug)]
pub struct Animation {
    from: f32,
    to: f32,
    duration: Duration,
    easing: Easing,
    /// None once the value has arrived.
    start: Option<Instant>,
}

impl Animation {
    /// Creates a value at rest.
    pub fn resting_at(value: f32, duration: Duration, easing: Easing) -> Self {
        Self {
            from: value,
            to: value,
            duration,
            easing,
            start: None,
        }
    }

    /// Heads for a new value from wherever it is now.
    pub fn animate_to(&mut self, target: f32, now: Instant) {
        if self.to == target {
            return;
        }
        if IS_STILL.load(Ordering::Relaxed) {
            self.jump_to(target);
            return;
        }
        self.from = self.value(now);
        self.to = target;
        self.start = Some(now);
    }

    /// Moves to a value at once.
    pub fn jump_to(&mut self, value: f32) {
        self.from = value;
        self.to = value;
        self.start = None;
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn value(&self, now: Instant) -> f32 {
        let Some(start) = self.start else {
            return self.to;
        };
        let elapsed = now.saturating_duration_since(start);
        if elapsed >= self.duration {
            return self.to;
        }
        let share = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        self.from + (self.to - self.from) * self.easing.apply(share)
    }

    pub fn is_running(&self, now: Instant) -> bool {
        self.start
            .is_some_and(|start| now.saturating_duration_since(start) < self.duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DURATION: Duration = Duration::from_millis(200);

    #[test]
    fn every_curve_starts_at_zero_and_ends_at_one() {
        for easing in [Easing::Linear, Easing::OutCubic, Easing::InOutCubic] {
            assert_eq!(easing.apply(0.0), 0.0);
            assert_eq!(easing.apply(1.0), 1.0);
        }
    }

    #[test]
    fn a_new_target_continues_from_the_current_value() {
        let start = Instant::now();
        let mut animation = Animation::resting_at(0.0, DURATION, Easing::Linear);
        animation.animate_to(1.0, start);
        let halfway = start + DURATION / 2;
        animation.animate_to(0.0, halfway);
        assert!((animation.value(halfway) - 0.5).abs() < 0.01);
        assert_eq!(animation.value(halfway + DURATION), 0.0);
        assert!(!animation.is_running(halfway + DURATION));
    }
}
