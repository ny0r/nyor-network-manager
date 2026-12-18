use crate::Probe::{self, *};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pattern {
    Clear,
    Router,
    Both,
    Single,
    Local,
}
impl Pattern {
    pub fn classify(probes: [Probe; 3]) -> Self {
        match probes {
            [Error, _, _] | [_, Error, _] | [_, _, Error] => Self::Local,
            [Timeout, _, _] => Self::Router,
            [Reply(_), Timeout, Timeout] => Self::Both,
            [Reply(_), Reply(_), Reply(_)] => Self::Clear,
            _ => Self::Single,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Clear => "All three replied",
            Self::Router => "Router timeout",
            Self::Both => "Both internet targets timed out",
            Self::Single => "One internet target timed out",
            Self::Local => "Probe error",
        }
    }
    pub fn advice(self) -> &'static str {
        match self{
 Self::Clear=>"Compare the in-game ping with this window if lag continues.",
 Self::Router=>"Verify the gateway address. Compare Ethernet and Wi-Fi before changing ISP settings.",
 Self::Both=>"The router replied. Compare a quiet connection with a busy one and check the ISP link if this repeats.",
 Self::Single=>"Compare the two destinations. One host may limit ICMP replies.",
 Self::Local=>"Check the adapter, route and probe settings. Errors are separate from timeouts."
 }
    }
}
pub const KINDS: [Pattern; 5] = [
    Pattern::Clear,
    Pattern::Single,
    Pattern::Both,
    Pattern::Router,
    Pattern::Local,
];
#[derive(Default)]
pub struct Timeline(pub VecDeque<Pattern>);
impl Timeline {
    pub fn add(&mut self, p: [Probe; 3]) {
        self.0.push_back(Pattern::classify(p));
        if self.0.len() > 60 {
            self.0.pop_front();
        }
    }
    pub fn count(&self, k: Pattern) -> usize {
        self.0.iter().filter(|&&v| v == k).count()
    }
    pub fn focus(&self) -> Option<Pattern> {
        self.0
            .iter()
            .rev()
            .copied()
            .find(|v| *v != Pattern::Clear)
            .or_else(|| self.0.back().copied())
    }
}
/// Cloudflare observations sampled alongside adapter rates. Never infer an app
/// or remote game server from byte counts.
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct LatencyGroup {
    pub replies: u64,
    pub misses: u64,
    total_ms: u64,
}
impl LatencyGroup {
    fn observe(&mut self, p: Probe) {
        match p {
            Reply(ms) => {
                self.replies += 1;
                self.total_ms += u64::from(ms);
            }
            Timeout => self.misses += 1,
            Error => {}
        }
    }
    pub fn mean(self) -> Option<f64> {
        (self.replies > 0).then(|| self.total_ms as f64 / self.replies as f64)
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
    pub quiet: LatencyGroup,
    pub busy: LatencyGroup,
}
impl Comparison {
    pub fn observe(&mut self, p: Probe, rates: Option<[f64; 2]>) {
        let Some([down, up]) = rates else { return };
        if !down.is_finite() || down < 0. || !(0.0..=1.0).contains(&up) {
            return;
        }
        if down <= 1. {
            self.quiet.observe(p)
        } else if down >= 5. {
            self.busy.observe(p)
        }
    }
    pub fn delta(self) -> Option<f64> {
        if self.quiet.replies < 10 || self.busy.replies < 10 {
            return None;
        }
        Some(self.busy.mean()? - self.quiet.mean()?)
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
pub struct Session {
    pub game: String,
    pub started: u64,
    pub seconds: u64,
    pub replies: u64,
    pub misses: u64,
    pub errors: u64,
    pub total_ms: u64,
    pub peak: u32,
    pub both: u64,
    #[serde(default)]
    pub comparison: Comparison,
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl Session {
    fn add(&mut self, p: [Probe; 3]) {
        if Pattern::classify(p) == Pattern::Both {
            self.both += 1;
        }
        match p[1] {
            Reply(ms) => {
                self.replies += 1;
                self.total_ms += ms as u64;
                self.peak = self.peak.max(ms)
            }
            Timeout => self.misses += 1,
            Error => self.errors += 1,
        }
    }
}
#[derive(Default)]
pub struct Journal {
    pub saved: VecDeque<Session>,
    pub current: Option<Session>,
    path: Option<PathBuf>,
    start: u64,
    checkpoint: u64,
    pub warning: Option<String>,
}
fn load(path: &Path) -> io::Result<VecDeque<Session>> {
    let mut buf = vec![];
    fs::File::open(path)?.take(262145).read_to_end(&mut buf)?;
    if buf.len() > 262144 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let rows: VecDeque<Session> = serde_json::from_slice(&buf)?;
    if rows.len() > 100
        || rows
            .iter()
            .any(|s| s.game.len() > 1024 || s.game.chars().any(char::is_control))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(rows)
}
impl Journal {
    pub fn open(path: Option<PathBuf>) -> Self {
        let mut j = Self {
            path,
            ..Self::default()
        };
        if let Some(p) = &j.path {
            match load(p) {
                Ok(s) => j.saved = s,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(_) => {
                    j.warning =
                        Some("History unreadable. Recording paused to protect your file.".into())
                }
            }
        }
        j
    }
    fn persist(&self) -> io::Result<()> {
        let path = self.path.as_ref().ok_or(io::ErrorKind::NotFound)?;
        let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(parent)?;
        let rows: Vec<_> = self
            .current
            .iter()
            .chain(self.saved.iter())
            .take(100)
            .collect();
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&serde_json::to_vec(&rows)?)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
    pub fn flush(&mut self) {
        if self.warning.is_none() && self.persist().is_err() {
            self.warning = Some("History save failed. New sessions are only in memory.".into());
        }
    }
    pub fn update(&mut self, game: Option<&str>, at: u64, p: [Probe; 3]) {
        self.sample(game, at, p, None)
    }
    pub fn sample(&mut self, game: Option<&str>, at: u64, p: [Probe; 3], rates: Option<[f64; 2]>) {
        let changed = self.current.as_ref().map(|s| s.game.as_str()) != game;
        if changed {
            if let Some(mut s) = self.current.take() {
                s.seconds = at.saturating_sub(self.start);
                self.saved.push_front(s);
                self.saved.truncate(100);
            }
            self.start = at;
            self.current = game.map(|g| Session {
                game: g.chars().take(255).collect(),
                started: now(),
                ..Default::default()
            });
        }
        if let Some(s) = &mut self.current {
            s.seconds = at.saturating_sub(self.start);
            s.add(p);
            s.comparison.observe(p[1], rates);
        }
        if changed || self.current.is_some() && at.saturating_sub(self.checkpoint) >= 60 {
            self.checkpoint = at;
            self.flush();
        }
    }
    pub fn clear(&mut self) -> io::Result<()> {
        if let Some(p) = &self.path {
            match fs::remove_file(p) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        self.current = None;
        self.saved.clear();
        self.warning = None;
        Ok(())
    }
}
/// A Cloudflare probe anomaly is an observation, not a game or ISP diagnosis.
#[derive(Default)]
pub struct Detector {
    history: VecDeque<u32>,
    high: u8,
    missed: u8,
    last: Option<u64>,
    notified: Option<u64>,
}
impl Detector {
    pub fn observe(&mut self, at: u64, probe: Probe, threshold: u32) -> Option<String> {
        if self.last.is_some_and(|prev| at < prev || at - prev > 10) {
            *self = Self::default();
        }
        self.last = Some(at);
        let alert = match probe {
            Error => {
                self.high = 0;
                self.missed = 0;
                None
            }
            Timeout => {
                self.high = 0;
                self.missed = self.missed.saturating_add(1);
                (self.missed == 3).then(|| "Cloudflare · 3 consecutive timeouts".to_owned())
            }
            Reply(ms) => {
                self.missed = 0;
                let mut prior: Vec<_> = self.history.iter().copied().collect();
                prior.sort_unstable();
                let base = prior.get(prior.len() / 2).copied().unwrap_or(0);
                self.high = if prior.len() >= 10 && ms.saturating_sub(base) >= threshold {
                    self.high.saturating_add(1)
                } else {
                    0
                };
                self.history.push_back(ms);
                if self.history.len() > 30 {
                    self.history.pop_front();
                }
                (self.high == 2).then(|| format!("Cloudflare · {ms} ms · usual {base} ms"))
            }
        };
        if alert.is_some()
            && self
                .notified
                .is_none_or(|prev| at.saturating_sub(prev) >= 30)
        {
            self.notified = Some(at);
            alert
        } else {
            None
        }
    }
}
impl Session {
    pub fn report(&self) -> String {
        let average = if self.replies == 0 {
            "unavailable".to_string()
        } else {
            format!("{:.1} ms", self.total_ms as f64 / self.replies as f64)
        };
        let peak = if self.replies == 0 {
            "unavailable".to_string()
        } else {
            format!("{} ms", self.peak)
        };
        let delta = self.comparison.delta().map_or_else(
            || "insufficient replies".to_string(),
            |n| format!("{n:+.1} ms"),
        );
        format!("NYOR game session · {}\nDuration {}m {:02}s\nCloudflare ICMP · average {average} · peak {peak}\n{} replies · {} timeouts · {} local errors\nBoth public probes missed with router reply · {}\nBusy minus quiet · {delta} ({} busy replies, {} quiet replies)\nThese probes do not measure game server latency.",self.game,self.seconds/60,self.seconds%60,self.replies,self.misses,self.errors,self.both,self.comparison.busy.replies,self.comparison.quiet.replies)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn correlated() {
        let mut d = Timeline::default();
        d.add([Reply(1), Timeout, Timeout]);
        d.add([Timeout, Timeout, Timeout]);
        d.add([Reply(0), Error, Timeout]);
        d.add([Reply(1), Timeout, Reply(1)]);
        assert_eq!(d.count(Pattern::Both), 1);
        assert_eq!(d.focus(), Some(Pattern::Single));
        for _ in 0..60 {
            d.add([Reply(0); 3])
        }
        assert_eq!(d.focus(), Some(Pattern::Clear));
        assert_eq!(d.0.len(), 60);
    }
    #[test]
    fn switching() {
        let d = tempfile::tempdir().unwrap();
        let p = Some(d.path().join("sessions.json"));
        let mut j = Journal::open(p.clone());
        j.update(Some("A"), 1, [Reply(4); 3]);
        j.update(Some("A"), 2, [Reply(0), Timeout, Timeout]);
        j.update(Some("B"), 6, [Error; 3]);
        j.update(None, 10, [Reply(0); 3]);
        let mut j = Journal::open(p.clone());
        assert_eq!(j.saved.len(), 2);
        assert_eq!(j.saved[0].errors, 1);
        let a = &j.saved[1];
        assert_eq!(
            (a.seconds, a.misses, a.replies, a.both, a.peak),
            (5, 1, 1, 1, 4)
        );
        j.clear().unwrap();
        assert!(Journal::open(p).saved.is_empty());
    }
    #[test]
    fn corrupt() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sessions.json");
        fs::write(&p, "bad").unwrap();
        let mut j = Journal::open(Some(p.clone()));
        j.update(Some("A"), 0, [Reply(1); 3]);
        assert!(j.warning.is_some());
        assert_eq!(fs::read_to_string(p).unwrap(), "bad");
    }
}
