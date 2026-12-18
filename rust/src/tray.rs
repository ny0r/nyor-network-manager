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
        let image = eframe::icon_data::from_png_bytes(include_bytes!("../assets/tray.png")).ok()?;
        let icon = TrayIconBuilder::new()
            .with_tooltip("NYOR Network Manager")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(true)
            .with_icon(Icon::from_rgba(image.rgba, image.width, image.height).ok()?)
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
