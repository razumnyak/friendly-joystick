//! Timing policy and bounded telemetry for the input engine.
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub fn disabled(value: &bool) -> bool {
    !*value
}

const IDLE_AFTER: Duration = Duration::from_secs(2);
const IDLE_HZ: u16 = 125;

#[derive(Default)]
pub struct IdleRate {
    since: Option<Instant>,
}
impl IdleRate {
    pub fn reset(&mut self) {
        self.since = None;
    }
    /// Reduce the rate only when the caller confirms that all inputs and outputs are idle.
    pub fn target(
        &mut self,
        now: Instant,
        maximum: u16,
        enabled: bool,
        idle: bool,
        paused: bool,
    ) -> u16 {
        let maximum = maximum.max(1);
        if paused {
            self.reset();
            return maximum.min(IDLE_HZ);
        }
        if !enabled || !idle {
            self.reset();
            return maximum;
        }
        let since = *self.since.get_or_insert(now);
        if now.saturating_duration_since(since) >= IDLE_AFTER {
            maximum.min(IDLE_HZ)
        } else {
            maximum
        }
    }
}

/// Maintain a deadline without running a burst of catch-up iterations after an overrun.
#[derive(Default)]
pub struct Pacer {
    deadline: Option<Instant>,
    hz: u16,
}
impl Pacer {
    pub fn finish(&mut self, started: Instant, finished: Instant, hz: u16) -> (Duration, bool) {
        let hz = hz.max(1);
        let period = Duration::from_nanos(1_000_000_000 / u64::from(hz));
        let base = if self.hz == hz {
            self.deadline.unwrap_or(started)
        } else {
            started
        };
        self.hz = hz;
        let deadline = base + period;
        if finished >= deadline {
            self.deadline = Some(finished);
            (Duration::ZERO, true)
        } else {
            self.deadline = Some(deadline);
            (deadline.duration_since(finished), false)
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Metrics {
    pub target_hz: u16,
    pub loop_p95_us: u32,
    pub loop_p99_us: u32,
    pub route_p95_us: u32,
    pub output_p95_us: u32,
    pub interval_p95_us: u32,
    pub overruns: u32,
    pub reports_per_second: u32,
    pub samples: u32,
}
const CAPACITY: usize = 256;
struct Samples {
    values: [u32; CAPACITY],
    next: usize,
    len: usize,
}
impl Default for Samples {
    fn default() -> Self {
        Self {
            values: [0; CAPACITY],
            next: 0,
            len: 0,
        }
    }
}
impl Samples {
    fn push(&mut self, value: Duration) {
        self.values[self.next] = micros(value);
        self.next = (self.next + 1) % CAPACITY;
        self.len = (self.len + 1).min(CAPACITY);
    }
    fn sorted(&self) -> [u32; CAPACITY] {
        let mut values = self.values;
        values[..self.len].sort_unstable();
        values
    }
    fn percentile(&self, sorted: &[u32; CAPACITY], p: usize) -> u32 {
        if self.len == 0 {
            return 0;
        }
        sorted[(self.len * p).div_ceil(100).saturating_sub(1)]
    }
    fn clear(&mut self) {
        self.next = 0;
        self.len = 0;
    }
}
pub fn micros(value: Duration) -> u32 {
    value.as_micros().min(u128::from(u32::MAX)) as u32
}

/// Keep the last 256 samples of each one-second window. No heap allocation in the timing path.
pub struct Window {
    since: Instant,
    previous_start: Option<Instant>,
    ticks: u32,
    overruns: u32,
    reports: u32,
    work: Samples,
    route: Samples,
    output: Samples,
    interval: Samples,
}
impl Window {
    pub fn new(now: Instant) -> Self {
        Self {
            since: now,
            previous_start: None,
            ticks: 0,
            overruns: 0,
            reports: 0,
            work: Samples::default(),
            route: Samples::default(),
            output: Samples::default(),
            interval: Samples::default(),
        }
    }
    pub fn record(
        &mut self,
        start: Instant,
        end: Instant,
        route: Duration,
        output: Duration,
        reports: u8,
        overrun: bool,
        target_hz: u16,
    ) -> Option<(u32, Metrics)> {
        if let Some(previous) = self.previous_start.replace(start) {
            self.interval
                .push(start.saturating_duration_since(previous));
        }
        self.work.push(end.saturating_duration_since(start));
        self.route.push(route);
        self.output.push(output);
        self.ticks = self.ticks.saturating_add(1);
        self.reports = self.reports.saturating_add(u32::from(reports));
        self.overruns = self.overruns.saturating_add(overrun as u32);
        let elapsed = end.saturating_duration_since(self.since);
        if elapsed < Duration::from_secs(1) {
            return None;
        }
        let work = self.work.sorted();
        let route = self.route.sorted();
        let output = self.output.sorted();
        let interval = self.interval.sorted();
        let rate = |count: u32| (f64::from(count) / elapsed.as_secs_f64()).round() as u32;
        let result = (
            rate(self.ticks),
            Metrics {
                target_hz,
                loop_p95_us: self.work.percentile(&work, 95),
                loop_p99_us: self.work.percentile(&work, 99),
                route_p95_us: self.route.percentile(&route, 95),
                output_p95_us: self.output.percentile(&output, 95),
                interval_p95_us: self.interval.percentile(&interval, 95),
                overruns: self.overruns,
                reports_per_second: rate(self.reports),
                samples: self.ticks,
            },
        );
        self.since = end;
        self.ticks = 0;
        self.overruns = 0;
        self.reports = 0;
        self.work.clear();
        self.route.clear();
        self.output.clear();
        self.interval.clear();
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_configuration_keeps_fixed_rate() {
        let config = crate::Config::default();
        let json = serde_json::to_value(config).unwrap();
        assert!(json.get("adaptive_polling").is_none());
        let restored: crate::Config = serde_json::from_value(json).unwrap();
        assert!(!restored.adaptive_polling);
        assert_eq!(restored.poll_hz, 250);
    }
    #[test]
    fn idle_rate_is_opt_in_and_restores_on_input() {
        let mut rate = IdleRate::default();
        let t = Instant::now();
        assert_eq!(rate.target(t, 500, true, true, false), 500);
        assert_eq!(rate.target(t + IDLE_AFTER, 500, true, true, false), 125);
        assert_eq!(rate.target(t + IDLE_AFTER, 500, true, false, false), 500);
        assert_eq!(
            rate.target(t + 2 * IDLE_AFTER, 500, false, true, false),
            500
        );
        assert_eq!(rate.target(t, 60, true, true, true), 60);
    }
    #[test]
    fn pacer_drops_missed_deadlines() {
        let mut p = Pacer::default();
        let t = Instant::now();
        assert_eq!(
            p.finish(t, t + Duration::from_millis(1), 250),
            (Duration::from_millis(3), false)
        );
        let late = t + Duration::from_millis(12);
        assert_eq!(
            p.finish(t + Duration::from_millis(4), late, 250),
            (Duration::ZERO, true)
        );
        assert_eq!(
            p.finish(late, late + Duration::from_millis(1), 250),
            (Duration::from_millis(3), false)
        );
    }
    #[test]
    fn timing_window_reports_bounded_percentiles() {
        let t = Instant::now();
        let mut w = Window::new(t);
        let mut last = None;
        for i in 0..250 {
            let start = t + Duration::from_millis(i * 4);
            last = w.record(
                start,
                start + Duration::from_millis(4),
                Duration::from_micros(10),
                Duration::from_micros(20),
                1,
                false,
                250,
            );
        }
        let (hz, m) = last.unwrap();
        assert_eq!(hz, 250);
        assert_eq!(m.route_p95_us, 10);
        assert_eq!(m.loop_p99_us, 4000);
        assert_eq!(m.reports_per_second, 250);
    }
}
