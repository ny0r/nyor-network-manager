#![forbid(unsafe_code)]
pub mod dashboard;
pub mod frames;
pub mod gaming;
pub mod insights;
pub mod policy;
pub mod prefs;
pub mod recovery;
pub mod rollback;
pub mod update;
use std::{collections::VecDeque, time::Duration};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Probe {
    Reply(u32),
    Timeout,
    Error,
}
#[derive(Default)]
pub struct Health {
    pub samples: VecDeque<(u64, Probe)>,
    pub sent: u64,
    pub lost: u64,
    pub errors: u64,
}
impl Health {
    pub fn add(&mut self, now: u64, p: Probe) {
        match p {
            Probe::Error => self.errors += 1,
            Probe::Reply(_) => self.sent += 1,
            Probe::Timeout => {
                self.sent += 1;
                self.lost += 1
            }
        }
        self.samples.push_back((now, p));
        while self
            .samples
            .front()
            .is_some_and(|x| now.saturating_sub(x.0) >= 300)
            || self.samples.len() > 300
        {
            self.samples.pop_front();
        }
    }
    pub fn stats(&self, n: usize) -> Stats {
        let mut s = Stats::default();
        let mut prev = None;
        for &(_, v) in self.samples.iter().rev().take(n) {
            match v {
                Probe::Reply(ms) => {
                    s.count += 1;
                    s.sum += ms as u64;
                    if let Some(last) = prev {
                        s.delta += ms.abs_diff(last) as u64;
                        s.pairs += 1
                    }
                    prev = Some(ms)
                }
                Probe::Timeout => {
                    prev = None;
                    s.count += 1;
                    s.misses += 1
                }
                Probe::Error => prev = None,
            }
        }
        s
    }
    pub fn last(&self) -> Option<Probe> {
        self.samples.back().map(|x| x.1)
    }
}
#[derive(Default)]
pub struct Stats {
    pub count: u32,
    pub misses: u32,
    sum: u64,
    delta: u64,
    pairs: u32,
}
impl Stats {
    pub fn loss(&self) -> Option<f64> {
        (self.count >= 10).then(|| 100. * self.misses as f64 / self.count as f64)
    }
    pub fn jitter(&self) -> Option<f64> {
        (self.pairs > 0).then(|| self.delta as f64 / self.pairs as f64)
    }
    pub fn score(&self) -> Option<u32> {
        let loss = self.loss()?;
        let good = self.count - self.misses;
        if good == 0 {
            return Some(0);
        }
        let avg = self.sum as f64 / good as f64;
        Some(
            (100.
                - (3. * loss + (avg - 30.).max(0.) * 0.35 + self.jitter().unwrap_or_default())
                    .round())
            .max(0.) as u32,
        )
    }
}
#[derive(PartialEq, Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Auto,
    Gaming,
    Normal,
}
pub fn matches_game(list: &str, exe: &str) -> bool {
    fn clean(s: &str) -> &str {
        let s = s.trim();
        if s.get(s.len().saturating_sub(4)..)
            .is_some_and(|v| v.eq_ignore_ascii_case(".exe"))
        {
            &s[..s.len() - 4]
        } else {
            s
        }
    }
    let target = clean(exe);
    !target.is_empty()
        && list
            .split([',', ';'])
            .any(|x| clean(x).eq_ignore_ascii_case(target))
}
pub fn limit(mode: Mode, found: bool, cap: u32) -> u32 {
    if mode == Mode::Gaming || mode == Mode::Auto && found {
        cap.clamp(1, 1000)
    } else {
        0
    }
}
pub fn cost(bytes: usize, mbps: u32) -> Duration {
    if mbps == 0 {
        Duration::ZERO
    } else {
        Duration::from_secs_f64(bytes as f64 * 8. / (mbps as f64 * 1e6))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use Probe::*;
    #[test]
    fn windows() {
        let mut h = Health::default();
        h.add(0, Timeout);
        for t in 1..=60 {
            h.add(t, Reply(11))
        }
        assert_eq!(h.stats(60).loss(), Some(0.));
        assert_eq!(h.stats(300).misses, 1);
        h.add(300, Reply(12));
        assert_eq!(h.stats(300).misses, 0);
        assert_eq!(h.lost, 1)
    }
    #[test]
    fn errors() {
        let mut h = Health::default();
        for (i, p) in [Reply(0), Reply(2), Error, Reply(70), Timeout, Reply(0)]
            .into_iter()
            .enumerate()
        {
            h.add(i as u64, p)
        }
        assert_eq!(h.stats(60).jitter(), Some(2.));
        assert_eq!((h.sent, h.errors, h.lost), (5, 1, 1));
        assert_eq!(h.stats(60).score(), None)
    }
    #[test]
    fn all_timeout() {
        let mut h = Health::default();
        for i in 0..10 {
            h.add(i, Timeout)
        }
        assert_eq!(h.stats(60).score(), Some(0))
    }
    #[test]
    fn match_names() {
        assert!(matches_game("foo; DNPlayer.exe", "dnplayer"));
        assert!(!matches_game("LDPlayer", "LDPlayerHelper.exe"));
        assert!(!matches_game(",", ""))
    }
    #[test]
    fn auto() {
        assert_eq!(limit(Mode::Auto, true, 20), 20);
        assert_eq!(limit(Mode::Auto, false, 20), 0);
        assert_eq!(limit(Mode::Normal, true, 20), 0);
        assert_eq!(limit(Mode::Gaming, false, 20), 20)
    }
    #[test]
    fn pacing() {
        assert_eq!(cost(2500000, 20), Duration::from_secs(1));
        assert_eq!(cost(16384, 0), Duration::ZERO)
    }
}
