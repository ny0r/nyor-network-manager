//! Replace the application file with a rollback path.
//!
//! Order of operations: record a pending marker, copy settings, move the current
//! file aside, move the staged file into place. A new version must call
//! `confirm` once it has started healthily. If the marker is still present on a
//! later start, `recover` restores the previous file and settings.
//!
//! The staged file must already be verified by the caller. Nothing here launches
//! a program. A new version that crashes before it can call `recover` is not
//! rolled back automatically, so the previous file is kept beside it for a
//! manual restore.
use crate::update::UpdateError;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq)]
pub enum Recovery {
    /// No update was pending.
    Clean,
    /// An unconfirmed update was undone.
    RolledBack,
    /// An unconfirmed update was found but no previous file exists.
    NoPrevious,
}

pub struct Install {
    pub dir: PathBuf,
    pub current: String,
    pub previous: String,
    pub marker: String,
    /// Settings file to snapshot before an update and restore on rollback.
    pub settings: Option<PathBuf>,
}
impl Install {
    pub fn standard(dir: &Path, settings: Option<PathBuf>) -> Self {
        Self {
            dir: dir.to_owned(),
            current: "nyor.exe".into(),
            previous: "nyor.previous.exe".into(),
            marker: "update.pending".into(),
            settings,
        }
    }
    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Reserved install names must be single, ordinary file-name components.
    /// Public fields are validated on every operation because callers can mutate them.
    fn validate_layout(&self) -> io::Result<()> {
        fn valid_name(name: &str) -> bool {
            let mut components = Path::new(name).components();
            matches!(components.next(), Some(std::path::Component::Normal(_)))
                && components.next().is_none()
                && !name.is_empty()
        }

        if !valid_name(&self.current)
            || !valid_name(&self.previous)
            || !valid_name(&self.marker)
            || self.current == self.previous
            || self.current == self.marker
            || self.previous == self.marker
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid or conflicting reserved update filename",
            ));
        }

        let dir_meta = fs::symlink_metadata(&self.dir)?;
        if !dir_meta.file_type().is_dir() || dir_meta.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "install path must be a real directory",
            ));
        }

        for name in [&self.current, &self.previous, &self.marker] {
            match fs::symlink_metadata(self.path(name)) {
                Ok(meta) if meta.file_type().is_symlink() || !meta.file_type().is_file() => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "reserved update path must be a regular file",
                    ));
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    fn snapshot(&self) -> Option<PathBuf> {
        self.settings
            .as_ref()
            .map(|p| p.with_extension("preupdate.json"))
    }
    pub fn pending(&self) -> bool {
        self.validate_layout().is_ok() && self.path(&self.marker).is_file()
    }

    /// Swap `staged` in as the current file. `staged` must sit in the install
    /// directory so that every step is a same-volume rename.
    pub fn apply(&self, staged: &Path, version: &str) -> Result<(), UpdateError> {
        self.validate_layout()?;
        if self.pending() {
            return Err(UpdateError::Io("previous update is not confirmed".into()));
        }
        if staged.parent() != Some(self.dir.as_path()) || !staged.is_file() {
            return Err(UpdateError::Io(
                "staged file is not in the install folder".into(),
            ));
        }
        let (current, previous, marker) = (
            self.path(&self.current),
            self.path(&self.previous),
            self.path(&self.marker),
        );
        if staged == current || staged == previous || staged == marker {
            return Err(UpdateError::Io("reserved update path".into()));
        }
        let staged_meta = fs::symlink_metadata(staged)?;
        if !staged_meta.file_type().is_file() || staged_meta.file_type().is_symlink() {
            return Err(UpdateError::Io("staged file must be a regular file".into()));
        }
        if previous.exists() {
            return Err(UpdateError::Io("previous rollback file already exists".into()));
        }
        if !current.is_file() {
            return Err(UpdateError::Io("current file is missing".into()));
        }
        if let (Some(src), Some(snap)) = (&self.settings, self.snapshot()) {
            if src.is_file() {
                copy_atomic(src, &snap)?;
            }
        }
        fs::write(&marker, version.as_bytes())?;
        let swap = || -> io::Result<()> {
            fs::rename(&current, &previous)?;
            if let Err(e) = fs::rename(staged, &current) {
                let _ = fs::rename(&previous, &current);
                return Err(e);
            }
            Ok(())
        };
        if let Err(e) = swap() {
            if current.is_file() {
                let _ = fs::remove_file(&marker);
            }
            return Err(e.into());
        }
        Ok(())
    }

    /// Call after the new version has started and drawn its window.
    pub fn confirm(&self) -> Result<(), UpdateError> {
        self.validate_layout()?;
        match fs::remove_file(self.path(&self.marker)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Call early at every start. Undoes an update that was never confirmed.
    pub fn recover(&self) -> Result<Recovery, UpdateError> {
        self.validate_layout()?;
        let marker = self.path(&self.marker);
        if !marker.exists() {
            return Ok(Recovery::Clean);
        }
        let previous = self.path(&self.previous);
        if !previous.is_file() {
            fs::remove_file(&marker)?;
            return Ok(Recovery::NoPrevious);
        }
        if let (Some(dst), Some(snap)) = (&self.settings, self.snapshot()) {
            if snap.is_file() {
                copy_atomic(&snap, dst)?;
            }
        }
        fs::rename(&previous, self.path(&self.current))?;
        fs::remove_file(&marker)?;
        Ok(Recovery::RolledBack)
    }
}

fn copy_atomic(from: &Path, to: &Path) -> io::Result<()> {
    let dir = to.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    io::copy(&mut fs::File::open(from)?, &mut tmp)?;
    tmp.as_file().sync_all()?;
    tmp.persist(to).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (tempfile::TempDir, Install) {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("nyor.exe"), b"old").unwrap();
        fs::write(d.path().join("settings.json"), b"{\"v\":1}").unwrap();
        let i = Install::standard(d.path(), Some(d.path().join("settings.json")));
        (d, i)
    }
    fn stage(d: &tempfile::TempDir) -> PathBuf {
        let p = d.path().join("nyor.new");
        fs::write(&p, b"new").unwrap();
        p
    }
    fn read(d: &tempfile::TempDir, n: &str) -> String {
        fs::read_to_string(d.path().join(n)).unwrap()
    }
    #[test]
    fn unconfirmed_update_rolls_back_files_and_settings() {
        let (d, i) = setup();
        i.apply(&stage(&d), "1.9.0").unwrap();
        assert_eq!(read(&d, "nyor.exe"), "new");
        assert_eq!(read(&d, "nyor.previous.exe"), "old");
        assert!(i.pending());
        fs::write(d.path().join("settings.json"), b"{\"v\":2}").unwrap();
        assert_eq!(i.recover().unwrap(), Recovery::RolledBack);
        assert_eq!(read(&d, "nyor.exe"), "old");
        assert_eq!(read(&d, "settings.json"), "{\"v\":1}");
        assert!(!i.pending());
        assert_eq!(i.recover().unwrap(), Recovery::Clean);
    }
    #[test]
    fn failed_settings_restore_preserves_rollback_file() {
        let (d, i) = setup();
        i.apply(&stage(&d), "1.9.0").unwrap();
        fs::remove_file(d.path().join("settings.json")).unwrap();
        fs::create_dir(d.path().join("settings.json")).unwrap();
        assert!(i.recover().is_err());
        assert!(i.pending());
        assert_eq!(read(&d, "nyor.previous.exe"), "old");
        fs::remove_dir(d.path().join("settings.json")).unwrap();
        assert_eq!(i.recover().unwrap(), Recovery::RolledBack);
        assert_eq!(read(&d, "settings.json"), "{\"v\":1}");
    }
    #[test]
    fn confirmed_update_is_kept() {
        let (d, i) = setup();
        i.apply(&stage(&d), "1.9.0").unwrap();
        i.confirm().unwrap();
        i.confirm().unwrap();
        assert_eq!(i.recover().unwrap(), Recovery::Clean);
        assert_eq!(read(&d, "nyor.exe"), "new");
        assert_eq!(read(&d, "nyor.previous.exe"), "old");
    }
    #[test]
    fn failed_swap_changes_nothing() {
        let (d, i) = setup();
        let missing = d.path().join("nyor.new");
        assert!(i.apply(&missing, "1.9.0").is_err());
        assert_eq!(read(&d, "nyor.exe"), "old");
        assert!(!i.pending());
        // A staged file outside the install folder is refused.
        let other = tempfile::tempdir().unwrap();
        let outside = other.path().join("nyor.new");
        fs::write(&outside, b"new").unwrap();
        assert!(i.apply(&outside, "1.9.0").is_err());
        assert_eq!(read(&d, "nyor.exe"), "old");
    }
    #[cfg(windows)]
    #[test]
    fn locked_current_file_preserves_staged_update() {
        use std::os::windows::fs::OpenOptionsExt;
        let (d, i) = setup();
        let staged = stage(&d);
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(d.path().join("nyor.exe"))
            .unwrap();
        assert!(i.apply(&staged, "1.9.0").is_err());
        drop(lock);
        assert_eq!(read(&d, "nyor.exe"), "old");
        assert_eq!(read(&d, "nyor.new"), "new");
        assert!(!i.pending());
    }
    #[cfg(unix)]
    #[test]
    fn refuses_symlink_as_staged_update() {
        let (d, i) = setup();
        let target = stage(&d);
        let link = d.path().join("linked.new");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(i.apply(&link, "1.9.0").is_err());
        assert_eq!(read(&d, "nyor.exe"), "old");
        assert_eq!(read(&d, "nyor.new"), "new");
        assert!(!i.pending());
    }
    #[test]
    fn refuses_current_file_as_staged_update() {
        let (d, i) = setup();
        assert!(i.apply(&d.path().join("nyor.exe"), "1.9.0").is_err());
        assert_eq!(read(&d, "nyor.exe"), "old");
        assert!(!i.pending());
    }
    #[test]
    fn refuses_a_second_update_until_confirmed() {
        let (d, i) = setup();
        i.apply(&stage(&d), "1.9.0").unwrap();
        assert!(i.apply(&stage(&d), "1.9.1").is_err());
        assert_eq!(read(&d, "nyor.exe"), "new");
    }
    #[test]
    fn rejects_traversal_and_conflicting_reserved_names() {
        let (d, mut i) = setup();
        let staged = stage(&d);
        i.current = "../outside.exe".into();
        assert!(i.apply(&staged, "1.9.0").is_err());
        assert_eq!(read(&d, "nyor.exe"), "old");
        i.current = "nyor.exe".into();
        i.previous = "nyor.exe".into();
        assert!(i.recover().is_err());
        assert_eq!(read(&d, "nyor.exe"), "old");
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_reserved_current_and_marker() {
        let (d, i) = setup();
        let outside = d.path().join("outside");
        fs::write(&outside, b"outside").unwrap();
        fs::remove_file(d.path().join("nyor.exe")).unwrap();
        std::os::unix::fs::symlink(&outside, d.path().join("nyor.exe")).unwrap();
        assert!(i.apply(&stage(&d), "1.9.0").is_err());
        assert_eq!(fs::read(&outside).unwrap(), b"outside");

        fs::remove_file(d.path().join("nyor.exe")).unwrap();
        fs::write(d.path().join("nyor.exe"), b"old").unwrap();
        fs::write(d.path().join("marker-target"), b"marker").unwrap();
        std::os::unix::fs::symlink(
            d.path().join("marker-target"),
            d.path().join("update.pending"),
        )
        .unwrap();
        assert!(i.recover().is_err());
        assert_eq!(fs::read(d.path().join("marker-target")).unwrap(), b"marker");
    }

    #[test]
    fn missing_previous_is_reported_and_marker_cleared() {
        let (d, i) = setup();
        i.apply(&stage(&d), "1.9.0").unwrap();
        fs::remove_file(d.path().join("nyor.previous.exe")).unwrap();
        assert_eq!(i.recover().unwrap(), Recovery::NoPrevious);
        assert!(!i.pending());
    }
}
