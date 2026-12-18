use std::sync::mpsc::{channel, Receiver};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};
pub struct Tray {
    _icon: TrayIcon,
    pub events: Receiver<String>,
}
impl Tray {
    pub fn new(ctx: &eframe::egui::Context) -> Option<Self> {
        let menu = Menu::new();
        for (id, label) in [
            ("open", "Open NYOR"),
            ("overlay", "Toggle gaming overlay"),
            ("auto", "Auto mode"),
            ("gaming", "Gaming mode"),
            ("normal", "Normal mode"),
            ("exit", "Exit NYOR"),
        ] {
            menu.append(&MenuItem::with_id(id, label, true, None))
                .ok()?;
        }
        let mut pixels = Vec::new();
        for y in 0i32..32 {
            for x in 0i32..32 {
                let c = if (6..=25).contains(&y)
                    && ((x - 7).abs() < 2 || (x - 24).abs() < 2 || (x - y).abs() < 2)
                {
                    [193, 179, 255, 255]
                } else {
                    [16, 16, 29, 255]
                };
                pixels.extend(c);
            }
        }
        let icon = TrayIconBuilder::new()
            .with_tooltip("NYOR Network Manager")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(true)
            .with_icon(Icon::from_rgba(pixels, 32, 32).ok()?)
            .build()
            .ok()?;
        let (tx, events) = channel();
        let wake = ctx.clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            let _ = tx.send(e.id.0);
            wake.request_repaint_of(eframe::egui::ViewportId::ROOT);
        }));
        Some(Self {
            _icon: icon,
            events,
        })
    }
}
