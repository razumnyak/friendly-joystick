//! Controller drawings and a local editor navigator. No OS input injection.
use crate::locale::tr;
use eframe::egui::{self, Color32, Rect, Stroke, Ui, Vec2};
use joy_core::{Config, Control, Mode, Player, State, normalized};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Xbox,
    DualSense,
}
impl Layout {
    pub fn from_vendor(vid: u16) -> Self {
        if vid == 0x054c {
            Self::DualSense
        } else {
            Self::Xbox
        }
    }
    fn caption(self, c: Control) -> &'static str {
        match (self, c) {
            (Self::DualSense, Control::A) => "×",
            (Self::DualSense, Control::B) => "○",
            (Self::DualSense, Control::X) => "□",
            (Self::DualSense, Control::Y) => "△",
            (Self::DualSense, Control::LB) => "L1",
            (Self::DualSense, Control::RB) => "R1",
            (Self::DualSense, Control::LT) => "L2",
            (Self::DualSense, Control::RT) => "R2",
            (_, Control::Up) => "↑",
            (_, Control::Down) => "↓",
            (_, Control::Left) => "←",
            (_, Control::Right) => "→",
            (_, Control::Back) => "−",
            (_, Control::Start) => "+",
            (_, Control::Guide) => "G",
            _ => c.name(),
        }
    }
}
pub fn active(s: State, c: Control) -> bool {
    match c.kind() {
        0 => s.value(c).abs() > 4000,
        1 => s.value(c) > 16,
        _ => s.pressed(c),
    }
}
pub fn controller(
    ui: &mut Ui,
    layout: Layout,
    s: Option<State>,
    accent: Color32,
    selected: Option<Control>,
    edit: bool,
) -> Option<Control> {
    let width = ui.available_width().max(1.0);
    let scale = (width / 300.0).min(1.5);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 172.0 * scale), egui::Sense::hover());
    let origin = rect.center() - Vec2::new(150.0, 86.0) * scale;
    let pos = |x: f32, y: f32| origin + Vec2::new(x, y) * scale;
    let area = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_max(pos(x, y), pos(x + w, y + h));
    let p = ui.painter_at(rect);
    let v = ui.visuals();
    let fg = v.text_color();
    let line = v.widgets.noninteractive.bg_stroke.color;
    let body = if layout == Layout::DualSense {
        if v.dark_mode {
            Color32::from_rgb(183, 188, 199)
        } else {
            Color32::from_rgb(216, 221, 229)
        }
    } else {
        v.widgets.inactive.bg_fill
    };
    let inset = if layout == Layout::DualSense {
        Color32::from_rgb(47, 51, 61)
    } else {
        v.extreme_bg_color
    };
    let state = s.unwrap_or_default();
    let mut picked = None;
    for (x, sign) in [(64.0, -1.0), (236.0, 1.0)] {
        p.add(egui::Shape::convex_polygon(
            vec![
                pos(x - 30.0, 67.0),
                pos(x + 30.0, 67.0),
                pos(x + 24.0 + sign * 12.0, 146.0),
                pos(x + sign * 14.0, 160.0),
                pos(x - 22.0 + sign * 12.0, 152.0),
            ],
            body,
            Stroke::new(1.0, line),
        ));
        p.circle_filled(pos(x + sign * 8.0, 142.0), 23.0 * scale, body);
    }
    p.rect_filled(area(36.0, 24.0, 228.0, 114.0), 34.0, body);
    if layout == Layout::DualSense {
        p.rect_filled(area(108.0, 33.0, 84.0, 37.0), 8.0, inset);
        p.rect_filled(
            area(111.0, 36.0, 78.0, 2.0),
            1.0,
            accent.gamma_multiply(0.6),
        );
    }
    let left_stick = if layout == Layout::Xbox {
        (81.0, 65.0)
    } else {
        (116.0, 111.0)
    };
    let dpad = if layout == Layout::Xbox {
        (116.0, 115.0)
    } else {
        (81.0, 65.0)
    };
    // Individual hit regions share the same geometry as the drawing.
    let mut control =
        |ui: &mut Ui, c: Control, x: f32, y: f32, w: f32, h: f32, caption: &str, kind: u8| {
            let r = area(x - w / 2.0, y - h / 2.0, w, h);
            let response = ui.interact(
                r,
                ui.id().with(("pad-control", c)),
                if edit {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                },
            );
            let on = s.is_some_and(|s| active(s, c));
            let focus = selected == Some(c) || response.has_focus();
            let fill = if on {
                accent
            } else if response.hovered() && edit {
                ui.visuals().widgets.hovered.bg_fill
            } else {
                inset
            };
            if kind == 0 {
                p.circle_filled(pos(x, y), w / 2.0 * scale, fill);
                if focus {
                    p.circle_stroke(pos(x, y), w / 2.0 * scale + 1.0, Stroke::new(2.0, accent));
                }
            } else {
                p.rect_filled(r, 4.0, fill);
                if focus {
                    p.rect_stroke(r, 4.0, Stroke::new(2.0, accent), egui::StrokeKind::Inside);
                }
            }
            let text_color = if on {
                Color32::from_rgb(16, 20, 27)
            } else if layout == Layout::DualSense {
                Color32::WHITE
            } else {
                fg
            };
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                caption,
                egui::FontId::monospace(10.0 * scale),
                text_color,
            );
            if edit && response.clicked() {
                picked = Some(c);
            }
            if edit {
                response.on_hover_text(c.name());
            }
        };
    for (x, c, i) in [(76.0, Control::LT, 0), (224.0, Control::RT, 1)] {
        control(ui, c, x, 10.0, 65.0, 18.0, layout.caption(c), 1);
        p.rect_filled(
            area(x - 30.0, 18.0, 60.0 * state.triggers[i] as f32 / 255.0, 3.0),
            1.0,
            accent,
        );
    }
    for (x, c) in [(73.0, Control::LB), (227.0, Control::RB)] {
        control(ui, c, x, 32.0, 47.0, 15.0, layout.caption(c), 1);
    }
    for (x, y, c) in [
        (220.0, 46.0, Control::Y),
        (202.0, 64.0, Control::X),
        (238.0, 64.0, Control::B),
        (220.0, 82.0, Control::A),
    ] {
        control(ui, c, x, y, 17.0, 17.0, layout.caption(c), 0);
    }
    for (dx, dy, c) in [
        (0.0, -15.0, Control::Up),
        (-15.0, 0.0, Control::Left),
        (15.0, 0.0, Control::Right),
        (0.0, 15.0, Control::Down),
    ] {
        control(
            ui,
            c,
            dpad.0 + dx,
            dpad.1 + dy,
            14.0,
            14.0,
            layout.caption(c),
            1,
        );
    }
    for (x, y, c) in [
        (101.0, 82.0, Control::Back),
        (177.0, 82.0, Control::Start),
        (150.0, 82.0, Control::Guide),
    ] {
        control(ui, c, x, y, 14.0, 14.0, layout.caption(c), 0);
    }
    for (i, (x, y)) in [left_stick, (184.0, 115.0)].into_iter().enumerate() {
        let (cx, cy, press) = if i == 0 {
            (Control::LX, Control::LY, Control::L3)
        } else {
            (Control::RX, Control::RY, Control::R3)
        };
        let center = pos(x, y);
        p.circle_filled(center, 24.0 * scale, inset);
        p.circle_stroke(center, 24.0 * scale, Stroke::new(1.0, line));
        let offset = Vec2::new(
            normalized(state.axes[i * 2]),
            -normalized(state.axes[i * 2 + 1]),
        ) * 12.0
            * scale;
        p.circle_filled(
            center + offset,
            10.0 * scale,
            accent.gamma_multiply(if s.is_some() { 1.0 } else { 0.3 }),
        );
        control(ui, cx, x + 17.0, y, 12.0, 15.0, "X", 1);
        control(ui, cy, x, y - 18.0, 15.0, 12.0, "Y", 1);
        control(
            ui,
            press,
            x,
            y,
            14.0,
            14.0,
            if i == 0 { "L3" } else { "R3" },
            0,
        );
    }
    picked
}

/// Use the exact routing implementation for the preview, including layers, chords and mute.
pub fn routes(
    ui: &mut Ui,
    config: &Config,
    mode: Mode,
    secondary: bool,
    raw: Option<State>,
    primary: Option<State>,
    selected: Option<Control>,
    outputs: [State; 2],
) {
    let prepared = joy_core::advanced::prepared(config, mode, secondary, raw.unwrap_or_default());
    let (bindings, rules, _source) =
        joy_core::advanced::effective(config, mode, secondary, prepared);
    let muted = config.muted(mode, primary);
    let default = joy_core::advanced::Settings::default();
    let layer = joy_core::advanced::active_layer(config.advanced(secondary, mode), prepared);
    if let Some(layer) = layer {
        ui.label(format!("{}: {}", tr("Layer"), layer.name));
    }
    let filtered: Vec<_> = bindings
        .iter()
        .filter(|b| selected.is_none_or(|c| c == b.source))
        .collect();
    if filtered.is_empty() {
        ui.label(tr("Unbound"));
        return;
    }
    egui::Grid::new("effective-routes")
        .num_columns(3)
        .spacing([12.0, 5.0])
        .show(ui, |ui| {
            ui.label(tr("Input"));
            ui.label(tr("Target"));
            ui.label(tr("Merged output"));
            ui.end_row();
            for b in filtered {
                let setting = rules
                    .iter()
                    .find(|r| r.binding == *b)
                    .map(|r| &r.settings)
                    .unwrap_or(&default);
                let allowed = raw.is_some()
                    && !muted[b.player.index()]
                    && setting.modifiers.iter().all(|c| prepared.pressed(*c));
                let value = outputs[b.player.index()].value(b.target);
                let color = if b.player == Player::P1 {
                    super::desktop::P1
                } else {
                    super::desktop::P2
                };
                ui.label(b.source.name());
                ui.colored_label(
                    super::desktop::tone(ui, color),
                    format!("→ P{} {}", b.player.index() + 1, b.target.name()),
                );
                if muted[b.player.index()] {
                    ui.label(tr("Muted"));
                } else if raw.is_none() {
                    ui.label(tr("No input"));
                } else if !allowed {
                    ui.label(tr("Condition not met"));
                } else {
                    ui.monospace(value.to_string());
                }
                ui.end_row();
            }
        });
}

#[derive(Default)]
pub struct Navigator {
    gate: crate::navigation::EdgeGate,
    pub player: usize,
    pub candidate: usize,
    pub choice: bool,
}
impl Navigator {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn edges(&mut self, identity: Option<&str>, state: Option<State>) -> u16 {
        self.gate.edges(true, identity, state)
    }
}
