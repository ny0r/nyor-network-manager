use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub compact: bool,
    pub motion: bool,
    pub widgets: [bool; 6],
    pub remember_totals: bool,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            compact: false,
            motion: true,
            widgets: [true; 6],
            remember_totals: false,
        }
    }
}
#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Usage {
    day: u64,
    pub bytes: [u64; 2],
}
impl Usage {
    pub fn add(&mut self, unix: u64, bytes: [u64; 2]) {
        let day = unix.saturating_add(8 * 3600) / 86400;
        if self.day != day {
            self.day = day;
            self.bytes = [0, 0];
        }
        for (total, n) in self.bytes.iter_mut().zip(bytes) {
            *total = total.saturating_add(n)
        }
    }
    pub fn load(path: &Path, unix: u64) -> io::Result<Self> {
        let mut data = Vec::new();
        match fs::File::open(path) {
            Ok(f) => {
                f.take(1025).read_to_end(&mut data)?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        }
        if data.len() > 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut u: Self = serde_json::from_slice(&data)?;
        u.add(unix, [0, 0]);
        Ok(u)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(parent)?;
        let mut f = tempfile::NamedTempFile::new_in(parent)?;
        f.write_all(&serde_json::to_vec(self)?)?;
        f.as_file().sync_all()?;
        f.persist(path)?;
        Ok(())
    }
}
pub fn amount(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.2} GB", bytes as f64 / 1e9)
    } else if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("{:.1} KB", bytes as f64 / 1e3)
    }
}
/// A transparent 70/30 blend of public ICMP quality and FPS relative to 60.
pub fn gaming_score(network: Option<u32>, fps: f64, pairs: usize) -> Option<u32> {
    if pairs < 10 || !fps.is_finite() || fps <= 0. {
        return None;
    }
    Some((network?.min(100) as f64 * 0.7 + fps.min(60.) * 0.5).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn midnight_in_manila() {
        let mut u = Usage::default();
        u.add(57599, [11, 20]);
        u.add(57599, [7, 4]);
        assert_eq!(u.bytes, [18, 24]);
        u.add(57600, [3, 6]);
        assert_eq!(u.bytes, [3, 6]);
    }
    #[test]
    fn private_daily_totals() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("usage.json");
        let mut u = Usage::default();
        u.add(1, [21, 8]);
        u.save(&p).unwrap();
        assert_eq!(Usage::load(&p, 2).unwrap(), u);
        assert_eq!(Usage::load(&p, 90000).unwrap().bytes, [0, 0]);
        fs::write(&p, [0; 1025]).unwrap();
        assert!(Usage::load(&p, 1).is_err());
    }
    #[test]
    fn score_requires_real_pairs() {
        assert_eq!(gaming_score(Some(100), 60., 9), None);
        assert_eq!(gaming_score(None, 60., 10), None);
        assert_eq!(gaming_score(Some(80), 30., 10), Some(71));
        assert_eq!(gaming_score(Some(100), 240., 10), Some(100));
    }
}
