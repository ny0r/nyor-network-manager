//! Monitor liveness in monotonic seconds. Never replace a still-connected worker.
pub const MAX_AGE: u64 = 12;

#[derive(Default)]
pub struct Watch {
    pub last: u64,
    attempts: usize,
    retry_at: Option<u64>,
    pub disconnected: bool,
    good: u8,
}
impl Watch {
    pub fn stale(&self, now: u64) -> bool {
        now.saturating_sub(self.last) > MAX_AGE
    }
    pub fn accept(&mut self, at: u64, now: u64) -> bool {
        if now.saturating_sub(at) > MAX_AGE || at < self.last {
            return false;
        }
        if at.saturating_sub(self.last) > MAX_AGE {
            self.good = 0;
        }
        self.last = at;
        self.good = self.good.saturating_add(1);
        if self.good >= 30 {
            self.attempts = 0;
        }
        true
    }
    pub fn disconnect(&mut self, now: u64) {
        if self.disconnected {
            return;
        }
        self.disconnected = true;
        self.good = 0;
        self.retry_at = [2, 5, 15]
            .get(self.attempts)
            .map(|delay| now.saturating_add(*delay));
    }
    pub fn countdown(&self, now: u64) -> Option<u64> {
        self.retry_at.map(|t| t.saturating_sub(now))
    }
    pub fn restart(&mut self, now: u64, manual: bool) -> bool {
        if !self.disconnected || (!manual && self.countdown(now) != Some(0)) {
            return false;
        }
        self.attempts = if manual { 0 } else { self.attempts + 1 };
        self.disconnected = false;
        self.retry_at = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_retries_and_manual_reset() {
        let mut w = Watch::default();
        for (now, delay) in [(0, 2), (3, 5), (9, 15)] {
            w.disconnect(now);
            w.disconnect(now + 1);
            assert!(!w.restart(now + delay - 1, false));
            assert!(w.restart(now + delay, false));
            assert!(!w.restart(now + delay, true));
        }
        w.disconnect(30);
        assert!(!w.restart(300, false));
        assert!(w.restart(300, true));
        w.disconnect(301);
        assert_eq!(w.countdown(301), Some(2));
    }
    #[test]
    fn ignore_sleep_backlog_and_never_duplicate_workers() {
        let mut w = Watch::default();
        assert!(w.accept(2, 2));
        assert!(w.stale(100));
        assert!(!w.accept(3, 100));
        assert!(!w.restart(100, true));
        assert!(w.accept(100, 100));
        assert!(!w.accept(99, 101));
        assert!(!w.stale(110));
    }
    #[test]
    fn sustained_recovery_rearms_budget() {
        let mut w = Watch::default();
        w.disconnect(1);
        assert!(w.restart(3, false));
        for at in 4..34 {
            assert!(w.accept(at, at));
        }
        w.disconnect(34);
        assert_eq!(w.countdown(34), Some(2));
    }
}
