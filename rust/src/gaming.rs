//! Local-only adaptive pacing and paired performance readings.
use crate::Probe;
use std::collections::VecDeque;

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum Stage {
    #[default]
    Full,
    Reduced,
    Paused,
}
impl Stage {
    pub fn title(self) -> &'static str {
        match self {
            Self::Full => "Configured limit",
            Self::Reduced => "Half speed",
            Self::Paused => "Paused for latency",
        }
    }
}

#[derive(Default)]
pub struct Guard {
    pub stage: Stage,
    history: VecDeque<u32>,
    last: Option<u64>,
    elevated: u8,
    severe: u8,
    missed: u8,
    pub stable: u8,
}
impl Guard {
    pub fn baseline(&self) -> Option<u32> {
        if self.history.len() < 10 {
            return None;
        }
        let mut values: Vec<_> = self.history.iter().copied().collect();
        values.sort_unstable();
        Some(values[values.len() / 2])
    }
    pub fn rate(&self, base: u32) -> u32 {
        if self.stage == Stage::Full {
            base
        } else {
            base.div_ceil(2)
        }
    }
    pub fn observe(&mut self, at: u64, probes: [Probe; 3], threshold: u32) {
        use Probe::*;
        if self.last.is_some_and(|last| at < last || at - last > 10) {
            // Do not count missing rounds toward recovery.
            self.elevated = 0;
            self.severe = 0;
            self.stable = 0;
            self.missed = 0;
            if self.stage == Stage::Full {
                self.history.clear()
            }
        }
        self.last = Some(at);
        let baseline = self.baseline();
        let both = matches!(probes, [Reply(_), Timeout, Timeout]);
        self.missed = if both {
            self.missed.saturating_add(1)
        } else {
            0
        };
        let delta = match (baseline, probes[1]) {
            (Some(normal), Reply(ms)) => Some(ms.saturating_sub(normal)),
            _ => None,
        };
        let high = delta.is_some_and(|d| d >= threshold);
        let severe = delta.is_some_and(|d| d >= threshold.saturating_mul(2));
        self.elevated = if high {
            self.elevated.saturating_add(1)
        } else {
            0
        };
        self.severe = if severe {
            self.severe.saturating_add(1)
        } else {
            0
        };
        let stable =
            matches!(probes[1], Reply(_)) && delta.is_none_or(|d| d < threshold.div_ceil(2));
        self.stable = if self.stage != Stage::Full && stable {
            self.stable.saturating_add(1)
        } else {
            0
        };
        // Never train the baseline on sustained spikes.
        if self.stage == Stage::Full && !high {
            if let Reply(ms) = probes[1] {
                self.history.push_back(ms);
                if self.history.len() > 30 {
                    self.history.pop_front();
                }
            }
        }
        if self.severe >= 3 || self.missed >= 3 {
            self.stage = Stage::Paused;
        } else if self.elevated >= 2 && self.stage == Stage::Full {
            self.stage = Stage::Reduced;
        } else if self.stable >= 5 {
            self.stage = if self.stage == Stage::Paused {
                Stage::Reduced
            } else {
                Stage::Full
            };
            self.stable = 0;
        }
    }
}

#[derive(Default)]
pub struct Performance {
    samples: VecDeque<Option<(f64, f64)>>,
}
#[derive(Default)]
pub struct Summary {
    pub count: usize,
    pub fps: f64,
    pub ping: f64,
    pub correlation: Option<f64>,
}
impl Performance {
    pub fn add(&mut self, fps: Option<f64>, ping: Probe) {
        let pair = match (fps, ping) {
            (Some(f), Probe::Reply(p)) if f.is_finite() && f > 0. && f <= 10000. => {
                Some((f, p as f64))
            }
            _ => None,
        };
        self.samples.push_back(pair);
        if self.samples.len() > 60 {
            self.samples.pop_front();
        }
    }
    pub fn summary(&self) -> Summary {
        let mut s = Summary::default();
        let (mut xx, mut yy, mut xy) = (0., 0., 0.);
        for &(x, y) in self.samples.iter().flatten() {
            let (dx, dy) = (x - s.fps, y - s.ping);
            s.count += 1;
            s.fps += dx / s.count as f64;
            s.ping += dy / s.count as f64;
            xx += dx * (x - s.fps);
            yy += dy * (y - s.ping);
            xy += dx * (y - s.ping);
        }
        if s.count >= 10 && xx > 0. && yy > 0. {
            s.correlation = Some((xy / (xx * yy).sqrt()).clamp(-1., 1.));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Probe::*;
    #[test]
    fn cap_then_pause_and_recover_in_steps() {
        let mut g = Guard::default();
        for t in 0..10 {
            g.observe(t, [Reply(12); 3], 40);
        }
        g.observe(10, [Reply(92); 3], 40);
        assert_eq!(g.rate(20), 20);
        g.observe(11, [Reply(92); 3], 40);
        assert_eq!(g.rate(20), 10);
        assert_eq!(g.rate(1), 1);
        assert_eq!(g.rate(0), 0);
        g.observe(12, [Reply(92); 3], 40);
        assert_eq!(g.stage, Stage::Paused);
        for t in 13..17 {
            g.observe(t, [Reply(11); 3], 40);
        }
        g.observe(17, [Error; 3], 40);
        for t in 18..22 {
            g.observe(t, [Reply(11); 3], 40);
        }
        assert_eq!(g.stage, Stage::Paused);
        g.observe(22, [Reply(11); 3], 40);
        assert_eq!(g.stage, Stage::Reduced);
        for t in 23..28 {
            g.observe(t, [Reply(12); 3], 40);
        }
        assert_eq!(g.stage, Stage::Full);
    }
    #[test]
    fn only_dual_timeouts_with_router_reply_pause() {
        let mut g = Guard::default();
        for t in 0..10 {
            g.observe(t, [Reply(1), Timeout, Reply(11)], 40);
        }
        for t in 10..15 {
            g.observe(t, [Timeout; 3], 40);
        }
        assert_eq!(g.stage, Stage::Full);
        for t in 15..18 {
            g.observe(t, [Reply(1), Timeout, Timeout], 40);
        }
        assert_eq!(g.stage, Stage::Paused);
        for t in 18..22 {
            g.observe(t, [Reply(10); 3], 40);
        }
        g.observe(50, [Reply(10); 3], 40);
        assert_eq!(g.stable, 1);
        assert_eq!(g.stage, Stage::Paused);
    }
    #[test]
    fn pairs_expire_and_constant_values_have_no_correlation() {
        let mut p = Performance::default();
        for i in 0..9 {
            p.add(Some(60. - i as f64), Reply(10 + i));
        }
        p.add(Some(f64::NAN), Reply(10));
        p.add(Some(40.), Timeout);
        assert!(p.summary().correlation.is_none());
        p.add(Some(51.), Reply(19));
        assert_eq!(p.summary().count, 10);
        assert!((p.summary().correlation.unwrap() + 1.).abs() < 1e-8);
        for i in 0..60 {
            p.add(Some(60.), Reply(i));
        }
        assert!(p.summary().correlation.is_none());
        assert_eq!(p.summary().count, 60);
        for _ in 0..60 {
            p.add(None, Error);
        }
        assert_eq!(p.summary().count, 0);
    }
    #[test]
    fn sustained_load_never_trains_away_the_pause() {
        let mut g = Guard::default();
        for t in 0..30 {
            g.observe(t, [Reply(12); 3], 40);
        }
        for t in 30..10000 {
            g.observe(t, [Reply(150); 3], 40);
        }
        assert_eq!(g.baseline(), Some(12));
        assert_eq!(g.stage, Stage::Paused);
        assert_eq!(g.history.len(), 30);
    }
}
