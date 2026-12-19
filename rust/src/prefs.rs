use crate::{matches_game, Mode};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    net::Ipv4Addr,
    path::Path,
};
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Profile {
    pub process: String,
    pub mbps: u32,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Prefs {
    /// Settings format version. Files written before versioning have none and
    /// load as version 1, then migrate forward in memory.
    #[serde(default = "legacy_schema")]
    pub schema: u32,
    #[serde(default)]
    pub layout: crate::dashboard::Layout,
    #[serde(default)]
    pub theme: usize,
    #[serde(default)]
    pub accent: Option<[u8; 3]>,
    #[serde(default)]
    pub hud: Hud,
    #[serde(default)]
    pub remember: bool,
    #[serde(default)]
    pub adaptive: bool,
    pub router: Ipv4Addr,
    pub timeout: u32,
    pub games: String,
    pub adapter: String,
    pub cap: u32,
    pub mode: Mode,
    pub profiles: Vec<Profile>,
    pub folded: bool,
    pub target: usize,
}
/// Current settings format. Bump it and add a step to `migrate` together.
pub const SCHEMA: u32 = 2;
fn legacy_schema() -> u32 {
    1
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            router: Ipv4Addr::new(192, 168, 110, 1),
            timeout: 850,
            games: "dnplayer, LDPlayer, Ld9BoxHeadless, LdVBoxHeadless".into(),
            adapter: String::new(),
            cap: 20,
            mode: Mode::Auto,
            profiles: vec![],
            folded: false,
            target: 1,
            layout: Default::default(),
            theme: 0,
            accent: None,
            hud: Hud::default(),
            remember: false,
            adaptive: false,
        }
    }
}
pub fn game_cap(profiles: &[Profile], game: Option<&str>, default: u32) -> u32 {
    profiles
        .iter()
        .find(|p| game.is_some_and(|g| matches_game(&p.process, g)))
        .map_or(default, |p| p.mbps)
}
pub fn valid_name(n: &str) -> bool {
    !n.trim().is_empty()
        && n.len() <= 128
        && !n.contains([',', ';', '/', '\\', ':'])
        && !n.chars().any(char::is_control)
        && matches_game(n, n)
}
impl Prefs {
    fn validate(&self) -> io::Result<()> {
        let ok = self.router.is_private()
            && (250..=5000).contains(&self.timeout)
            && self.games.chars().count() <= 512
            && self.adapter.len() <= 1024
            && self.target < 3
            && self.theme < 5
            && self.hud.corner < 4
            && self.hud.size <= 2
            && self.hud.color < 3
            && (10..=250).contains(&self.hud.spike_ms)
            && self.hud.inset <= 200
            && (1..=100).contains(&self.cap)
            && self.profiles.len() <= 32
            && self.profiles.iter().enumerate().all(|(i, p)| {
                valid_name(&p.process)
                    && (1..=100).contains(&p.mbps)
                    && !self.profiles[..i]
                        .iter()
                        .any(|q| matches_game(&q.process, &p.process))
            });
        if ok {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Settings out of range",
            ))
        }
    }
    /// Bring an older settings file up to `SCHEMA`, one step at a time. Each
    /// step only adds or reinterprets data and runs before validation, so a
    /// migrated file must still pass `validate`. A newer file is refused rather
    /// than guessed at, which protects settings after a rollback.
    fn migrate(mut self) -> io::Result<Self> {
        if self.schema > SCHEMA || self.schema == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Settings were written by a different version",
            ));
        }
        while self.schema < SCHEMA {
            match self.schema {
                // 1 to 2 only introduces the version field. Every earlier field
                // already defaults, so nothing needs rewriting.
                1 => self.schema = 2,
                _ => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
        Ok(self)
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        let mut data = Vec::new();
        fs::File::open(path)?.take(65537).read_to_end(&mut data)?;
        if data.len() > 65536 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let p: Self = serde_json::from_slice::<Self>(&data)?.migrate()?;
        p.validate()?;
        Ok(p)
    }
    /// Read a validated backup without modifying either settings file.
    pub fn load_backup(path: &Path) -> io::Result<Self> {
        Self::load(&path.with_extension("previous.json"))
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.validate()?;
        if self.schema != SCHEMA {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Cannot save an unsupported settings schema",
            ));
        }
        let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(dir)?;
        let mut f = tempfile::NamedTempFile::new_in(dir)?;
        f.write_all(&serde_json::to_vec_pretty(self)?)?;
        f.as_file().sync_all()?;
        if path.exists() && Self::load(path).is_ok() {
            let backup = path.with_extension("previous.json");
            let mut old = tempfile::NamedTempFile::new_in(dir)?;
            io::copy(&mut fs::File::open(path)?.take(65536), &mut old)?;
            old.as_file().sync_all()?;
            old.persist(backup)?;
        }
        f.persist(path)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("s.json");
        let mut s = Prefs::default();
        s.save(&path).unwrap();
        s.cap = 45;
        s.save(&path).unwrap();
        assert_eq!(Prefs::load(&path).unwrap(), s);
        assert_eq!(
            Prefs::load(&path.with_extension("previous.json"))
                .unwrap()
                .cap,
            20
        );
        s.target = 99;
        assert!(s.save(&path).is_err());
        assert_eq!(Prefs::load(&path).unwrap().cap, 45);
        fs::write(&path, "{").unwrap();
        assert!(Prefs::load(&path).is_err());
        assert_eq!(Prefs::load_backup(&path).unwrap().cap, 20);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{");
        fs::write(path.with_extension("previous.json"), "{").unwrap();
        assert!(Prefs::load_backup(&path).is_err());
    }
    #[test]
    fn unsupported_schema_cannot_overwrite_settings() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("s.json");
        let mut p = Prefs::default();
        p.save(&path).unwrap();
        let original = fs::read(&path).unwrap();
        p.schema = SCHEMA + 1;
        assert!(p.save(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    #[test]
    fn profiles() {
        let mut s = Prefs::default();
        s.profiles.push(Profile {
            process: "dnplayer".into(),
            mbps: 8,
        });
        assert_eq!(game_cap(&s.profiles, Some("DNPLAYER.EXE"), 20), 8);
        assert_eq!(game_cap(&s.profiles, Some("dnplayer-helper"), 20), 20);
        s.profiles.push(Profile {
            process: "DNPLAYER.exe".into(),
            mbps: 30,
        });
        assert!(s.validate().is_err());
        assert!(!valid_name("a,b"));
    }
}

#[test]
fn schema_migration_and_future_files() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("s.json");
    let mut v = serde_json::to_value(Prefs::default()).unwrap();
    v.as_object_mut().unwrap().remove("schema");
    fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
    assert_eq!(Prefs::load(&path).unwrap().schema, SCHEMA);
    for bad in [0u64, SCHEMA as u64 + 1, 4_000_000_000] {
        v["schema"] = bad.into();
        fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
        assert!(Prefs::load(&path).is_err());
    }
    let p = Prefs::default();
    p.save(&path).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(&format!("\"schema\": {SCHEMA}")));
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct Hud {
    pub corner: usize,
    pub size: usize,
    pub color: usize,
    pub hardware: bool,
    pub jitter: bool,
    pub traffic: bool,
    pub alerts: bool,
    pub spike_ms: u32,
    pub inset: u32,
    pub auto: bool,
}
impl Default for Hud {
    fn default() -> Self {
        Self {
            corner: 0,
            size: 1,
            color: 0,
            hardware: true,
            jitter: false,
            traffic: false,
            alerts: true,
            spike_ms: 40,
            inset: 20,
            auto: false,
        }
    }
}
#[test]
fn alpha2_compatible() {
    let mut v = serde_json::to_value(Prefs::default()).unwrap();
    for key in ["hud", "remember"] {
        v.as_object_mut().unwrap().remove(key);
    }
    let mut p: Prefs = serde_json::from_value(v).unwrap();
    assert_eq!(p.hud, Hud::default());
    assert!(!p.remember);
    p.hud.size = 10;
    assert!(p.validate().is_err());
}
