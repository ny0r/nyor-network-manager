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
    let mut s = Prefs {
        accent: Some([30, 155, 122]),
        ..Prefs::default()
    };
    for theme in 0..5 {
        s.theme = theme;
        s.save(&p).unwrap();
        assert_eq!(s, Prefs::load(&p).unwrap());
    }
    s.theme = 5;
    assert!(s.save(&p).is_err());
    let mut old = serde_json::to_value(&s).unwrap();
    old.as_object_mut().unwrap().remove("theme");
    old.as_object_mut().unwrap().remove("accent");
    fs::write(&p, serde_json::to_vec(&old).unwrap()).unwrap();
    let restored = Prefs::load(&p).unwrap();
    assert_eq!((restored.theme, restored.accent), (0, None));
}

#[test]
fn compare_only_valid_download_rounds() {
    use nyor::{insights::Comparison, Probe::*};
    let mut c = Comparison::default();
    for rates in [
        None,
        Some([2., 0.]),
        Some([6., 2.]),
        Some([f64::NAN, 0.]),
        Some([-1., 0.]),
    ] {
        c.observe(Reply(200), rates);
    }
    c.observe(Error, Some([8., 0.]));
    assert_eq!(c, Comparison::default());
    for _ in 0..10 {
        c.observe(Reply(11), Some([1., 1.]));
        c.observe(Timeout, Some([5., 1.]));
    }
    for _ in 0..9 {
        c.observe(Reply(42), Some([5., 1.]));
    }
    assert_eq!(c.delta(), None);
    c.observe(Reply(42), Some([5., 1.]));
    assert_eq!(c.delta(), Some(31.));
    assert_eq!(c.busy.misses, 10);
}

#[test]
fn old_sessions_and_hud_remain_readable() {
    use nyor::{
        insights::{Comparison, Session},
        prefs::Hud,
    };
    let mut row = serde_json::to_value(Session::default()).unwrap();
    row.as_object_mut().unwrap().remove("comparison");
    assert_eq!(
        serde_json::from_value::<Session>(row).unwrap().comparison,
        Comparison::default()
    );
    let mut hud = serde_json::to_value(Hud::default()).unwrap();
    hud.as_object_mut().unwrap().remove("traffic");
    assert!(!serde_json::from_value::<Hud>(hud).unwrap().traffic);
}

#[test]
fn per_game_traffic_groups_are_separate_and_saved() {
    use nyor::Probe::Reply;
    let dir = tempfile::tempdir().unwrap();
    let path = Some(dir.path().join("games.json"));
    let mut j = Journal::open(path.clone());
    j.sample(Some("A"), 1, [Reply(11); 3], Some([0., 0.]));
    j.sample(Some("B"), 2, [Reply(30); 3], Some([6., 0.]));
    j.sample(None, 3, [Reply(12); 3], None);
    let saved = Journal::open(path).saved;
    assert_eq!(saved[0].comparison.busy.mean(), Some(30.));
    assert_eq!(saved[0].comparison.quiet.mean(), None);
    assert_eq!(saved[1].comparison.quiet.mean(), Some(11.));
}

#[test]
fn spikes_need_history_and_consecutive_replies() {
    use nyor::{insights::Detector, Probe::*};
    let mut d = Detector::default();
    for at in 0..10 {
        assert!(d.observe(at, Reply(12), 40).is_none());
    }
    assert!(d.observe(10, Reply(52), 40).is_none());
    assert!(d.observe(11, Error, 40).is_none());
    assert!(d.observe(12, Reply(60), 40).is_none());
    assert!(d
        .observe(13, Reply(61), 40)
        .unwrap()
        .contains("usual 12 ms"));
    for at in 14..18 {
        assert!(d.observe(at, Timeout, 40).is_none());
    }
    assert!(d.observe(65, Reply(100), 40).is_none());
    assert!(d.observe(66, Reply(100), 40).is_none());
}
#[test]
fn repeated_timeout_notifications_do_not_flood() {
    use nyor::{insights::Detector, Probe::*};
    let mut d = Detector::default();
    let alerts: Vec<_> = (0..60)
        .filter(|&t| {
            d.observe(t, if t == 40 { Reply(12) } else { Timeout }, 40)
                .is_some()
        })
        .collect();
    assert_eq!(alerts, [2, 43]);
}
#[test]
fn session_report_handles_missing_latency() {
    use nyor::insights::Session;
    let mut s = Session {
        game: "dnplayer".into(),
        seconds: 125,
        misses: 3,
        ..Default::default()
    };
    let text = s.report();
    assert!(
        text.contains("2m 05s")
            && text.contains("average unavailable")
            && text.contains("3 timeouts")
    );
    s.replies = 2;
    s.total_ms = 27;
    s.peak = 16;
    assert!(s.report().contains("average 13.5 ms"));
}
#[test]
fn alpha8_overlay_upgrade() {
    let mut v = serde_json::to_value(Prefs::default()).unwrap();
    for k in ["alerts", "inset", "spike_ms"] {
        v["hud"].as_object_mut().unwrap().remove(k);
    }
    let mut restored: Prefs = serde_json::from_value(v).unwrap();
    assert_eq!(restored.hud.spike_ms, 40);
    assert_eq!(restored.hud.inset, 20);
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("hud.json");
    restored.hud.spike_ms = 0;
    assert!(restored.save(&out).is_err());
    restored.hud.spike_ms = 60;
    restored.hud.inset = 201;
    assert!(restored.save(&out).is_err());
}

#[test]
fn adaptive_pacing_requires_opt_in_and_round_trips() {
    let mut v = serde_json::to_value(Prefs::default()).unwrap();
    v.as_object_mut().unwrap().remove("adaptive");
    let mut settings: Prefs = serde_json::from_value(v).unwrap();
    assert!(!settings.adaptive);
    settings.adaptive = true;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    settings.save(&path).unwrap();
    assert_eq!(Prefs::load(&path).unwrap(), settings);
}

#[test]
fn filtered_probes_never_lock_the_queue() {
    use nyor::{
        gaming::{Guard, Stage},
        Probe::*,
    };
    let mut g = Guard::default();
    for at in 0..500 {
        g.observe(at, [Reply(0), Timeout, Timeout], 40);
        assert_eq!(g.stage, Stage::Full);
        assert_eq!(g.rate(20), 20);
    }
    assert!(g.baseline().is_none());
    for at in 500..510 {
        g.observe(at, [Reply(12); 3], 40);
    }
    assert_eq!(g.baseline(), Some(12));
}
#[test]
fn missing_data_releases_a_previous_automatic_hold() {
    use nyor::{
        gaming::{Guard, Stage},
        Probe::*,
    };
    let mut g = Guard::default();
    for at in 0..10 {
        g.observe(at, [Reply(11); 3], 40);
    }
    for at in 10..24 {
        g.observe(at, [Reply(1), Timeout, Timeout], 40);
    }
    assert_eq!(g.stage, Stage::Paused);
    g.observe(24, [Reply(1), Timeout, Timeout], 40);
    assert_eq!(g.stage, Stage::Full);
    assert_eq!(g.rate(20), 20);
    assert!(g.baseline().is_none());
}
#[test]
fn backup_uses_its_own_latency_and_can_recover() {
    use nyor::{
        gaming::{Guard, Stage},
        Probe::*,
    };
    let mut g = Guard::default();
    for at in 0..10 {
        g.observe(at, [Reply(0), Reply(12), Reply(102)], 40);
    }
    for at in 10..13 {
        g.observe(at, [Reply(0), Reply(120), Reply(102)], 40);
    }
    assert_eq!(g.stage, Stage::Paused);
    for at in 13..25 {
        g.observe(at, [Reply(0), Timeout, Reply(102)], 40);
    }
    assert_eq!(g.source(), "Google");
    assert_eq!(g.baseline(), Some(102));
    assert_eq!(g.stage, Stage::Full);
    for at in 25..28 {
        g.observe(at, [Reply(0), Reply(12), Reply(200)], 40);
    }
    assert_eq!(g.stage, Stage::Paused);
    for at in 28..31 {
        g.observe(at, [Reply(0), Reply(12), Timeout], 40);
    }
    assert_eq!(g.source(), "Cloudflare");
    assert_eq!(g.baseline(), Some(12));
}

#[test]
fn older_dashboard_defaults_and_custom_widget_roundtrip() {
    let mut v = serde_json::to_value(Prefs::default()).unwrap();
    v.as_object_mut().unwrap().remove("layout");
    let mut p: Prefs = serde_json::from_value(v).unwrap();
    assert!(!p.layout.remember_totals);
    assert!(p.layout.widgets.iter().all(|v| *v));
    p.layout.compact = true;
    p.layout.motion = false;
    p.layout.widgets = [false, true, true, false, true, false];
    p.theme = 4;
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("settings.json");
    p.save(&path).unwrap();
    assert_eq!(p, Prefs::load(&path).unwrap());
}
