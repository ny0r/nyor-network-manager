use nyor::{
    insights::Journal,
    prefs::{Prefs, Profile},
};
use std::fs;
#[test]
fn config_integrity() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    let ok = Prefs::default();
    ok.save(&p).unwrap();
    let baseline = fs::read(&p).unwrap();
    let mut bad = vec![];
    let mut x = ok.clone();
    x.router = "8.8.8.8".parse().unwrap();
    bad.push(x);
    let mut x = ok.clone();
    x.timeout = 0;
    bad.push(x);
    let mut x = ok.clone();
    x.cap = 0;
    bad.push(x);
    let mut x = ok.clone();
    x.hud.color = 999;
    bad.push(x);
    let mut x = ok.clone();
    x.profiles.push(Profile {
        process: "c:/game.exe".into(),
        mbps: 11,
    });
    bad.push(x);
    for val in bad {
        assert!(val.save(&p).is_err());
        assert_eq!(baseline, fs::read(&p).unwrap());
    }
}
#[test]
fn oversized_files() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("test.json");
    fs::write(&p, vec![b' '; 262145]).unwrap();
    assert!(Prefs::load(&p).is_err());
    let mut journal = Journal::open(Some(p.clone()));
    assert!(journal.warning.is_some());
    journal.flush();
    assert_eq!(fs::metadata(p).unwrap().len(), 262145);
}
#[test]
fn preserve_backup() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    let mut ok = Prefs::default();
    ok.save(&p).unwrap();
    ok.cap = 40;
    ok.save(&p).unwrap();
    fs::write(&p, "bad").unwrap();
    ok.save(&p).unwrap();
    assert_eq!(
        Prefs::load(&p.with_extension("previous.json")).unwrap().cap,
        20
    );
}
#[test]
fn themes_and_older_settings() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("theme.json");
    let mut s = Prefs::default();
    s.accent = Some([30, 155, 122]);
    for theme in 0..4 {
        s.theme = theme;
        s.save(&p).unwrap();
        assert_eq!(s, Prefs::load(&p).unwrap());
    }
    s.theme = 4;
    assert!(s.save(&p).is_err());
    let mut old = serde_json::to_value(&s).unwrap();
    old.as_object_mut().unwrap().remove("theme");
    old.as_object_mut().unwrap().remove("accent");
    fs::write(&p, serde_json::to_vec(&old).unwrap()).unwrap();
    let restored = Prefs::load(&p).unwrap();
    assert_eq!((restored.theme, restored.accent), (0, None));
}
