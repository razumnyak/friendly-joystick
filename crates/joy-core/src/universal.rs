//! Independent keyboard, pointer and extra-player routes. No platform calls.
use crate::{
    Binding, Config, Control, Mode, Player, State,
    advanced::{self, Settings},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const MAX_OUTPUTS: usize = 4;
fn default_count() -> u8 {
    2
}
fn default_speed() -> u16 {
    1600
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Space,
    Enter,
    Tab,
    Backspace,
    LeftShift,
    RightShift,
    LeftCtrl,
    RightCtrl,
    LeftAlt,
    RightAlt,
    Up,
    Down,
    Left,
    Right,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
}
impl Key {
    pub const ALL: [Self; 62] = [
        Self::A,
        Self::B,
        Self::C,
        Self::D,
        Self::E,
        Self::F,
        Self::G,
        Self::H,
        Self::I,
        Self::J,
        Self::K,
        Self::L,
        Self::M,
        Self::N,
        Self::O,
        Self::P,
        Self::Q,
        Self::R,
        Self::S,
        Self::T,
        Self::U,
        Self::V,
        Self::W,
        Self::X,
        Self::Y,
        Self::Z,
        Self::Digit0,
        Self::Digit1,
        Self::Digit2,
        Self::Digit3,
        Self::Digit4,
        Self::Digit5,
        Self::Digit6,
        Self::Digit7,
        Self::Digit8,
        Self::Digit9,
        Self::Space,
        Self::Enter,
        Self::Tab,
        Self::Backspace,
        Self::LeftShift,
        Self::RightShift,
        Self::LeftCtrl,
        Self::RightCtrl,
        Self::LeftAlt,
        Self::RightAlt,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::F1,
        Self::F2,
        Self::F3,
        Self::F4,
        Self::F5,
        Self::F6,
        Self::F7,
        Self::F8,
        Self::F9,
        Self::F10,
        Self::F11,
        Self::F12,
    ];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Source {
    Key(Key),
    MouseButton(MouseButton),
    MouseX,
    MouseY,
    Primary(Control),
    Secondary(Control),
}
impl Source {
    pub fn desktop(self) -> bool {
        !matches!(self, Self::Primary(_) | Self::Secondary(_))
    }
    pub fn control(self) -> Control {
        match self {
            Self::MouseX => Control::LX,
            Self::MouseY => Control::LY,
            Self::Primary(c) | Self::Secondary(c) => c,
            _ => Control::A,
        }
    }
    pub fn choices() -> Vec<Self> {
        let mut out: Vec<Self> = Key::ALL.into_iter().map(Self::Key).collect();
        out.extend(
            [
                MouseButton::Left,
                MouseButton::Right,
                MouseButton::Middle,
                MouseButton::Back,
                MouseButton::Forward,
            ]
            .map(Self::MouseButton),
        );
        out.extend([Self::MouseX, Self::MouseY]);
        out.extend(Control::ALL.map(Self::Primary));
        out.extend(Control::ALL.map(Self::Secondary));
        out
    }
    pub fn label(self) -> String {
        match self {
            Self::Key(k) => format!("Key {k:?}"),
            Self::MouseButton(b) => format!("Mouse {b:?}"),
            Self::MouseX => "Mouse X".into(),
            Self::MouseY => "Mouse Y".into(),
            Self::Primary(c) => format!("Primary {}", c.name()),
            Self::Secondary(c) => format!("Secondary {}", c.name()),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub source: Source,
    pub slot: u8,
    pub target: Control,
    #[serde(default)]
    pub settings: Settings,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseMotion {
    #[default]
    Cursor,
    RawRelative,
    RelativeEvents,
}
impl MouseMotion {
    pub fn is_cursor(value: &Self) -> bool {
        *value == Self::Cursor
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UniversalConfig {
    pub output_count: u8,
    pub mouse_full_speed: u16,
    #[serde(skip_serializing_if = "MouseMotion::is_cursor")]
    pub mouse_motion: MouseMotion,
    pub routes: [Vec<Route>; 4],
}
impl Default for UniversalConfig {
    fn default() -> Self {
        Self {
            output_count: default_count(),
            mouse_full_speed: default_speed(),
            mouse_motion: MouseMotion::default(),
            routes: std::array::from_fn(|_| Vec::new()),
        }
    }
}
pub fn is_default(config: &UniversalConfig) -> bool {
    config == &UniversalConfig::default()
}
impl UniversalConfig {
    pub fn has_desktop(&self) -> bool {
        self.routes.iter().flatten().any(|r| r.source.desktop())
    }
    pub fn sources(&self, mode: Mode) -> Vec<Source> {
        let mut sources = Vec::new();
        for r in &self.routes[mode.index()] {
            if r.source.desktop() && !sources.contains(&r.source) {
                sources.push(r.source);
            }
        }
        sources
    }
    pub fn validate(&self, config: &Config) -> Result<(), String> {
        self.validate_banks(
            &config.profiles,
            &config.secondary_profiles,
            &config.primary_advanced,
            &config.secondary_advanced,
        )
    }
    pub(crate) fn validate_banks(
        &self,
        primary: &[Vec<Binding>; 4],
        secondary: &[Vec<Binding>; 4],
        primary_advanced: &[advanced::AdvancedProfile; 4],
        secondary_advanced: &[advanced::AdvancedProfile; 4],
    ) -> Result<(), String> {
        if !(2..=4).contains(&self.output_count) {
            return Err("Choose two to four virtual controllers".into());
        }
        if !(100..=20000).contains(&self.mouse_full_speed) {
            return Err("Mouse full speed must be 100–20000 movement units/s".into());
        }
        for mode in Mode::ALL {
            let rules = &self.routes[mode.index()];
            if rules.len() > 256 {
                return Err("At most 256 universal bindings per mode".into());
            }
            for (i, r) in rules.iter().enumerate() {
                if r.slot == 0
                    || r.slot > self.output_count
                    || (mode == Mode::P1 && r.slot != 1)
                    || (mode == Mode::P2 && r.slot != 2)
                {
                    return Err("Universal binding targets an inactive player".into());
                }
                if rules[..i].iter().any(|old| {
                    old.source == r.source && (mode == Mode::Split || old.slot == r.slot)
                }) {
                    return Err("Duplicate universal source/player or Split binding".into());
                }
                if !(1..=100).contains(&r.settings.threshold)
                    || !(1..=100).contains(&r.settings.strength)
                    || !r.settings.modifiers.is_empty()
                    || r.settings.hysteresis != 0
                {
                    return Err(
                        "Universal routes support threshold, direction and strength only".into(),
                    );
                }
                if let Source::Primary(c) | Source::Secondary(c) = r.source {
                    if r.slot <= 2 {
                        return Err("Use the existing gamepad editor for P1/P2 routes".into());
                    }
                    if mode == Mode::Split {
                        let is_secondary = matches!(r.source, Source::Secondary(_));
                        let bank = if is_secondary { secondary } else { primary };
                        let layers = if is_secondary {
                            secondary_advanced
                        } else {
                            primary_advanced
                        };
                        if bank[mode.index()].iter().any(|b| b.source == c)
                            || layers[mode.index()]
                                .layers
                                .iter()
                                .any(|l| l.bindings.iter().any(|b| b.source == c))
                        {
                            return Err("Clear the existing Split binding for this gamepad control before routing it to P3/P4".into());
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
/// Pointer velocity is independent of the configured worker rate. No movement means neutral.
pub fn pointer_axis(delta: f64, seconds: f64, full_speed: u16) -> i32 {
    if !delta.is_finite()
        || !seconds.is_finite()
        || seconds <= 0.0
        || seconds > 0.25
        || full_speed == 0
    {
        return 0;
    }
    let fraction = (delta / seconds / f64::from(full_speed)).clamp(-1.0, 1.0);
    (fraction * if fraction < 0.0 { 32768.0 } else { 32767.0 }).round() as i32
}
/// Merge independent routes into the existing P1/P2 reports. All reports are rebuilt each tick.
pub fn combine(
    config: &Config,
    mode: Mode,
    base: [State; 2],
    pads: [Option<State>; 2],
    desktop: &HashMap<Source, i32>,
) -> [State; MAX_OUTPUTS] {
    let mut out = [State::default(); MAX_OUTPUTS];
    out[..2].copy_from_slice(&base);
    let muted = config.muted(mode, pads[0]);
    for i in 0..2 {
        if muted[i] {
            out[i] = State::default();
        }
    }
    if config.universal.routes[mode.index()].is_empty() {
        return out;
    }
    // Opposite desktop buttons cancel rather than winning by rule order.
    let mut positive = [[0i32; 4]; MAX_OUTPUTS];
    let mut negative = [[0i32; 4]; MAX_OUTPUTS];
    let prepared = std::array::from_fn::<_, 2, _>(|i| {
        pads[i].map(|s| {
            let s = advanced::prepared(config, mode, i == 1, s);
            advanced::effective(config, mode, i == 1, s).2
        })
    });
    for r in &config.universal.routes[mode.index()] {
        let Some(slot) = r
            .slot
            .checked_sub(1)
            .map(usize::from)
            .filter(|i| *i < MAX_OUTPUTS && *i < usize::from(config.universal.output_count))
        else {
            continue;
        };
        if slot < 2 && muted[slot] {
            continue;
        }
        let value = match r.source {
            Source::Primary(c) => prepared[0].map(|s| s.value(c)),
            Source::Secondary(c) => prepared[1].map(|s| s.value(c)),
            source => desktop.get(&source).copied(),
        };
        let Some(value) = value else {
            continue;
        };
        let binding = Binding {
            source: r.source.control(),
            player: Player::P1,
            target: r.target,
        };
        let converted = advanced::convert(binding, value, &r.settings);
        if r.source.desktop() && r.source.control().kind() == 2 && r.target.kind() == 0 {
            let axis = match r.target {
                Control::LX => 0,
                Control::LY => 1,
                Control::RX => 2,
                Control::RY => 3,
                _ => unreachable!(),
            };
            if converted > 0 {
                positive[slot][axis] = positive[slot][axis].max(converted);
            } else {
                negative[slot][axis] = negative[slot][axis].max(-converted);
            }
        } else {
            out[slot].merge(r.target, converted);
        }
    }
    for slot in 0..MAX_OUTPUTS {
        for (i, axis) in [Control::LX, Control::LY, Control::RX, Control::RY]
            .into_iter()
            .enumerate()
        {
            let p = positive[slot][i];
            let n = negative[slot][i];
            let value = if p > 0 && n > 0 && (p - n).abs() <= 1 {
                0
            } else {
                p - n
            };
            out[slot].merge(axis, value);
        }
    }
    out
}
