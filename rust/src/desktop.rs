use crate::{
    monitor::{Config, Round},
    transfer::Job,
};
use eframe::egui::*;
use nyor::gaming::{Guard, Performance, Stage};
use nyor::{
    insights::{now, Comparison, Detector, Journal, Pattern, Timeline, KINDS},
    prefs::Hud,
};
use nyor::{
    limit,
    prefs::{game_cap, valid_name, Prefs, Profile},
    Health, Mode, Probe,
};
use std::{
    collections::VecDeque,
    net::Ipv4Addr,
    sync::{
        atomic::Ordering::Relaxed,
        mpsc::{Receiver, TryRecvError},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
const BG: Color32 = Color32::from_rgb(8, 8, 17);
const PANEL: Color32 = Color32::from_rgb(16, 16, 29);
const BORDER: Color32 = Color32::from_rgb(42, 42, 61);
const IRIS: Color32 = Color32::from_rgb(193, 179, 255);
const MINT: Color32 = Color32::from_rgb(64, 220, 193);
const GOLD: Color32 = Color32::from_rgb(255, 192, 101);
const MUTED: Color32 = Color32::from_rgb(167, 169, 192);
const NAMES: [&str; 3] = ["Router", "Cloudflare", "Google"];
const PAGES: [&str; 8] = [
    "Dashboard",
    "Network health",
    "Gaming & files",
    "History",
    "Settings",
    "Performance",
    "Diagnostics",
    "Security",
];
fn ink(ui: &Ui, c: Color32) -> Color32 {
    if ui.visuals().dark_mode {
        return c;
    }
    match c {
        Color32::WHITE => Color32::from_rgb(28, 27, 52),
        MUTED => Color32::from_rgb(80, 83, 109),
        MINT => Color32::from_rgb(0, 107, 93),
        IRIS => Color32::from_rgb(85, 57, 178),
        GOLD => Color32::from_rgb(145, 78, 0),
        BORDER => Color32::from_rgb(217, 220, 235),
        _ => c,
    }
}
fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(ui.visuals().panel_fill)
        .stroke(Stroke::new(1_f32, ink(ui, BORDER)))
        .corner_radius(10)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}
fn sub(ui: &mut Ui, t: impl Into<String>) {
    ui.label(RichText::new(t).color(ink(ui, MUTED)).size(13.));
}
fn big(ui: &mut Ui, t: impl Into<String>, c: Color32) {
    ui.label(RichText::new(t).size(23.).strong().color(ink(ui, c)));
}
fn ms(p: Option<Probe>) -> String {
    match p {
        Some(Probe::Reply(v)) => format!("{v} ms"),
        Some(Probe::Timeout) => "Missed".into(),
        Some(Probe::Error) => "Error".into(),
        _ => "—".into(),
    }
}
fn pct(v: Option<f64>) -> String {
    v.map_or_else(|| "—".into(), |n| format!("{n:.1}%"))
}
fn chart(
    ui: &mut Ui,
    title: &str,
    v: &[Option<f64>],
    unit: &str,
    c: Color32,
    bars: bool,
    compact: bool,
    motion: bool,
) {
    let c = ink(ui, c);
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.strong(title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.colored_label(
                    c,
                    v.last()
                        .copied()
                        .flatten()
                        .map_or("—".into(), |x| format!("{x:.1} {unit}")),
                );
            });
        });
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), if compact { 54. } else { 105. }),
            Sense::hover(),
        );
        let p = ui.painter_at(r);
        for k in 0..4 {
            p.hline(
                r.x_range(),
                r.top() + 4. + k as f32 * (r.height() - 9.) / 3.,
                Stroke::new(1_f32, ink(ui, BORDER)),
            );
        }
        let peak = v.iter().flatten().copied().fold(1., f64::max);
        let step = (r.width() - 6.) / 59.;
        let base = r.bottom() - 5.;
        let mut last: Option<Pos2> = None;
        for (i, n) in v.iter().rev().take(60).enumerate() {
            let x = r.right() - 3. - i as f32 * step;
            if let Some(y) = n {
                let ratio = (y / peak) as f32;
                let level = if motion {
                    ui.ctx()
                        .animate_value_with_time(response.id.with((title, i)), ratio, 0.18)
                } else {
                    ratio
                };
                let pt = pos2(x, base - (r.height() - 14.) * level);
                if i == 0 {
                    p.circle_filled(pt, 3., c);
                }
                if bars {
                    p.rect_filled(
                        Rect::from_min_max(
                            pos2(x - step * 0.32, pt.y),
                            pos2(x + step * 0.32, base),
                        ),
                        2.,
                        c,
                    );
                } else if let Some(b) = last {
                    p.add(Shape::convex_polygon(
                        vec![pt, b, pos2(b.x, base), pos2(x, base)],
                        c.gamma_multiply(0.1),
                        Stroke::NONE,
                    ));
                    p.line_segment([pt, b], Stroke::new(1.7_f32, c));
                } else {
                    p.circle_filled(pt, 2., c);
                }
                last = Some(pt)
            } else {
                last = None;
                p.circle_filled(pos2(x, base), 2., GOLD);
            }
        }
        if let Some(pos) = response.hover_pos() {
            let i = ((r.right() - 3. - pos.x) / step).round().clamp(0., 59.) as usize;
            if i < v.len() {
                let x = r.right() - 3. - i as f32 * step;
                p.vline(x, r.y_range(), Stroke::new(1_f32, c));
                let value = v[v.len() - 1 - i]
                    .map_or_else(|| "No reading".to_string(), |n| format!("{n:.2} {unit}"));
                response.on_hover_text(format!("{i} rounds ago   ·   {value}"));
            }
        }
        if !compact {
            sub(
                ui,
                format!("{} of 60 rounds    ·    Hover to inspect", v.len().min(60)),
            );
        }
    })
}
fn gauge(ui: &mut Ui, s: Option<u32>, c: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(46., 46.), Sense::hover());
    let p = ui.painter();
    p.circle_stroke(r.center(), 20., Stroke::new(3_f32, ink(ui, BORDER)));
    if let Some(n) = s {
        if n > 0 {
            p.add(Shape::line(
                (0..=n)
                    .map(|i| {
                        r.center()
                            + Vec2::angled((i as f32 / 100. - 0.25) * std::f32::consts::TAU) * 20.
                    })
                    .collect(),
                Stroke::new(3_f32, c),
            ));
        }
    }
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        s.map_or("—".into(), |v| v.to_string()),
        FontId::proportional(14.),
        ink(ui, Color32::WHITE),
    );
}
pub struct App {
    layout: nyor::dashboard::Layout,
    usage: nyor::dashboard::Usage,
    usage_error: bool,
    checkpoint: u64,
    logo: TextureHandle,
    cfg: Arc<Mutex<Config>>,
    rx: Receiver<Round>,
    start: Instant,
    health: [Health; 3],
    traffic: VecDeque<Option<[f64; 2]>>,
    page: usize,
    target: usize,
    mode: Mode,
    cap: u32,
    game: Option<String>,
    adapters: Vec<String>,
    router: String,
    log: VecDeque<String>,
    job: Option<Job>,
    queue: crate::transfer::Queue,
    theme: usize,
    accent: Option<[u8; 3]>,
    nav: [Pos2; 8],
    check: Option<usize>,
    url: String,
    reveal_link: bool,
    message: String,
    fold: bool,
    dead: bool,
    offline: bool,
    watch: nyor::recovery::Watch,
    missing_adapter: bool,
    fallback: Option<u32>,
    tray: Option<crate::tray::Tray>,
    overlay: bool,
    hud: Hud,
    adaptive: bool,
    guard: Guard,
    pairs: Performance,
    detector: Detector,
    alert: Option<(u64, String)>,
    timeline: Timeline,
    comparison: Comparison,
    journal: Journal,
    remember: bool,
    confirm: bool,
    show_log: bool,

    metrics: [Option<f64>; 4],
    history: VecDeque<[Option<f64>; 4]>,
    profile: String,
    profile_rate: u32,
    notice: String,
    path: Option<std::path::PathBuf>,
}
impl App {
    pub fn new(ctx: &Context) -> Self {
        Self::create(ctx, cfg!(test))
    }
    fn create(ctx: &Context, offline: bool) -> Self {
        let mut v = Visuals::dark();
        v.panel_fill = BG;
        v.selection.bg_fill = Color32::from_rgb(71, 61, 114);
        v.widgets.inactive.bg_fill = BORDER;
        v.override_text_color = Some(Color32::from_gray(238));
        ctx.set_visuals(v);
        ctx.global_style_mut(|s| {
            s.spacing.item_spacing = vec2(12., 10.);
            s.spacing.button_padding = vec2(14., 8.);
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(15.));
        });
        let path = if offline {
            None
        } else {
            dirs::data_local_dir().map(|p| p.join("NYOR-Rust").join("settings.json"))
        };
        let mut notice = String::new();
        let pref = if let Some(p) = path.as_ref().filter(|p| p.exists()) {
            Prefs::load(p).unwrap_or_else(|_| {
                if let Ok(old) = Prefs::load_backup(p) {
                    notice = "Recovered previous settings. Review before saving.".into();
                    old
                } else {
                    notice = "Could not read settings. Using defaults.".into();
                    Prefs::default()
                }
            })
        } else {
            Prefs::default()
        };
        let mut usage_error = false;
        let mut usage = nyor::dashboard::Usage::default();
        if let Some(p) = path.as_ref().filter(|_| pref.layout.remember_totals) {
            match nyor::dashboard::Usage::load(&p.with_file_name("usage.json"), now()) {
                Ok(saved) => usage = saved,
                Err(_) => usage_error = true,
            }
        }
        let router = pref.router;
        let cfg = Arc::new(Mutex::new(Config {
            router,
            games: pref.games,
            adapter: pref.adapter,
            timeout: pref.timeout,
            profiles: pref.profiles,
            csv: None,
        }));
        let start = Instant::now();
        let mark = eframe::icon_data::from_png_bytes(include_bytes!("../assets/nyor.png"))
            .expect("Embedded logo");
        let logo = ctx.load_texture(
            "nyor",
            ColorImage::from_rgba_unmultiplied(
                [mark.width as usize, mark.height as usize],
                &mark.rgba,
            ),
            TextureOptions::LINEAR,
        );
        Self {
            layout: pref.layout,
            usage,
            usage_error,
            checkpoint: 0,
            logo,
            rx: if offline {
                std::sync::mpsc::channel().1
            } else {
                crate::monitor::start(cfg.clone(), start)
            },
            cfg,
            start,
            health: Default::default(),
            traffic: Default::default(),
            page: 0,
            target: pref.target,
            mode: pref.mode,
            cap: pref.cap,
            game: None,
            adapters: vec![],
            router: router.to_string(),
            log: Default::default(),
            job: None,
            queue: Default::default(),
            theme: pref.theme,
            accent: pref.accent,
            nav: [Pos2::ZERO; 8],
            check: None,
            url: String::new(),
            reveal_link: false,
            message: String::new(),
            fold: pref.folded,
            dead: false,
            offline,
            watch: Default::default(),
            missing_adapter: false,
            fallback: None,
            journal: Journal::open(path.as_ref().map(|p| p.with_file_name("sessions.json"))),
            path,
            notice,
            metrics: [None; 4],
            history: VecDeque::new(),
            overlay: false,
            hud: pref.hud,
            remember: pref.remember,
            confirm: false,
            show_log: false,
            adaptive: pref.adaptive,
            guard: Guard::default(),
            pairs: Performance::default(),
            detector: Detector::default(),
            alert: None,
            timeline: Timeline::default(),
            comparison: Comparison::default(),
            profile: String::new(),
            profile_rate: 20,
            tray: if offline {
                None
            } else {
                crate::tray::Tray::new(ctx)
            },
        }
    }
    fn rate(&self) -> u32 {
        self.guard.rate(self.base_rate())
    }
    fn base_rate(&self) -> u32 {
        if self.mode == Mode::Auto && self.dead {
            return self.fallback.unwrap_or(0);
        }
        let cap = if self.mode == Mode::Auto {
            game_cap(
                &self.cfg.lock().unwrap().profiles,
                self.game.as_deref(),
                self.cap,
            )
        } else {
            self.cap
        };
        limit(self.mode, self.game.is_some(), cap)
    }
    fn event(&mut self, s: String) {
        self.log
            .push_front(format!("{:05}s     {s}", self.start.elapsed().as_secs()));
        self.log.truncate(200)
    }
    fn invalidate(&mut self) {
        if self.dead {
            return;
        }
        if self.game.is_some() {
            self.fallback = Some(game_cap(
                &self.cfg.lock().unwrap().profiles,
                self.game.as_deref(),
                self.cap,
            ));
        }
        if self.journal.current.is_some() {
            self.journal
                .update(None, self.watch.last, [Probe::Error; 3]);
        }
        self.dead = true;
        self.game = None;
        if self.hud.auto {
            self.overlay = false;
        }
        self.alert = None;
        self.guard = Guard::default();
        self.detector = Detector::default();
        self.timeline = Timeline::default();
        self.comparison = Comparison::default();
        self.pairs = Performance::default();
        self.metrics = [None; 4];
        self.traffic.clear();
        self.history.clear();
        for target in &mut self.health {
            target.samples.clear();
        }
        self.event("Monitor interrupted · recent readings cleared".into());
    }
    fn restart_monitor(&mut self, now: u64, manual: bool) {
        if !self.offline && self.watch.restart(now, manual) {
            self.rx = crate::monitor::start(self.cfg.clone(), self.start);
            self.event("Restarting monitor".into());
        }
    }
    fn update_data(&mut self) {
        self.process_rounds(self.start.elapsed().as_secs());
    }
    fn process_rounds(&mut self, now: u64) {
        self.usage.add(nyor::insights::now(), [0, 0]);
        if self.watch.stale(now) {
            self.invalidate();
        }

        loop {
            let r = match self.rx.try_recv() {
                Ok(r) => r,
                Err(TryRecvError::Empty) => break,
                Err(_) => {
                    self.invalidate();
                    self.watch.disconnect(now);
                    self.restart_monitor(now, false);
                    break;
                }
            };
            let cfg = self.cfg.lock().unwrap();
            if r.cfg.router != cfg.router
                || r.cfg.adapter != cfg.adapter
                || r.cfg.games != cfg.games
                || r.cfg.profiles != cfg.profiles
                || r.cfg.csv != cfg.csv
                || r.cfg.timeout != cfg.timeout
            {
                continue;
            }
            drop(cfg);
            if !self.watch.accept(r.at, now) {
                continue;
            }
            if self.dead {
                self.dead = false;
                self.fallback = None;
                self.event("Fresh readings received · monitor restored".into());
            }
            let missing = !r.cfg.adapter.is_empty() && !r.adapters.contains(&r.cfg.adapter);
            let adapter_changed = self.missing_adapter != missing;
            if adapter_changed {
                self.missing_adapter = missing;
                self.traffic.clear();
                self.pairs = Performance::default();
                self.comparison = Comparison::default();
                self.guard = Guard::default();
                self.event(
                    if missing {
                        "Selected adapter unavailable"
                    } else {
                        "Traffic monitoring restored"
                    }
                    .into(),
                );
            }
            let rates = if missing || adapter_changed {
                None
            } else {
                r.rates
            };
            if rates.is_some() {
                self.usage.add(nyor::insights::now(), r.bytes);
            }
            if r.at.saturating_sub(self.checkpoint) >= 60 {
                self.checkpoint = r.at;
                self.save_usage();
            }
            self.timeline.add(r.probes);
            if let Some(message) = self.detector.observe(r.at, r.probes[1], self.hud.spike_ms) {
                self.event(message.clone());
                if self.hud.alerts {
                    self.alert = Some((r.at, message));
                }
            }
            self.comparison.observe(r.probes[1], rates);
            if self.remember {
                self.journal
                    .sample(r.game.as_deref(), r.at, r.probes, rates);
            }
            self.metrics = r.metrics;
            self.history.push_back(r.metrics);
            if self.history.len() > 60 {
                self.history.pop_front();
            }
            self.adapters = r.adapters;
            if self.game != r.game {
                self.pairs = Performance::default();
                self.guard = Guard::default();
                if self.hud.auto {
                    self.overlay = r.game.is_some();
                }
                self.game = r.game;
                self.event(format!(
                    "Game   /   {}",
                    self.game.as_deref().unwrap_or("Ended")
                ));
            }
            self.pairs.add(r.metrics[3], r.probes[1]);
            if self.adaptive && !self.dead && !self.missing_adapter && self.base_rate() > 0 {
                let source = self.guard.source();
                let before = self.guard.stage;
                self.guard.observe(r.at, r.probes, self.hud.spike_ms);
                if source != self.guard.source() {
                    self.event(format!("Adaptive ping source · {}", self.guard.source()));
                }
                if before != self.guard.stage {
                    self.event(format!("Adaptive pacing · {}", self.guard.stage.title()));
                }
            }
            self.traffic.push_back(rates);
            if self.traffic.len() > 60 {
                self.traffic.pop_front();
            }
            for (i, p) in r.probes.into_iter().enumerate() {
                self.health[i].add(r.at, p);
                if !matches!(p, Probe::Reply(_)) {
                    self.event(format!("{}   /   {}", NAMES[i], ms(Some(p))))
                }
            }
        }
        if !self.adaptive || self.dead || self.base_rate() == 0 {
            self.guard = Guard::default();
        }
        let held = self.guard.stage == Stage::Paused;
        if let Some(j) = &self.job {
            j.ctrl.cap.store(self.rate(), Relaxed);
            j.ctrl.latency_hold.store(held, Relaxed);
            let result = match j.result.try_recv() {
                Ok(msg) => Some(msg),
                Err(TryRecvError::Disconnected) => Some("Worker stopped".into()),
                _ => None,
            };
            if let Some(msg) = result {
                self.job = None;
                self.queue.finish();
                self.event(msg.clone());
                self.message = msg;
            }
        }
        if !held && self.job.is_none() {
            if let Some(link) = self.queue.take_next() {
                self.job = Some(Job::start(link, self.rate()));
            }
        }
    }
    fn save_usage(&mut self) {
        if self.layout.remember_totals && !self.usage_error {
            if let Some(path) = &self.path {
                self.usage.add(now(), [0, 0]);
                self.usage_error = self.usage.save(&path.with_file_name("usage.json")).is_err();
            }
        }
    }
    fn dashboard(&mut self, ui: &mut Ui) {
        let cfg = self.cfg.lock().unwrap().clone();
        let accent = self.primary();
        ui.horizontal_wrapped(|ui| {
            for (i, name) in NAMES.iter().enumerate() {
                if !self.layout.compact {
                    gauge(
                        ui,
                        self.health[i].stats(60).score(),
                        ink(ui, [IRIS, MINT, GOLD][i]),
                    );
                }
                if ui.selectable_label(self.target == i, *name).clicked() {
                    self.target = i;
                }
            }
            ui.toggle_value(&mut self.layout.compact, "Compact");
            if ui.button("Customize").clicked() {
                self.page = 4;
            }
        });
        let h = &self.health[self.target];
        let stats = h.stats(60);
        let ping: Vec<_> = h
            .samples
            .iter()
            .rev()
            .take(60)
            .rev()
            .map(|x| match x.1 {
                Probe::Reply(n) => Some(n as f64),
                _ => None,
            })
            .collect();
        let data = |i: usize| {
            self.traffic
                .iter()
                .map(|r| r.map(|a| a[i]))
                .collect::<Vec<_>>()
        };
        let down = data(0);
        let up = data(1);
        let format_rate = |v: &Vec<Option<f64>>| {
            v.last()
                .copied()
                .flatten()
                .map_or("—".into(), |x| format!("{x:.1}"))
        };
        let summary = self.pairs.summary();
        let score = nyor::dashboard::gaming_score(
            self.health[1].stats(60).score(),
            summary.fps,
            summary.count,
        );
        let metrics = [
            ("Ping", ms(h.last())),
            (
                "Jitter",
                stats.jitter().map_or("—".into(), |x| format!("{x:.1} ms")),
            ),
            ("Loss · 60", pct(stats.loss())),
            ("Down · Mbps", format_rate(&down)),
            ("Up · Mbps", format_rate(&up)),
        ];
        card(ui, |ui| {
            ui.columns(5, |cols| {
                for (i, (label, value)) in metrics.iter().enumerate() {
                    let col = &mut cols[i];
                    sub(col, *label);
                    col.label(
                        RichText::new(value)
                            .strong()
                            .size(if self.layout.compact { 16. } else { 20. })
                            .color(ink(
                                col,
                                [accent, Color32::WHITE, Color32::WHITE, MINT, IRIS][i],
                            )),
                    );
                }
            });
            if !self.layout.compact {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.link(format!("Gateway   {}", cfg.router)).clicked() {
                        self.page = 4;
                    }
                    let t = self.start.elapsed().as_secs();
                    sub(
                        ui,
                        format!("Session   {:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60),
                    );
                    sub(
                        ui,
                        if cfg.adapter.is_empty() {
                            "All adapters"
                        } else {
                            &cfg.adapter
                        },
                    );
                });
            }
        });
        let enabled: Vec<_> = (0..6).filter(|&i| self.layout.widgets[i]).collect();
        let small = self.layout.compact;
        let motion = self.layout.motion;
        for row in enabled.chunks(2) {
            ui.columns(row.len(),|cols|{
                for (&widget,col) in row.iter().zip(cols){
                    match widget{
                        0=>chart(col,"Latency",&ping,"ms",accent,false,small,motion),
                        1=>chart(col,"Download",&down,"Mbps",MINT,false,small,motion),
                        2=>chart(col,"Upload",&up,"Mbps",IRIS,true,small,motion),
                        3=>card(col,|ui|{
                            ui.strong("Today  ·  PHT");
                            ui.columns(2,|cols|{
                                for (i,label) in ["Received","Sent"].iter().enumerate(){
                                    let ui=&mut cols[i];
                                    sub(ui,*label);
                                    let v=nyor::dashboard::amount(self.usage.bytes[i]);
                                    ui.label(RichText::new(v).size(17.).strong().color(ink(ui,[MINT,IRIS][i])));
                                }
                            });
                            if !small{sub(ui,"Observed while NYOR runs. Virtual adapters may duplicate traffic.");}
                            if self.usage_error{ui.colored_label(ink(ui,GOLD),"Totals in memory only. Check Settings.");}
                        }),
                        4=>card(col,|ui|{
                            ui.strong("Gaming score");
                            ui.horizontal(|ui|{
                                gauge(ui,score,accent);
                                ui.vertical(|ui|{
                                    if let Some(n)=score{ui.strong(format!("{n} / 100"));}else if ui.link("Connect FPS data").clicked(){self.page=5;}
                                    sub(ui,format!("{} paired readings",summary.count));
                                });
                            });
                            if !small{sub(ui,"70% Cloudflare quality · 30% FPS toward 60. Needs 10 paired readings.");}
                        }),
                        _=>card(col,|ui|{
                            ui.strong("Managed downloads");
                            if let Some(j)=&self.job{
                                if j.ctrl.paused.load(Relaxed){ui.label("Paused manually");}
                                else if j.ctrl.latency_hold.load(Relaxed){ui.label("Paused for latency");}
                                progress(ui,j);
                                if j.ctrl.retries.load(Relaxed)>0{sub(ui,format!("Recovery attempt {} / 2",j.ctrl.retries.load(Relaxed)));}
                            }else{sub(ui,"No active NYOR transfer");}
                            if ui.link(format!("{} waiting    /    Gaming & files",self.queue.waiting.len())).clicked(){self.page=2;}
                            if !small{sub(ui,self.game.as_deref().unwrap_or("No matching game"));}
                        })
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(pattern) = self.timeline.focus() {
                ui.colored_label(
                    ink(ui, tint(pattern)),
                    format!(
                        "{} / {} clear rounds",
                        self.timeline.count(Pattern::Clear),
                        self.timeline.0.len()
                    ),
                );
            }
            if ui.link("Network health").clicked() {
                self.page = 1;
            }
            if ui.link("Diagnostics").clicked() {
                self.page = 6;
            }
        });
    }
    fn health(&mut self, ui: &mut Ui) {
        for (i, h) in self.health.iter().enumerate() {
            let a = h.stats(60);
            let b = h.stats(300);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.selectable_label(i == self.target, NAMES[i]).clicked() {
                        self.target = i;
                        self.page = 0
                    }
                    big(ui, ms(h.last()), IRIS);
                    if a.count < 10 {
                        ui.colored_label(ink(ui, MUTED), "Collecting samples");
                    } else if a.misses >= 3 {
                        ui.colored_label(ink(ui, GOLD), "Repeated misses");
                    }
                });
                sub(ui,format!("Last 60    {}     •     5 min    {}     •     Session    {} missed / {} sent     •     {} local errors",pct(a.loss()),pct(b.loss()),h.lost,h.sent,h.errors));
            });
        }
        sub(ui,"Targets use ICMP. A missed reply alone cannot confirm game traffic loss. Scores need ten valid probes.");
    }
    fn files(&mut self, ui: &mut Ui) {
        self.save_button(ui);
        card(ui, |ui| {
            ui.strong("Gaming mode");
            ui.horizontal(|ui| {
                for m in [Mode::Auto, Mode::Gaming, Mode::Normal] {
                    ui.selectable_value(&mut self.mode, m, format!("{m:?}"));
                }
            });
            sub(
                ui,
                self.game.as_deref().unwrap_or("No matching game running"),
            );
            let gaming = self.base_rate() > 0;
            let mut cfg = self.cfg.lock().unwrap();
            sub(ui, "Game processes · comma separated");
            ui.add(
                TextEdit::singleline(&mut cfg.games)
                    .desired_width(f32::INFINITY)
                    .char_limit(512),
            );
            ui.add(
                Slider::new(&mut self.cap, 1..=100)
                    .suffix(" Mbps")
                    .text("Gaming limit"),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("Presets");
                for value in [5, 10, 20, 30, 50, 75, 100] {
                    ui.selectable_value(&mut self.cap, value, format!("{value} Mbps"));
                }
            });
            sub(ui, "In Auto, a matching game profile overrides the preset.");
            if ui
                .checkbox(&mut self.adaptive, "Adjust NYOR downloads when ping rises")
                .changed()
            {
                self.guard = Guard::default();
            }
            if self.adaptive {
                sub(ui,"Two high replies halve the cap. Three severe spikes or three dual timeouts pause downloads. Five stable replies restore each step.");
                if self.dead || self.missing_adapter {
                    sub(ui, "Waiting for monitoring data");
                } else if gaming {
                    ui.colored_label(ink(ui, GOLD), self.guard.status());
                } else {
                    sub(ui, "Waiting for gaming mode");
                }
                sub(ui,"Without a baseline, the configured cap stays in effect. After 15 missing replies the automatic hold clears.");
                sub(ui,"Switch to Normal or turn this off to clear an automatic hold. Manual pauses stay in place.");
            }
            sub(ui,"Auto applies the limit while a listed process runs. Normal removes it. Only NYOR transfers are affected.");
        });
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("Download queue");
                sub(ui, format!("{} waiting  /  20", self.queue.waiting.len()));
                if ui
                    .small_button(if self.queue.held {
                        "Continue queue"
                    } else {
                        "Hold next file"
                    })
                    .clicked()
                {
                    self.queue.held = !self.queue.held;
                }
            });
            sub(
                ui,
                "Direct HTTPS · PDF, JPEG, PNG, WebP, MP3, MP4, TXT, CSV · 2 GiB per file",
            );
            if let Some(label) = &self.queue.active {
                ui.colored_label(self.primary(), format!("Saving   {label}"));
            }
            if let Some(j) = &self.job {
                if j.ctrl.latency_hold.load(Relaxed) {
                    ui.colored_label(ink(ui, GOLD), "Waiting for stable ping");
                }
                progress(ui, j);
                let tries = j.ctrl.retries.load(Relaxed);
                if tries > 0 {
                    sub(
                        ui,
                        format!("Connection interrupted · recovery attempt {tries} of 2"),
                    );
                }
                ui.horizontal(|ui| {
                    let c = &j.ctrl;
                    if ui
                        .button(if c.paused.load(Relaxed) {
                            "Resume"
                        } else {
                            "Pause"
                        })
                        .clicked()
                    {
                        c.paused.fetch_xor(true, Relaxed);
                    }
                    if ui.button("Cancel").clicked() {
                        c.stop.store(true, Relaxed);
                    }
                    if c.stop.load(Relaxed) {
                        ui.label("Waiting for the current read to finish…");
                    }
                });
            }
            ui.add(
                TextEdit::singleline(&mut self.url)
                    .password(!self.reveal_link)
                    .char_limit(8192)
                    .hint_text("https://")
                    .desired_width(f32::INFINITY),
            );
            ui.checkbox(&mut self.reveal_link, "Show full link");
            if let Ok(link) = reqwest::Url::parse(self.url.trim()) {
                if let Some(host) = link.host_str() {
                    sub(ui, format!("Source host    {host}"));
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!self.url.trim().is_empty(), Button::new("Add to queue"))
                    .clicked()
                {
                    match self.queue.add(&self.url) {
                        Ok(()) => {
                            self.url.clear();
                            self.message.clear();
                            self.reveal_link = false;
                        }
                        Err(e) => self.message = e.to_string(),
                    }
                }
                sub(ui, "One at a time · Waiting links clear on exit");
            });
            if !self.message.is_empty() {
                ui.label(&self.message);
            }
            let mut action = None;
            for (i, item) in self.queue.waiting.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(i > 0, Button::new("Up")).clicked() {
                        action = Some((i, 0));
                    }
                    if ui
                        .add_enabled(i + 1 < self.queue.waiting.len(), Button::new("Down"))
                        .clicked()
                    {
                        action = Some((i, 1));
                    }
                    if ui.small_button("Remove").clicked() {
                        action = Some((i, 2));
                    }
                    sub(ui, format!("{}. {}", i + 1, item.label));
                });
            }
            if let Some((i, op)) = action {
                match op {
                    0 => self.queue.waiting.swap(i, i - 1),
                    1 => self.queue.waiting.swap(i, i + 1),
                    _ => {
                        self.queue.waiting.remove(i);
                    }
                }
            }
        });
        card(ui, |ui| {
            ui.strong("Auto profiles");
            sub(
                ui,
                "First running match wins. Profiles also enable game detection.",
            );
            let mut cfg = self.cfg.lock().unwrap();
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.profile)
                        .desired_width(165.)
                        .char_limit(128)
                        .hint_text("dnplayer.exe"),
                );
                ui.add(
                    DragValue::new(&mut self.profile_rate)
                        .range(1..=100)
                        .suffix(" Mbps"),
                );
                let found = cfg
                    .profiles
                    .iter()
                    .position(|p| nyor::matches_game(&p.process, &self.profile));
                if ui
                    .add_enabled(
                        valid_name(&self.profile) && (found.is_some() || cfg.profiles.len() < 32),
                        Button::new(if found.is_some() { "Update" } else { "Add" }),
                    )
                    .clicked()
                {
                    let item = Profile {
                        process: self.profile.trim().to_owned(),
                        mbps: self.profile_rate,
                    };
                    if let Some(i) = found {
                        cfg.profiles[i] = item
                    } else {
                        cfg.profiles.push(item)
                    }
                    self.profile.clear();
                }
            });
            cfg.profiles.retain(|p| {
                ui.horizontal(|ui| {
                    let remove = ui.small_button("Remove").clicked();
                    if ui.small_button("Edit").clicked() {
                        self.profile = p.process.clone();
                        self.profile_rate = p.mbps
                    }
                    ui.label(format!("{}    {} Mbps", p.process, p.mbps));
                    !remove
                })
                .inner
            });
        });
    }
    fn settings(&mut self, ui: &mut Ui) {
        self.save_button(ui);
        self.appearance(ui);
        card(ui, |ui| {
            ui.strong("Dashboard widgets");
            ui.horizontal_wrapped(|ui| {
                for (i, title) in [
                    "Latency",
                    "Download",
                    "Upload",
                    "Today",
                    "Gaming score",
                    "Queue",
                ]
                .iter()
                .enumerate()
                {
                    ui.checkbox(&mut self.layout.widgets[i], *title);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.layout.compact, "Compact dashboard");
                ui.checkbox(&mut self.layout.motion, "Animate charts");
                if ui.small_button("Show all").clicked() {
                    self.layout.widgets = [true; 6];
                }
                if ui.link("View dashboard").clicked() {
                    self.page = 0;
                }
            });
            ui.checkbox(
                &mut self.layout.remember_totals,
                "Keep daily totals across restarts",
            );
            sub(ui,"Saves only the day and two byte counts on this PC. Resets at midnight PHT. Save settings to keep these choices.");
            if self.usage_error {
                ui.colored_label(
                    ink(ui, GOLD),
                    "Could not read or save totals. The existing file was left alone.",
                );
            }
            if ui.small_button("Clear daily totals").clicked() {
                let result = self
                    .path
                    .as_ref()
                    .map(|p| std::fs::remove_file(p.with_file_name("usage.json")));
                self.usage_error =
                    matches!(result,Some(Err(e)) if e.kind()!=std::io::ErrorKind::NotFound);
                if !self.usage_error {
                    self.usage = Default::default();
                }
            }
        });

        self.hud_controls(ui);
        card(ui, |ui| {
            let mut cfg = self.cfg.lock().unwrap();
            ui.strong("Monitoring");
            sub(ui, "Router address · private IPv4");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.router);
                let ip = self
                    .router
                    .parse::<Ipv4Addr>()
                    .ok()
                    .filter(|ip| ip.is_private());
                if ui.add_enabled(ip.is_some(), Button::new("Apply")).clicked() {
                    cfg.router = ip.unwrap();
                    self.health[0] = Health::default();
                    self.timeline = Timeline::default();
                    self.comparison = Comparison::default();
                    self.detector = Detector::default();
                    self.guard = Guard::default();
                    self.alert = None;
                }
            });
            if ui
                .add(
                    Slider::new(&mut cfg.timeout, 250..=5000)
                        .suffix(" ms")
                        .text("Ping timeout"),
                )
                .changed()
            {
                self.timeline = Timeline::default();
                self.comparison = Comparison::default();
                self.detector = Detector::default();
                self.guard = Guard::default();
                self.alert = None;
            }
            let old = cfg.adapter.clone();
            ComboBox::from_label("Network adapter")
                .selected_text(if old.is_empty() {
                    "All interfaces"
                } else {
                    &old
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut cfg.adapter, String::new(), "All interfaces");
                    for n in &self.adapters {
                        ui.selectable_value(&mut cfg.adapter, n.clone(), n);
                    }
                });
            if old != cfg.adapter {
                self.traffic.clear();
                self.pairs = Performance::default();
                self.comparison = Comparison::default();
                self.detector = Detector::default();
                self.guard = Guard::default();
                self.alert = None;
            }
        });
        card(ui, |ui| {
            ui.strong("Security review");
            sub(ui,"Source preview only. No updater, browser host, autorun registration or remote control.");
        });
    }
}
fn progress(ui: &mut Ui, j: &Job) {
    let b = j.ctrl.bytes.load(Relaxed);
    let size = j.ctrl.size.load(Relaxed);
    sub(ui, format!("{:.2} MB received", b as f64 / 1e6));
    if size > 0 {
        ui.add(ProgressBar::new(b as f32 / size as f32).show_percentage());
    }
}
pub static CHECK_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
impl App {
    pub fn window_check(ctx: &Context) -> Self {
        let mut app = Self::create(ctx, true);
        app.check = Some(0);
        app
    }
    fn input_step(&mut self, input: &mut RawInput) {
        if let Some(step) = self.check {
            let index = step / 4;
            if index < 8 {
                let dest = (index + 1) % 8;
                let pos = self.nav[dest];
                match step % 4 {
                    1 | 2 => {
                        input.events.push(Event::PointerMoved(pos));
                        input.events.push(Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed: step % 4 == 1,
                            modifiers: Modifiers::default(),
                        });
                    }
                    3 => assert_eq!(self.page, dest, "Navigation did not switch pages"),
                    _ => {}
                }
                self.check = Some(step + 1);
            }
        }
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
        self.input_step(input)
    }

    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(step) = self.check {
            if step >= 32 {
                CHECK_DONE.store(true, std::sync::atomic::Ordering::SeqCst);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            return;
        }
        self.update_data();
        if let Some(t) = &self.tray {
            for action in t.events.try_iter() {
                match action.as_str() {
                    "open" => {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                    }
                    "overlay" => self.overlay = !self.overlay,
                    "auto" => self.mode = Mode::Auto,
                    "normal" => self.mode = Mode::Normal,
                    "gaming" => self.mode = Mode::Gaming,
                    "exit" => ctx.send_viewport_cmd(ViewportCommand::Close),
                    _ => {}
                }
            }
        }

        ctx.request_repaint_after(Duration::from_millis(if self.job.is_some() {
            200
        } else {
            1000
        }));
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        if self.overlay {
            self.show_overlay(ui.ctx());
        }
        self.paint(ui);
    }
}
impl App {
    fn paint(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        let (bg, panel, _) = PALETTES[self.theme];
        let accent = self.primary();
        if self.theme == 4 {
            *root.visuals_mut() = Visuals::light();
        }
        root.visuals_mut().panel_fill = panel;
        root.visuals_mut().selection.bg_fill = accent.gamma_multiply(0.32);
        root.visuals_mut().hyperlink_color = accent;
        Panel::left("rail")
            .resizable(false)
            .exact_size(if self.fold {
                76.
            } else if root.available_width() < 960. {
                158.
            } else {
                184.
            })
            .frame(Frame::new().fill(panel).inner_margin(12))
            .show_inside(root, |ui| {
                ui.horizontal(|ui| {
                    let mark = Image::new((self.logo.id(), vec2(32., 32.)));
                    if self.fold {
                        if ui
                            .add(Button::image(mark).frame(false))
                            .on_hover_text("Expand sidebar")
                            .clicked()
                        {
                            self.fold = false;
                        }
                        return;
                    }
                    ui.spacing_mut().item_spacing.x = 6.;
                    ui.add(mark);
                    ui.label(
                        RichText::new("NYOR")
                            .size(19.)
                            .strong()
                            .color(ink(ui, Color32::WHITE)),
                    );
                    if ui.button("«").on_hover_text("Collapse sidebar").clicked() {
                        self.fold = !self.fold
                    }
                });
                ui.spacing_mut().item_spacing.y = 7.;
                ui.spacing_mut().button_padding = vec2(6., 7.);
                ui.add_space(12.);
                ui.separator();
                ui.add_space(10.);
                for (i, title) in PAGES.iter().enumerate() {
                    let active = self.page == i;
                    let fade = ui
                        .ctx()
                        .animate_bool_with_time(Id::new(("nav", i)), active, 0.16);
                    let label = if ui.available_width() < 150. {
                        [
                            "Dashboard",
                            "Health",
                            "Gaming",
                            "History",
                            "Settings",
                            "Performance",
                            "Diagnostics",
                            "Security",
                        ][i]
                    } else {
                        *title
                    };
                    let response = ui
                        .add_sized(
                            [ui.available_width(), 37.],
                            Button::new("")
                                .fill(panel.lerp_to_gamma(accent, fade * 0.30))
                                .corner_radius(7),
                        )
                        .on_hover_text(*title);
                    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, *title));
                    let c = if active || response.hovered() {
                        ink(ui, Color32::WHITE)
                    } else {
                        ink(ui, MUTED)
                    };
                    let mid = response.rect.center();
                    self.nav[i] = mid;
                    let anchor = pos2(
                        if self.fold {
                            mid.x
                        } else {
                            response.rect.left() + 17.
                        },
                        mid.y,
                    );
                    nav_icon(ui.painter(), anchor, i, c);
                    if fade > 0.01 {
                        let edge = response.rect.left_center() + vec2(2., 0.);
                        ui.painter().rect_filled(
                            Rect::from_center_size(edge, vec2(3., 23. * fade)),
                            2.,
                            accent.gamma_multiply(fade),
                        );
                    }
                    if !self.fold {
                        ui.painter().text(
                            anchor + vec2(17., 0.),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(14.),
                            c,
                        );
                    }
                    if response.clicked() {
                        self.page = i;
                    }
                }
                if ui
                    .button(if self.fold { "HUD" } else { "Gaming overlay" })
                    .clicked()
                {
                    self.overlay = !self.overlay
                }
                if self.tray.is_some()
                    && ui
                        .button(if self.fold { "Hide" } else { "Hide to tray" })
                        .clicked()
                {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    sub(
                        ui,
                        if self.fold {
                            "Rust"
                        } else {
                            concat!("Rust   /   ", env!("CARGO_PKG_VERSION"))
                        },
                    )
                });
            });
        CentralPanel::default()
            .frame(Frame::new().fill(bg).inner_margin(20))
            .show_inside(root, |ui| {
                ui.horizontal(|ui| {
                    big(ui, PAGES[self.page], Color32::WHITE);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let n = self.rate();
                        ui.colored_label(
                            accent,
                            if self.guard.stage == Stage::Paused {
                                "GAMING   /   Auto-paused".into()
                            } else if n > 0 {
                                format!("GAMING    /    {n} Mbps")
                            } else {
                                "NORMAL    /    No limit".into()
                            },
                        );
                    });
                });
                if self.dead {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(ink(ui, GOLD), "Waiting for fresh network readings");
                        let now = self.start.elapsed().as_secs();
                        if let Some(left) = self.watch.countdown(now) {
                            sub(ui, format!("Retry in {left}s"));
                        } else if self.watch.disconnected && ui.button("Restart monitor").clicked()
                        {
                            self.restart_monitor(now, true);
                        }
                        if self.mode == Mode::Auto && self.fallback.is_some() {
                            sub(ui, "Keeping last game limit until readings return");
                        }
                    });
                } else if self.missing_adapter {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            ink(ui, GOLD),
                            "Selected adapter unavailable · adaptive pacing suspended",
                        );
                        if ui.small_button("Choose adapter").clicked() {
                            self.page = 4;
                        }
                    });
                }
                if let Some(text) = self.active_alert().map(str::to_owned) {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(ink(ui, GOLD), text);
                        if ui.small_button("Dismiss").clicked() {
                            self.alert = None;
                        }
                    });
                    ui.ctx().request_repaint_after(Duration::from_millis(500));
                }
                ui.add_space(8.);
                let width_before = ui.available_width();
                let content = ScrollArea::vertical().show(ui, |ui| match self.page {
                    0 => self.dashboard(ui),
                    1 => self.health(ui),
                    2 => self.files(ui),
                    3 => self.sessions(ui),
                    6 => self.diagnostics(ui),
                    7 => self.security(ui),
                    5 => self.performance(ui),
                    _ => self.settings(ui),
                });
                #[cfg(test)]
                assert!(
                    content.content_size.x <= width_before + 2.,
                    "Page {} needs {} of {} px",
                    self.page,
                    content.content_size.x,
                    width_before
                );
                let _ = (content, width_before);
            });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(app: &App, at: u64) -> Round {
        Round {
            cfg: app.cfg.lock().unwrap().clone(),
            at,
            metrics: [Some(12.), Some(55.), None, Some(60.)],
            bytes: [0, 0],
            rates: Some([9., 0.5]),
            game: Some("dnplayer.exe".into()),
            probes: [Probe::Reply(12); 3],
            adapters: vec!["LAN".into()],
        }
    }
    #[test]
    fn stale_samples_close_session_without_extending_playtime() {
        let mut app = App::new(&Context::default());
        let (tx, rx) = std::sync::mpsc::channel();
        app.rx = rx;
        let dir = tempfile::tempdir().unwrap();
        app.journal = Journal::open(Some(dir.path().join("sessions.json")));
        app.remember = true;
        app.hud.auto = true;
        for t in 1..=3 {
            tx.send(sample(&app, t)).unwrap();
            app.process_rounds(t);
        }
        assert!(app.overlay);
        tx.send(sample(&app, 4)).unwrap();
        app.process_rounds(100);
        assert!(app.dead && !app.overlay);
        assert!(app.health[1].last().is_none() && app.traffic.is_empty());
        assert_eq!(app.metrics, [None; 4]);
        assert_eq!(app.journal.saved[0].seconds, 2);
        assert_eq!(app.journal.saved[0].replies, 3);
        assert_eq!(app.rate(), 20);
        assert!(app.hud_text().0.contains("Waiting"));
        let mut r = sample(&app, 101);
        r.game = None;
        tx.send(r).unwrap();
        app.process_rounds(101);
        assert!(!app.dead);
        assert_eq!(app.rate(), 0);
        assert_eq!(app.health[1].samples.len(), 1);
        assert_eq!(app.health[1].sent, 4);
    }
    #[test]
    fn missing_adapter_does_not_substitute_other_traffic() {
        let mut app = App::new(&Context::default());
        app.cfg.lock().unwrap().adapter = "LAN".into();
        let (tx, rx) = std::sync::mpsc::channel();
        app.rx = rx;
        app.adaptive = true;
        let mut r = sample(&app, 1);
        r.adapters = vec!["Other".into()];
        tx.send(r).unwrap();
        app.process_rounds(1);
        assert!(app.missing_adapter);
        assert_eq!(app.traffic.back(), Some(&None));
        tx.send(sample(&app, 2)).unwrap();
        app.process_rounds(2);
        assert!(!app.missing_adapter);
        assert_eq!(app.traffic.back(), Some(&None));
        tx.send(sample(&app, 3)).unwrap();
        app.process_rounds(3);
        assert_eq!(app.traffic.back(), Some(&Some([9., 0.5])));
    }
    #[test]
    fn stopped_monitor_preserves_manual_holds() {
        let mut app = App::new(&Context::default());
        let (tx, rx) = std::sync::mpsc::channel();
        app.rx = rx;
        tx.send(sample(&app, 1)).unwrap();
        app.process_rounds(1);
        app.queue.held = true;
        let (_done, result) = std::sync::mpsc::channel();
        let ctrl = Arc::new(crate::transfer::Control::default());
        ctrl.paused.store(true, Relaxed);
        ctrl.latency_hold.store(true, Relaxed);
        app.job = Some(Job {
            ctrl: ctrl.clone(),
            result,
        });
        drop(tx);
        app.process_rounds(2);
        assert!(app.dead && app.queue.held && ctrl.paused.load(Relaxed));
        assert!(!ctrl.latency_hold.load(Relaxed));
        assert_eq!(app.watch.countdown(2), Some(2));
        assert_eq!(ctrl.cap.load(Relaxed), 20);
        app.mode = Mode::Normal;
        app.process_rounds(3);
        assert_eq!(ctrl.cap.load(Relaxed), 0);
    }
    #[test]
    fn adaptive_download_controls() {
        let mut app = App::new(&Context::default());
        app.adaptive = true;
        let (tx, rx) = std::sync::mpsc::channel();
        app.rx = rx;
        let cfg = app.cfg.lock().unwrap().clone();
        let (_sender, result) = std::sync::mpsc::channel();
        let ctrl = Arc::new(crate::transfer::Control::default());
        app.job = Some(Job {
            ctrl: ctrl.clone(),
            result,
        });
        for at in 0..24 {
            let ms = if (10..13).contains(&at) { 120 } else { 11 };
            tx.send(Round {
                cfg: cfg.clone(),
                at,
                metrics: [None, None, None, Some(60.)],
                bytes: [0, 0],
                rates: None,
                game: (at < 23).then(|| "dnplayer.exe".to_string()),
                probes: [Probe::Reply(ms); 3],
                adapters: vec![],
            })
            .unwrap();
            app.update_data();
            if at == 12 {
                ctrl.paused.store(true, Relaxed);
            }
            assert_eq!(ctrl.latency_hold.load(Relaxed), (12..17).contains(&at));
            assert_eq!(
                ctrl.cap.load(Relaxed),
                match at {
                    11..=21 => 10,
                    23 => 0,
                    _ => 20,
                }
            );
        }
        assert!(ctrl.paused.load(Relaxed));
    }
    #[test]
    fn dashboard_layouts() {
        for size in [vec2(860., 600.), vec2(1150., 760.)] {
            let ctx = Context::default();
            let mut app = App::new(&ctx);
            app.adaptive = true;
            app.hud.size = 2;
            app.hud.jitter = true;
            app.hud.traffic = true;
            for t in 0..60 {
                for h in &mut app.health {
                    h.add(t, Probe::Reply(12));
                }
                app.traffic.push_back(Some([13., 4.]));
                app.history.push_back([Some(20.), Some(52.), None, None]);
                app.timeline
                    .add([Probe::Reply(0), Probe::Timeout, Probe::Timeout]);
            }
            assert!(app.hud_text().2.contains("13.0"));
            assert!(app.hud_text().2.contains("No cap"));
            app.game = Some("dnplayer.exe".into());
            assert!(app.hud_text().2.contains("20 Mbps"));
            for theme in 0..5 {
                app.theme = theme;
                for fold in [true, false] {
                    app.layout.compact = fold;
                    app.fold = fold;
                    for i in 0..PAGES.len() {
                        app.page = i;
                        let result = ctx.run_ui(
                            RawInput {
                                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                                ..Default::default()
                            },
                            |ctx| app.paint(ctx),
                        );
                        assert!(!result.shapes.is_empty());
                    }
                }
            }
        }
    }
}
impl App {
    fn save_button(&mut self, ui: &mut Ui) {
        if ui.button("Save settings & profiles").clicked() {
            let cfg = self.cfg.lock().unwrap();
            let settings = Prefs {
                layout: self.layout.clone(),
                games: cfg.games.clone(),
                profiles: cfg.profiles.clone(),
                router: cfg.router,
                timeout: cfg.timeout,
                adapter: cfg.adapter.clone(),
                cap: self.cap,
                mode: self.mode,
                folded: self.fold,
                target: self.target,
                theme: self.theme,
                accent: self.accent,
                remember: self.remember,
                adaptive: self.adaptive,
                hud: self.hud,
                ..Prefs::default()
            };
            drop(cfg);
            self.notice = match self.path.as_ref().map(|p| settings.save(p)) {
                Some(Ok(())) => {
                    self.save_usage();
                    "Settings and profiles saved locally".into()
                }
                _ => "Save failed. Check the settings and local folder access.".into(),
            };
        }
        if !self.notice.is_empty() {
            sub(ui, &self.notice);
        }
    }
    fn gaming_summary(&self, ui: &mut Ui) {
        let s = self.pairs.summary();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("Gaming performance");
                sub(ui, self.game.as_deref().unwrap_or("No matching game"));
                if self.adaptive && !self.dead && !self.missing_adapter && self.base_rate() > 0 {
                    ui.colored_label(ink(ui, GOLD), self.guard.status());
                    if self.guard.stage != Stage::Full {
                        sub(ui, format!("Recovery  {} / 5", self.guard.stable));
                    }
                }
            });
            ui.columns(3, |cols| {
                for (i, (name, value)) in [
                    ("Mean FPS", (s.count > 0).then_some(s.fps)),
                    ("Ping · ms", (s.count > 0).then_some(s.ping)),
                    ("Pearson r", s.correlation),
                ]
                .into_iter()
                .enumerate()
                {
                    sub(&mut cols[i], name);
                    let label = value.map_or_else(
                        || "—".into(),
                        |v| {
                            if i == 2 {
                                format!("{v:+.2}")
                            } else {
                                format!("{v:.1}")
                            }
                        },
                    );
                    big(&mut cols[i], label, self.primary());
                }
            });
            sub(
                ui,
                format!(
                    "{} paired readings in 60 rounds · PresentMon FPS and Cloudflare ping",
                    s.count
                ),
            );
            sub(
                ui,
                if s.correlation.is_some() {
                    "Negative values mean FPS tends to drop as ping rises. This does not establish cause."
                } else {
                    "Requires 10 paired readings and variation in both measurements."
                },
            );
        });
    }
    fn performance(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.strong("Live performance");
            ui.columns(4, |cols| {
                for (i, k) in ["CPU", "RAM", "GPU · 3D", "FPS"].iter().enumerate() {
                    sub(&mut cols[i], *k);
                    big(
                        &mut cols[i],
                        self.metrics[i].map_or("—".into(), |n| {
                            format!("{n:.1}{}", if i == 3 { "" } else { "%" })
                        }),
                        if i % 2 == 0 { self.primary() } else { MINT },
                    )
                }
            });
            sub(
                ui,
                "GPU shows the busiest Windows 3D engine. Missing readings appear as a dash.",
            );
            if ui
                .button(if self.overlay {
                    "Close overlay"
                } else {
                    "Show overlay"
                })
                .clicked()
            {
                self.overlay = !self.overlay
            }
        });
        self.gaming_summary(ui);
        for row in 0..2 {
            ui.columns(2, |cols| {
                for (i, col) in cols.iter_mut().enumerate() {
                    let idx = row * 2 + i;
                    let series = self.history.iter().map(|a| a[idx]).collect::<Vec<_>>();
                    chart(
                        col,
                        ["Processor", "Memory", "GPU engine", "Frame rate"][idx],
                        &series,
                        if idx == 3 { "FPS" } else { "%" },
                        if i == 0 { self.primary() } else { MINT },
                        false,
                        false,
                        self.layout.motion,
                    );
                }
            });
        }
        card(ui, |ui| {
            ui.strong("Game frame rate");
            sub(ui,"Drop one local live PresentMon CSV here. Use a single game capture with FrameTime or MsBetweenPresents in milliseconds. Readings expire after five seconds.");
            let mut cfg = self.cfg.lock().unwrap();
            if let Some(file) = ui
                .ctx()
                .input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                if file
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("csv"))
                    && matches!(file.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
                {
                    cfg.csv = Some(file);
                    self.pairs = Performance::default();
                    for past in &mut self.history {
                        past[3] = None;
                    }
                    self.metrics[3] = None;
                }
            }
            if let Some(p) = cfg.csv.as_ref() {
                ui.label(p.file_name().unwrap_or_default().to_string_lossy());
                if ui.button("Disconnect CSV").clicked() {
                    cfg.csv = None;
                    self.pairs = Performance::default();
                    for past in &mut self.history {
                        past[3] = None;
                    }
                    self.metrics[3] = None
                }
            }
        });
    }
    fn active_alert(&self) -> Option<&str> {
        let (at, message) = self.alert.as_ref()?;
        (self.hud.alerts && !self.dead && self.start.elapsed().as_secs().saturating_sub(*at) < 8)
            .then_some(message.as_str())
    }
    fn hud_text(&self) -> (String, String, String) {
        let health = &self.health[self.target];
        let mut line = format!(
            "{}   •   {}   •   {} loss",
            NAMES[self.target],
            ms(health.last()),
            pct(health.stats(60).loss())
        );
        let stats = ["CPU", "RAM", "3D", "FPS"]
            .into_iter()
            .zip(self.metrics)
            .map(|(k, v)| {
                format!(
                    "{k} {}",
                    v.map_or("—".into(), |n| format!(
                        "{n:.0}{}",
                        if k == "FPS" { "" } else { "%" }
                    ))
                )
            })
            .collect::<Vec<_>>()
            .join("    ");
        if self.hud.jitter {
            line.push_str(&format!(
                "   •   Jitter {}",
                health
                    .stats(60)
                    .jitter()
                    .map_or("—".into(), |x| format!("{x:.1} ms"))
            ));
        }
        if self.dead {
            line = "Waiting for fresh readings".into();
            return (line, String::new(), String::new());
        }
        let traffic = if self.hud.traffic {
            let speeds = self.traffic.back().copied().flatten().map_or_else(
                || "No adapter data".into(),
                |[down, up]| format!("↓ {down:.1}   ↑ {up:.1} Mbps"),
            );
            let rate = self.rate();
            let cap = if self.guard.stage == Stage::Paused {
                "Auto-paused".to_owned()
            } else if rate == 0 {
                "No cap".to_owned()
            } else {
                format!("{rate} Mbps")
            };
            format!("{speeds}    •    NYOR {cap}")
        } else {
            String::new()
        };
        (line, stats, traffic)
    }
    fn hud_controls(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Gaming overlay");
                if ui
                    .button(if self.overlay { "Hide" } else { "Show" })
                    .clicked()
                {
                    self.overlay = !self.overlay
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (i, k) in ["Top left", "Top right", "Bottom left", "Bottom right"]
                    .iter()
                    .enumerate()
                {
                    ui.selectable_value(&mut self.hud.corner, i, *k);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (i, k) in ["Small", "Medium", "Large"].iter().enumerate() {
                    ui.selectable_value(&mut self.hud.size, i, *k);
                }
                ui.separator();
                for (i, k) in ["Mint", "Iris", "Gold"].iter().enumerate() {
                    ui.selectable_value(
                        &mut self.hud.color,
                        i,
                        RichText::new(*k).color(ink(ui, [MINT, IRIS, GOLD][i])),
                    );
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.hud.hardware, "Hardware & FPS");
                ui.checkbox(&mut self.hud.jitter, "Jitter");
                ui.checkbox(&mut self.hud.traffic, "Traffic & NYOR cap");
                if ui
                    .checkbox(&mut self.hud.auto, "Follow game detection")
                    .changed()
                    && self.hud.auto
                {
                    self.overlay = self.game.is_some();
                }
            });
            ui.add(
                Slider::new(&mut self.hud.inset, 0..=200)
                    .suffix(" px")
                    .text("Corner inset"),
            );
            if ui
                .checkbox(&mut self.hud.alerts, "Ping alerts in app and overlay")
                .changed()
            {
                self.alert = None;
            }
            if ui
                .add(
                    Slider::new(&mut self.hud.spike_ms, 10..=250)
                        .suffix(" ms")
                        .text("Above usual ping"),
                )
                .changed()
            {
                self.detector = Detector::default();
                self.guard = Guard::default();
                self.alert = None;
            }
            sub(ui,"Cloudflare · 2 high replies or 3 timeouts in a row. Alerts are at least 30 seconds apart.");
            let (line, stats, traffic) = self.hud_text();
            self.hud.paint(ui, &line, &stats, &traffic);
        });
    }
    fn show_overlay(&self, ctx: &Context) {
        let (line, stats, traffic) = self.hud_text();
        let alert = self.active_alert().map(str::to_owned);
        let hud = self.hud;
        let scale = hud.scale();
        let w = if hud.jitter { 492. } else { 376. } * scale;
        let h = (48.
            + if alert.is_some() { 28. } else { 0. }
            + if hud.hardware { 28. } else { 0. }
            + if hud.traffic { 28. } else { 0. })
            * scale;
        let monitor = ctx
            .input(|i| i.viewport().monitor_size)
            .unwrap_or(vec2(1024., 720.));
        let inset = hud.inset as f32;
        let mx = (monitor.x - w).max(0.);
        let my = (monitor.y - h).max(0.);
        let pos = [
            if hud.corner % 2 == 0 {
                inset
            } else {
                mx - inset
            }
            .clamp(0., mx),
            if hud.corner < 2 {
                18. + inset
            } else {
                my - 44. - inset
            }
            .clamp(0., my),
        ];
        let id = ViewportId::from_hash_of("nyor.hud");
        ctx.show_viewport_deferred(
            id,
            ViewportBuilder::default()
                .with_title("NYOR HUD")
                .with_inner_size([w, h])
                .with_decorations(false)
                .with_resizable(false)
                .with_always_on_top()
                .with_active(false)
                .with_mouse_passthrough(true)
                .with_position(pos),
            move |root, _| {
                CentralPanel::default()
                    .frame(Frame::new().fill(PANEL).inner_margin(9))
                    .show_inside(root, |ui| {
                        hud.paint(ui, &line, &stats, &traffic);
                        if let Some(message) = &alert {
                            ui.label(RichText::new(message).color(GOLD).size(14. * scale));
                        }
                    });
            },
        );
        ctx.request_repaint_of(id);
    }
    fn sessions(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.show_log, false, "Game sessions");
            ui.selectable_value(&mut self.show_log, true, "Network events");
        });
        if self.show_log {
            card(ui, |ui| {
                sub(ui, "Latest 200 events · this run only");
                if ui.button("Clear events").clicked() {
                    self.log.clear();
                }
                if self.log.is_empty() {
                    sub(ui, "No events yet")
                }
                for line in &self.log {
                    ui.label(line);
                }
            });
            return;
        }
        card(ui, |ui| {
            if ui
                .checkbox(&mut self.remember, "Record game sessions on this PC")
                .changed()
                && !self.remember
            {
                self.journal
                    .update(None, self.start.elapsed().as_secs(), [Probe::Error; 3]);
            }
            sub(
                ui,
                "Keeps up to 100 summaries. Save your choice for the next launch.",
            );
            self.save_button(ui);
            if let Some(w) = &self.journal.warning {
                ui.colored_label(ink(ui, GOLD), w);
            }
            if self.confirm {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Delete all summaries").clicked() {
                        if self.journal.clear().is_err() {
                            self.notice = "Could not delete history".into();
                        }
                        self.confirm = false;
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm = false;
                    }
                });
            } else if ui.small_button("Clear saved history").clicked() {
                self.confirm = true;
            }
        });
        ui.add_space(4.);
        sub(ui,"Cloudflare latency and timeouts   /   Both counts simultaneous internet timeouts with a router reply.");
        let clock = now();
        let current = self.journal.current.is_some();
        if !current && self.journal.saved.is_empty() {
            sub(
                ui,
                "No saved games yet. Enable recording and start a matching game.",
            );
        }
        for (i, s) in self
            .journal
            .current
            .iter()
            .chain(self.journal.saved.iter())
            .take(100)
            .enumerate()
        {
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(ink(ui, IRIS), &s.game);
                    let age = clock.saturating_sub(s.started);
                    sub(
                        ui,
                        if i == 0 && current {
                            "Live".to_owned()
                        } else if age < 3600 {
                            format!("Started {} min ago", age / 60)
                        } else {
                            format!("Started {} h ago", age / 3600)
                        },
                    );
                    ui.strong(format!("{}m {:02}s", s.seconds / 60, s.seconds % 60));
                    if ui
                        .small_button("Copy report")
                        .on_hover_text("Copies the process name and session statistics")
                        .clicked()
                    {
                        ui.ctx().copy_text(s.report());
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(Id::new("copied_report"), (s.started, Instant::now()))
                        });
                    }
                    if ui
                        .ctx()
                        .data(|d| d.get_temp::<(u64, Instant)>(Id::new("copied_report")))
                        .is_some_and(|(id, t)| {
                            id == s.started && t.elapsed() < Duration::from_secs(2)
                        })
                    {
                        ui.colored_label(ink(ui, MINT), "Copied");
                    }
                });
                let avg = if s.replies > 0 {
                    format!("{:.1} ms", s.total_ms as f64 / s.replies as f64)
                } else {
                    "—".into()
                };
                let peak = if s.replies > 0 {
                    format!("{} ms", s.peak)
                } else {
                    "—".into()
                };
                sub(ui,format!("Average {avg}   •   Peak {peak}   •   Missed {} / {}   •   Both {}   •   Errors {}",s.misses,s.replies.saturating_add(s.misses),s.both,s.errors));
                if s.comparison != Comparison::default() {
                    show_comparison(ui, s.comparison);
                }
            });
        }
    }
    fn diagnostics(&mut self, ui: &mut Ui) {
        let n = self.timeline.0.len();
        let focus = self.timeline.focus();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("Connection check");
                sub(ui, format!("{n} recent rounds"));
            });
            if let Some(f) = focus {
                sub(
                    ui,
                    if f == Pattern::Clear {
                        "Current window"
                    } else {
                        "Most recent exception"
                    },
                );
                big(ui, f.title(), tint(f));
                ui.label(f.advice());
            } else {
                sub(ui, "Waiting for the first monitoring round…");
            }
        });
        card(ui, |ui| {
            ui.strong("Cloudflare ping during downloads");
            sub(
                ui,
                "Since reset · Quiet ≤1 Mbps down · Busy ≥5 Mbps down · Both require ≤1 Mbps up",
            );
            show_comparison(ui, self.comparison);
            sub(ui,"Uses adapter traffic from all apps. These measurements cannot identify the cause of lag.");
            if ui.small_button("Restart comparison").clicked() {
                self.comparison = Comparison::default();
                self.detector = Detector::default();

                self.alert = None;
            }
        });
        card(ui, |ui| {
            ui.strong("Reply timeline");
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
            let dx = r.width() / 60.;
            for i in 0..60 {
                let color = self
                    .timeline
                    .0
                    .iter()
                    .rev()
                    .nth(i)
                    .copied()
                    .map_or(BORDER, tint);
                let x = r.right() - dx * (i + 1) as f32;
                ui.painter().rect_filled(
                    Rect::from_min_size(pos2(x, r.top()), vec2(dx - 2., 36.)),
                    3.,
                    color,
                );
            }
            ui.horizontal(|ui| {
                sub(ui, "Older");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| sub(ui, "Now"));
            });
            for k in KINDS {
                let count = self.timeline.count(k);
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(10., 14.), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4., tint(k));
                    ui.label(k.title());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.strong(count.to_string());
                        let (r, _) = ui.allocate_exact_size(vec2(156., 7.), Sense::hover());
                        ui.painter().rect_filled(r, 4., BORDER);
                        if count > 0 {
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    r.min,
                                    vec2(r.width() * count as f32 / n as f32, 7.),
                                ),
                                4.,
                                tint(k),
                            );
                        }
                    });
                });
            }
        });
        card(ui, |ui| {
            ui.strong("How to read these results");
            sub(ui,"Each round checks your router, Cloudflare and Google. A local probe error takes precedence, then a router timeout. ICMP timeouts alone cannot prove a game packet was lost or identify an ISP fault.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Network health").clicked() {
                    self.page = 1;
                }
                if ui.button("Reset timeline").clicked() {
                    self.timeline = Timeline::default();
                    self.comparison = Comparison::default();
                    self.detector = Detector::default();

                    self.alert = None;
                }
            });
        });
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.save_usage();
        if self.journal.current.is_some() {
            self.journal.flush();
        }
    }
}
fn show_comparison(ui: &mut Ui, c: Comparison) {
    ui.horizontal_wrapped(|ui| {
        for (label, bucket) in [("Quiet", c.quiet), ("Busy", c.busy)] {
            let value = bucket
                .mean()
                .map_or_else(|| "—".to_string(), |v| format!("{v:.1} ms"));
            sub(
                ui,
                format!(
                    "{label}  {value}  ·  {} replies, {} missed",
                    bucket.replies, bucket.misses
                ),
            );
        }
    });
    if let Some(delta) = c.delta() {
        ui.colored_label(ink(ui, IRIS), format!("Busy minus quiet   {delta:+.1} ms"));
    } else {
        sub(ui, "Comparison needs 10 replies in each group.");
    }
}
fn tint(p: Pattern) -> Color32 {
    match p {
        Pattern::Clear => MINT,
        Pattern::Single => GOLD,
        Pattern::Both => Color32::from_rgb(255, 128, 150),
        Pattern::Router => IRIS,
        Pattern::Local => MUTED,
    }
}
trait HudView {
    fn scale(&self) -> f32;
    fn paint(&self, ui: &mut Ui, line: &str, stats: &str, traffic: &str);
}
impl HudView for Hud {
    fn scale(&self) -> f32 {
        [0.86, 1., 1.18][self.size]
    }
    fn paint(&self, ui: &mut Ui, line: &str, stats: &str, traffic: &str) {
        ui.label(
            RichText::new(line)
                .size(15. * self.scale())
                .color(ink(ui, [MINT, IRIS, GOLD][self.color])),
        );
        if !traffic.is_empty() {
            ui.label(
                RichText::new(traffic)
                    .size(14. * self.scale())
                    .color(ink(ui, Color32::WHITE)),
            );
        }
        if self.hardware {
            ui.label(
                RichText::new(stats)
                    .size(14. * self.scale())
                    .color(ink(ui, MUTED)),
            );
        }
    }
}
impl App {
    fn security(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            sub(ui, concat!("NYOR   /   ", env!("CARGO_PKG_VERSION")));
            big(ui, "Release on hold", GOLD);
            ui.label("The 1.7.0 archive remains under review. Keep quarantined files isolated.");
            sub(ui,"This panel describes application settings. It does not read your antivirus status.");
        });
        card(ui, |ui| {
            ui.strong("Download safeguards");
            for (name, value) in [
                ("Transport", "Direct HTTPS only"),
                ("Redirects", "Blocked"),
                ("Size limit", "2 GiB per file"),
                ("Automatic launch", "Off"),
                ("Browser connection", "Disabled"),
                ("Self-update", nyor::update::engine_status()),
            ] {
                ui.horizontal(|ui| {
                    sub(ui, name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.colored_label(ink(ui, MINT), value);
                    });
                });
            }
            ui.separator();
            sub(ui,"Format checks can catch mismatched files. They cannot guarantee that a download is safe.");
        });
        card(ui, |ui| {
            let v = nyor::update::view(
                &nyor::update::State::Idle,
                !nyor::update::TRUSTED_KEYS.is_empty(),
            );
            ui.strong("Updates");
            big(ui, &v.headline, GOLD);
            sub(ui, &v.detail);
            ui.separator();
            sub(
                ui,
                format!("Installed version: {}", env!("CARGO_PKG_VERSION")),
            );
            ui.horizontal(|ui| {
                ui.add_enabled(false, Button::new("Check for updates"));
                ui.add_enabled(false, Button::new("Download"));
                ui.add_enabled(false, Button::new("Install"));
            });
            sub(
                ui,
                "Updates remain disabled until security review and publisher verification are complete.",
            );
        });
        card(ui, |ui| {
            ui.strong("Local data");
            ui.label(if self.remember {
                "Game session recording is on."
            } else {
                "Game session recording is off."
            });
            sub(ui,format!("{} saved game summaries. Links and CSV paths are excluded from saved settings.",self.journal.saved.len()));
            if ui.button("Manage history").clicked() {
                self.page = 3;
                self.show_log = false
            }
        });
    }
}
/// Exercise only synthetic inputs and headless UI. No external I/O or live adapters.
pub fn offline_check() {
    let ctx = Context::default();
    let mut app = App::window_check(&ctx);
    for frame in 0..32 {
        let mut input = RawInput {
            time: Some(frame as f64 * 0.05),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1150., 760.))),
            ..Default::default()
        };
        app.input_step(&mut input);
        let _ = ctx.run_ui(input, |ui| app.paint(ui));
    }
    assert_eq!(app.page, 0);
    app.check = None;
    let (tx, rx) = std::sync::mpsc::channel();
    app.rx = rx;
    let cfg = app.cfg.lock().unwrap().clone();
    for t in 0..1200 {
        let active = t % 60 < 30;
        let probes = if t % 29 == 0 {
            [Probe::Reply(0), Probe::Timeout, Probe::Timeout]
        } else {
            [Probe::Reply(0), Probe::Reply(10), Probe::Reply(11)]
        };
        tx.send(Round {
            cfg: cfg.clone(),
            at: t,
            metrics: [Some(24.), Some(41.), None, None],
            bytes: [0, 0],
            rates: Some([1., 0.5]),
            game: active.then(|| "dnplayer.exe".to_owned()),
            probes,
            adapters: vec![],
        })
        .unwrap();
        app.update_data();
        assert_eq!(app.rate(), if active { 20 } else { 0 });
        app.page = t as usize % PAGES.len();
        app.theme = (t as usize / 32) % 5;
        app.layout.compact = t % 3 == 0;
        app.fold = t / 8 % 2 == 0;
        let size = if t / 16 % 2 == 0 {
            vec2(860., 600.)
        } else {
            vec2(1150., 760.)
        };
        let frame = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ctx| app.paint(ctx),
        );
        assert!(!ctx
            .tessellate(frame.shapes, frame.pixels_per_point)
            .is_empty());
    }
    assert_eq!(app.health[1].samples.len(), 300);
    assert_eq!(app.timeline.0.len(), 60);
    assert_eq!(app.traffic.len(), 60);
    assert_eq!(app.history.len(), 60);
    assert!(app.log.len() <= 200 && app.path.is_none() && app.tray.is_none() && app.job.is_none());
}
fn nav_icon(p: &Painter, o: Pos2, index: usize, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    let line = |points: &[(f32, f32)]| {
        for pair in points.windows(2) {
            p.line_segment(
                [
                    o + vec2(pair[0].0, pair[0].1),
                    o + vec2(pair[1].0, pair[1].1),
                ],
                stroke,
            );
        }
    };
    match index {
        0 => {
            for x in [-4., 4.] {
                for y in [-4., 4.] {
                    p.rect_filled(
                        Rect::from_center_size(o + vec2(x, y), vec2(6., 6.)),
                        1.,
                        color,
                    );
                }
            }
        }
        1 => line(&[
            (-8., 0.),
            (-4., 0.),
            (-2., -6.),
            (2., 6.),
            (4., 0.),
            (8., 0.),
        ]),
        2 => line(&[(-5., -7.), (6., 0.), (-5., 7.), (-5., -7.)]),
        3 => {
            p.circle_stroke(o, 7., stroke);
            line(&[(0., -5.), (0., 0.), (4., 2.)]);
        }
        4 => {
            for (x, y) in [(3., -5.), (-3., 0.), (2., 5.)] {
                line(&[(-7., y), (7., y)]);
                p.circle_filled(o + vec2(x, y), 2., color);
            }
        }
        5 => {
            for (x, y) in [(-5., -1.), (0., -7.), (5., -4.)] {
                line(&[(x, 6.), (x, y)]);
            }
        }
        6 => {
            p.circle_stroke(o - vec2(2., 2.), 5.5, stroke);
            line(&[(2., 2.), (7., 7.)]);
        }
        _ => {
            line(&[
                (0., -8.),
                (6., -5.),
                (6., 2.),
                (4., 5.),
                (0., 8.),
                (-4., 5.),
                (-6., 2.),
                (-6., -5.),
                (0., -8.),
            ]);
            line(&[(-3., 0.), (-1., 2.), (3., -2.)]);
        }
    }
}
const PALETTES: [(Color32, Color32, Color32); 5] = [
    (BG, PANEL, IRIS),
    (Color32::BLACK, Color32::from_rgb(13, 17, 19), MINT),
    (
        Color32::from_rgb(5, 15, 28),
        Color32::from_rgb(13, 29, 47),
        Color32::from_rgb(121, 199, 255),
    ),
    (
        Color32::from_rgb(23, 11, 20),
        Color32::from_rgb(41, 22, 35),
        Color32::from_rgb(255, 165, 180),
    ),
    (
        Color32::from_rgb(243, 244, 250),
        Color32::WHITE,
        Color32::from_rgb(78, 55, 168),
    ),
];
impl App {
    fn primary(&self) -> Color32 {
        let Some([r, g, b]) = self.accent else {
            return PALETTES[self.theme].2;
        };
        let color = Color32::from_rgb(r, g, b);
        if self.theme == 4 {
            if color.intensity() > 0.45 {
                color.lerp_to_gamma(Color32::BLACK, 0.55)
            } else {
                color
            }
        } else if color.intensity() < 0.55 {
            color.lerp_to_gamma(Color32::WHITE, 0.55)
        } else {
            color
        }
    }
    fn appearance(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.strong("Appearance");
            ui.horizontal_wrapped(|ui| {
                for (i, name) in ["Iris dark", "AMOLED", "Ocean", "Rose", "Light"]
                    .into_iter()
                    .enumerate()
                {
                    if ui
                        .selectable_label(self.theme == i, RichText::new(name))
                        .clicked()
                    {
                        self.theme = i;
                        self.accent = None;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                sub(ui, "Custom accent");
                let mut rgb = self
                    .accent
                    .unwrap_or(self.primary().to_array()[..3].try_into().unwrap());
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    self.accent = Some(rgb);
                }
                if ui.small_button("Reset accent").clicked() {
                    self.accent = None
                }
                ui.colored_label(self.primary(), "Preview");
            });
            sub(
                ui,
                "Accents adjust for contrast. Save to keep your changes.",
            );
        });
    }
}
