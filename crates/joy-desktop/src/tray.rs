use crate::locale::{russian, tr};
use crate::{
    devices::{same_physical, same_selection, unique},
    protocol::Snapshot,
};
use joy_core::Mode;
use std::{collections::HashMap, sync::mpsc};
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{IsMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu},
};
#[derive(Clone, Debug)]
pub enum Action {
    Open,
    Settings,
    Toggle,
    Cancel,
    DesktopInputOff,
    Overlay,
    Quit,
    Mode(Mode),
    Primary(Option<String>),
    Secondary(Option<String>),
}
#[derive(Clone, PartialEq, Eq)]
struct Key {
    devices: Vec<crate::protocol::Device>,
    primary: Option<String>,
    secondary: Option<String>,
    mode: Mode,
    active: bool,
    overlay: bool,
    busy: bool,
    desktop_armed: bool,
    can_enable: bool,
    worker: bool,
    russian: bool,
}
pub struct Tray {
    icon: TrayIcon,
    key: Option<Key>,
    actions: HashMap<MenuId, Action>,
    events: mpsc::Receiver<MenuId>,
}
impl Tray {
    pub fn new(ctx: &eframe::egui::Context) -> Result<Self, String> {
        let icon = TrayIconBuilder::new()
            .with_tooltip("Portable Joy")
            .with_icon(mode_icon(None)?)
            .with_menu(Box::new(Menu::new()))
            .build()
            .map_err(|e| e.to_string())?;
        let (tx, events) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            let _ = tx.send(e.id.clone());
            ctx.request_repaint();
        }));
        Ok(Self {
            icon,
            key: None,
            actions: HashMap::new(),
            events,
        })
    }
    pub fn drain(&self) -> Vec<Action> {
        self.events
            .try_iter()
            .filter_map(|id| self.actions.get(&id).cloned())
            .collect()
    }
    pub fn update(
        &mut self,
        s: &Snapshot,
        overlay: bool,
        busy: bool,
        worker: bool,
    ) -> Result<(), String> {
        let can_enable =
            (s.selected.is_some() || s.secondary.is_some() || s.config.universal.has_desktop())
                && unique(&s.devices, s.selected.as_deref())
                && unique(&s.devices, s.secondary.as_deref())
                && !same_physical(&s.devices, s.selected.as_deref(), s.secondary.as_deref());
        let key = Key {
            devices: s.devices.clone(),
            primary: s.selected.clone(),
            secondary: s.secondary.clone(),
            mode: s.mode,
            active: s.active,
            overlay,
            busy,
            desktop_armed: s.desktop_armed,
            can_enable,
            worker,
            russian: russian(),
        };
        if self.key.as_ref() == Some(&key) {
            return Ok(());
        }
        let menu = Menu::new();
        let mut actions = HashMap::new();
        let mut item = |text: &str, enabled: bool, action: Action| {
            let i = MenuItem::new(tr(text).replace('&', "&&"), enabled, None);
            actions.insert(i.id().clone(), action);
            i
        };
        let open = item("Open Portable Joy", true, Action::Open);
        let settings = item("Settings", true, Action::Settings);
        let primary = Submenu::new(tr("Primary"), !busy);
        let secondary = Submenu::new(tr("Secondary"), !busy);
        let modes = Submenu::new(tr("Mode"), !busy);
        primary
            .append(&item(
                if s.selected.is_none() {
                    "✓ None"
                } else {
                    "None"
                },
                true,
                Action::Primary(None),
            ))
            .map_err(|e| e.to_string())?;
        secondary
            .append(&item(
                if s.secondary.is_none() {
                    "✓ None"
                } else {
                    "None"
                },
                true,
                Action::Secondary(None),
            ))
            .map_err(|e| e.to_string())?;
        for d in &s.devices {
            let identifiable = unique(&s.devices, Some(&d.key));
            if !same_physical(&s.devices, s.secondary.as_deref(), Some(&d.key)) {
                primary
                    .append(&item(
                        &format!(
                            "{}{} · #{}",
                            if same_selection(s.selected.as_deref(), Some(&d.key)) {
                                "✓ "
                            } else {
                                ""
                            },
                            d.name,
                            d.id
                        ),
                        identifiable,
                        Action::Primary(Some(d.key.clone())),
                    ))
                    .map_err(|e| e.to_string())?;
            }
            if !same_physical(&s.devices, s.selected.as_deref(), Some(&d.key)) {
                secondary
                    .append(&item(
                        &format!(
                            "{}{} · #{}",
                            if same_selection(s.secondary.as_deref(), Some(&d.key)) {
                                "✓ "
                            } else {
                                ""
                            },
                            d.name,
                            d.id
                        ),
                        identifiable,
                        Action::Secondary(Some(d.key.clone())),
                    ))
                    .map_err(|e| e.to_string())?;
            }
        }
        for m in Mode::ALL {
            modes
                .append(&item(
                    &format!("{}{}", if m == s.mode { "✓ " } else { "" }, m.name()),
                    true,
                    Action::Mode(m),
                ))
                .map_err(|e| e.to_string())?;
        }
        let overlay_item = item(
            if overlay { "✓ Overlay" } else { "Overlay" },
            true,
            Action::Overlay,
        );
        let toggle = item(
            if s.active { "Disable" } else { "Enable" },
            !busy && (s.active || can_enable),
            Action::Toggle,
        );
        let desktop_off = item(
            "Disarm keyboard / mouse",
            !busy && s.desktop_armed,
            Action::DesktopInputOff,
        );
        let cancel = item("Cancel input session", worker && !s.active, Action::Cancel);
        let quit = item("Exit", true, Action::Quit);
        let sep = PredefinedMenuItem::separator();
        let sep2 = PredefinedMenuItem::separator();
        for i in [
            &open as &dyn IsMenuItem,
            &settings,
            &sep,
            &primary,
            &secondary,
            &modes,
            &overlay_item,
            &toggle,
            &desktop_off,
            &cancel,
            &sep2,
            &quit,
        ] {
            menu.append(i).map_err(|e| e.to_string())?;
        }
        self.icon
            .set_icon(Some(mode_icon(s.active.then_some(s.mode))?))
            .map_err(|e| e.to_string())?;
        self.icon
            .set_tooltip(Some(format!(
                "Portable Joy — {}",
                if s.active {
                    s.mode.name()
                } else {
                    tr("Disabled")
                }
            )))
            .map_err(|e| e.to_string())?;
        self.icon.set_menu(Some(Box::new(menu)));
        self.actions = actions;
        self.key = Some(key);
        Ok(())
    }
}
fn mode_icon(mode: Option<Mode>) -> Result<Icon, String> {
    // Pixel shapes distinguish modes even without color: one dot left/right, two dots, split bar.
    let mut rgba = vec![0u8; 32 * 32 * 4];
    let blue = [84, 168, 255, 255];
    let violet = [181, 160, 255, 255];
    let gray = [135, 142, 153, 255];
    let white = [236, 239, 244, 255];
    for y in 0..32i32 {
        for x in 0..32i32 {
            let mut c = [0; 4];
            if ((x - 9) * (x - 9) + (y - 17) * (y - 17) <= 64)
                || ((x - 23) * (x - 23) + (y - 17) * (y - 17) <= 64)
                || ((9..=23).contains(&x) && (9..=23).contains(&y))
            {
                c = [30, 34, 43, 255];
            }
            let l = (x - 9) * (x - 9) + (y - 16) * (y - 16) <= 16;
            let r = (x - 23) * (x - 23) + (y - 16) * (y - 16) <= 16;
            if l {
                c = if matches!(mode, Some(Mode::P1 | Mode::Dual | Mode::Split)) {
                    blue
                } else {
                    gray
                };
            }
            if r {
                c = if matches!(mode, Some(Mode::P2 | Mode::Dual | Mode::Split)) {
                    violet
                } else {
                    gray
                };
            }
            if mode == Some(Mode::Split) && (15..=17).contains(&x) && (7..=25).contains(&y) {
                c = white;
            }
            if mode == Some(Mode::Dual) && (13..=19).contains(&x) && (15..=17).contains(&y) {
                c = white;
            }
            if mode.is_none() && (x - y).abs() <= 1 && (7..=25).contains(&x) {
                c = white;
            }
            let i = ((y * 32 + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&c);
        }
    }
    Icon::from_rgba(rgba, 32, 32).map_err(|e| e.to_string())
}
