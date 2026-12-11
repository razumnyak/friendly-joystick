//! Platform-independent normalized state, configuration and routing.
use serde::{Deserialize, Serialize};
pub mod advanced;
pub mod config_tools;
pub mod device_engine;
mod legacy;
pub mod performance;
pub mod universal;
use advanced::{AdvancedProfile, Preset, advanced_empty, empty_advanced};
pub use legacy::{ImportReport, LegacyConfig, OverlayImport, RawMapping, RawSelection};
fn default_true() -> bool {
    true
}
fn default_rumble_strength() -> u8 {
    100
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    P1,
    P2,
    Dual,
    Split,
}
impl Mode {
    pub const ALL: [Self; 4] = [Self::P1, Self::P2, Self::Dual, Self::Split];
    pub fn index(self) -> usize {
        match self {
            Self::P1 => 0,
            Self::P2 => 1,
            Self::Dual => 2,
            Self::Split => 3,
        }
    }
    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % 4]
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::P1 => "P1",
            Self::P2 => "P2",
            Self::Dual => "Dual",
            Self::Split => "Split",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Control {
    LX,
    LY,
    RX,
    RY,
    LT,
    RT,
    A,
    B,
    X,
    Y,
    LB,
    RB,
    L3,
    R3,
    Up,
    Down,
    Left,
    Right,
    Start,
    Back,
    Guide,
}
impl Control {
    pub const ALL: [Self; 21] = [
        Self::LX,
        Self::LY,
        Self::RX,
        Self::RY,
        Self::LT,
        Self::RT,
        Self::A,
        Self::B,
        Self::X,
        Self::Y,
        Self::LB,
        Self::RB,
        Self::L3,
        Self::R3,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Start,
        Self::Back,
        Self::Guide,
    ];
    pub const BUTTONS: [Self; 15] = [
        Self::A,
        Self::B,
        Self::X,
        Self::Y,
        Self::LB,
        Self::RB,
        Self::L3,
        Self::R3,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Start,
        Self::Back,
        Self::Guide,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::LX => "LX",
            Self::LY => "LY",
            Self::RX => "RX",
            Self::RY => "RY",
            Self::LT => "LT",
            Self::RT => "RT",
            Self::A => "A",
            Self::B => "B",
            Self::X => "X",
            Self::Y => "Y",
            Self::LB => "LB",
            Self::RB => "RB",
            Self::L3 => "L3",
            Self::R3 => "R3",
            Self::Up => "D-pad up",
            Self::Down => "D-pad down",
            Self::Left => "D-pad left",
            Self::Right => "D-pad right",
            Self::Start => "Start",
            Self::Back => "Back",
            Self::Guide => "Guide",
        }
    }
    pub fn mask(self) -> u16 {
        match self {
            Self::Up => 1,
            Self::Down => 2,
            Self::Left => 4,
            Self::Right => 8,
            Self::Start => 0x10,
            Self::Back => 0x20,
            Self::L3 => 0x40,
            Self::R3 => 0x80,
            Self::LB => 0x100,
            Self::RB => 0x200,
            Self::Guide => 0x400,
            Self::A => 0x1000,
            Self::B => 0x2000,
            Self::X => 0x4000,
            Self::Y => 0x8000,
            _ => 0,
        }
    }
    pub fn compatible(self, _other: Self) -> bool {
        true
    }
    pub fn kind(self) -> u8 {
        match self {
            Self::LX | Self::LY | Self::RX | Self::RY => 0,
            Self::LT | Self::RT => 1,
            _ => 2,
        }
    }
}

/// XInput-style coordinates: up is positive Y. Sticks cover the entire i16 range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub axes: [i16; 4],
    pub triggers: [u8; 2],
    pub buttons: u16,
}
impl State {
    pub fn value(self, c: Control) -> i32 {
        match c {
            Control::LX => self.axes[0] as i32,
            Control::LY => self.axes[1] as i32,
            Control::RX => self.axes[2] as i32,
            Control::RY => self.axes[3] as i32,
            Control::LT => self.triggers[0] as i32,
            Control::RT => self.triggers[1] as i32,
            _ => {
                if self.pressed(c) {
                    1
                } else {
                    0
                }
            }
        }
    }
    pub fn pressed(self, c: Control) -> bool {
        self.buttons & c.mask() != 0
    }
    pub fn set_button(&mut self, c: Control, pressed: bool) {
        if pressed {
            self.buttons |= c.mask();
        } else {
            self.buttons &= !c.mask();
        }
    }
    fn merge(&mut self, c: Control, value: i32) {
        let axis = match c {
            Control::LX => Some(0),
            Control::LY => Some(1),
            Control::RX => Some(2),
            Control::RY => Some(3),
            _ => None,
        };
        if let Some(i) = axis {
            if value.abs() > (self.axes[i] as i32).abs() {
                self.axes[i] = value.clamp(-32768, 32767) as i16;
            }
        } else if c.kind() == 1 {
            let i = if c == Control::RT { 1 } else { 0 };
            self.triggers[i] = self.triggers[i].max(value.clamp(0, 255) as u8);
        } else if value != 0 {
            self.set_button(c, true);
        }
    }
}

pub fn invert_axis(v: i16) -> i16 {
    if v == i16::MIN {
        i16::MAX
    } else if v == i16::MAX {
        i16::MIN
    } else {
        -v
    }
}
pub fn trigger_from_sdl(v: i16) -> u8 {
    ((i32::from(v.max(0)) * 255 + 16383) / 32767) as u8
}
pub fn normalized(v: i16) -> f32 {
    if v < 0 {
        v as f32 / 32768.0
    } else {
        v as f32 / 32767.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Player {
    P1,
    P2,
}
impl Player {
    pub const ALL: [Self; 2] = [Self::P1, Self::P2];
    pub fn index(self) -> usize {
        if self == Self::P1 { 0 } else { 1 }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub source: Control,
    pub player: Player,
    pub target: Control,
}

/// Per-source calibration. Integer percentages keep serialization deterministic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Calibration {
    pub stick_deadzone: [u8; 2],
    pub stick_gain: [u16; 2],
    pub trigger_deadzone: [u8; 2],
    pub invert: [bool; 4],
    pub stick_curve: [u16; 2],
    pub trigger_curve: [u16; 2],
    pub radial_limit: [bool; 2],
}
impl Default for Calibration {
    fn default() -> Self {
        Self {
            stick_deadzone: [0; 2],
            stick_gain: [100; 2],
            trigger_deadzone: [0; 2],
            invert: [false; 4],
            stick_curve: [100; 2],
            trigger_curve: [100; 2],
            radial_limit: [false; 2],
        }
    }
}
impl Calibration {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .stick_deadzone
            .iter()
            .chain(self.trigger_deadzone.iter())
            .any(|v| *v > 50)
            || self.stick_gain.iter().any(|v| !(25..=200).contains(v))
        {
            return Err("Dead zones must be 0–50%; stick gain must be 25–200%".into());
        }
        if self
            .stick_curve
            .iter()
            .chain(self.trigger_curve.iter())
            .any(|v| !(50..=300).contains(v))
        {
            return Err("Curve exponent must be 50–300%".into());
        }
        Ok(())
    }
    pub fn apply(&self, mut s: State) -> State {
        for i in 0..4 {
            if self.invert[i] {
                s.axes[i] = invert_axis(s.axes[i]);
            }
        }
        for i in 0..2 {
            let start = i * 2;
            // Preserve exact raw values with default calibration; use a radial dead zone otherwise.
            if self.stick_deadzone[i] != 0
                || self.stick_gain[i] != 100
                || self.stick_curve[i] != 100
                || self.radial_limit[i]
            {
                let x = normalized(s.axes[start]);
                let y = normalized(s.axes[start + 1]);
                let mag = x.hypot(y);
                let dz = self.stick_deadzone[i].min(50) as f32 / 100.0;
                let factor = if mag <= dz {
                    0.0
                } else {
                    let scaled = (mag - dz) / (1.0 - dz);
                    let curved = if self.stick_curve[i] == 100 {
                        scaled
                    } else {
                        scaled.powf(self.stick_curve[i] as f32 / 100.0)
                    };
                    let gain = curved * self.stick_gain[i] as f32 / 100.0;
                    (if self.radial_limit[i] {
                        gain.min(1.0)
                    } else {
                        gain
                    }) / mag
                };
                for (j, v) in [x, y].into_iter().enumerate() {
                    let v = (v * factor).clamp(-1.0, 1.0);
                    s.axes[start + j] =
                        (v * if v < 0.0 { 32768.0 } else { 32767.0 }).round() as i16;
                }
            }
            let threshold = u32::from(self.trigger_deadzone[i].min(50)) * 255 / 100;
            let raw = u32::from(s.triggers[i]);
            s.triggers[i] = ((raw.saturating_sub(threshold) * 255 + (255 - threshold) / 2)
                / (255 - threshold)) as u8;
            if self.trigger_curve[i] != 100 {
                s.triggers[i] = ((f32::from(s.triggers[i]) / 255.0)
                    .powf(self.trigger_curve[i] as f32 / 100.0)
                    * 255.0)
                    .round() as u8;
            }
        }
        s
    }
}
fn default_poll_hz() -> u16 {
    250
}

/// Generic macOS HID report; independent of platform SDK and byte-order explicit.
pub fn generic_hid_report(s: State) -> [u8; 13] {
    let mut report = [0u8; 13];
    let axes = [
        s.axes[0],
        invert_axis(s.axes[1]),
        s.axes[2],
        invert_axis(s.axes[3]),
    ];
    for (i, v) in axes.into_iter().enumerate() {
        report[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes());
    }
    report[8..10].copy_from_slice(&s.triggers);
    let mut buttons = 0u16;
    for (i, c) in [
        Control::A,
        Control::B,
        Control::X,
        Control::Y,
        Control::LB,
        Control::RB,
        Control::Back,
        Control::Start,
        Control::L3,
        Control::R3,
        Control::Guide,
    ]
    .into_iter()
    .enumerate()
    {
        if s.pressed(c) {
            buttons |= 1 << i;
        }
    }
    report[10..12].copy_from_slice(&buttons.to_le_bytes());
    let x = (s.pressed(Control::Right) as i8) - (s.pressed(Control::Left) as i8);
    let y = (s.pressed(Control::Up) as i8) - (s.pressed(Control::Down) as i8);
    report[12] = match (x, y) {
        (0, 1) => 0,
        (1, 1) => 1,
        (1, 0) => 2,
        (1, -1) => 3,
        (0, -1) => 4,
        (-1, -1) => 5,
        (-1, 0) => 6,
        (-1, 1) => 7,
        _ => 8,
    };
    report
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    #[serde(default, skip_serializing_if = "universal::is_default")]
    pub universal: universal::UniversalConfig,
    #[serde(default)]
    pub rumble_enabled: bool,
    #[serde(default = "default_rumble_strength")]
    pub rumble_strength: u8,
    #[serde(default = "default_poll_hz")]
    pub poll_hz: u16,
    #[serde(default, skip_serializing_if = "performance::disabled")]
    pub adaptive_polling: bool,
    #[serde(default)]
    pub primary_calibration: Calibration,
    #[serde(default)]
    pub secondary_calibration: Calibration,
    pub profiles: [Vec<Binding>; 4],
    #[serde(default = "empty_profiles")]
    pub secondary_profiles: [Vec<Binding>; 4],
    #[serde(default = "empty_advanced", skip_serializing_if = "advanced_empty")]
    pub primary_advanced: [AdvancedProfile; 4],
    #[serde(default = "empty_advanced", skip_serializing_if = "advanced_empty")]
    pub secondary_advanced: [AdvancedProfile; 4],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<Preset>,
    pub cycle_button: Option<Control>,
    pub mute_p1: Option<Control>,
    pub mute_p2: Option<Control>,
    #[serde(default)]
    pub mute_p1_extra: Vec<Control>,
    #[serde(default)]
    pub mute_p2_extra: Vec<Control>,
    #[serde(default = "default_true")]
    pub consume_mute_buttons: bool,
    #[serde(default)]
    pub raw_maps: Vec<RawMapping>,
    #[serde(default)]
    pub raw_primary: Option<RawSelection>,
    #[serde(default)]
    pub raw_secondary: Option<RawSelection>,
}
fn empty_profiles() -> [Vec<Binding>; 4] {
    std::array::from_fn(|_| Vec::new())
}
impl Default for Config {
    fn default() -> Self {
        let mut profiles: [Vec<Binding>; 4] = std::array::from_fn(|_| Vec::new());
        for source in Control::ALL {
            for (mode, player) in [
                (Mode::P1, Player::P1),
                (Mode::P2, Player::P2),
                (Mode::Dual, Player::P1),
                (Mode::Dual, Player::P2),
            ] {
                profiles[mode.index()].push(Binding {
                    source,
                    player,
                    target: source,
                });
            }
            let (player, target) = match source {
                Control::RX => (Player::P2, Control::LX),
                Control::RY => (Player::P2, Control::LY),
                Control::R3 => (Player::P2, Control::L3),
                Control::A
                | Control::B
                | Control::X
                | Control::Y
                | Control::RB
                | Control::RT
                | Control::Back => (Player::P2, source),
                _ => (Player::P1, source),
            };
            profiles[Mode::Split.index()].push(Binding {
                source,
                player,
                target,
            });
        }
        Self {
            version: 1,
            universal: Default::default(),
            rumble_enabled: false,
            rumble_strength: 100,
            poll_hz: 250,
            adaptive_polling: false,
            primary_calibration: Calibration::default(),
            secondary_calibration: Calibration::default(),
            profiles,
            secondary_profiles: empty_profiles(),
            primary_advanced: empty_advanced(),
            secondary_advanced: empty_advanced(),
            presets: vec![],
            cycle_button: Some(Control::Guide),
            mute_p1: None,
            mute_p2: None,
            mute_p1_extra: vec![],
            mute_p2_extra: vec![],
            consume_mute_buttons: true,
            raw_maps: vec![],
            raw_primary: None,
            raw_secondary: None,
        }
    }
}
impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if self.rumble_strength > 100 {
            return Err("Rumble strength must be 0–100".into());
        }
        if self.version != 1 {
            return Err("Unsupported configuration version".into());
        }
        if ![60, 125, 250, 500, 1000].contains(&self.poll_hz) {
            return Err("Unsupported poll rate".into());
        }
        self.primary_calibration.validate()?;
        self.secondary_calibration.validate()?;
        let mut map_names = std::collections::HashSet::new();
        for map in &self.raw_maps {
            if map.name.trim().is_empty() || !map_names.insert(map.name.to_lowercase()) {
                return Err("Raw map names must be nonempty and unique".into());
            }
        }
        for selection in [&self.raw_primary, &self.raw_secondary]
            .into_iter()
            .flatten()
        {
            if selection.device_key.is_empty()
                || selection.platform.is_empty()
                || selection.axis_count > 1024
                || selection.button_count > 1024
                || selection.hat_count > 1024
                || !self.raw_maps.iter().any(|m| m.name == selection.map)
            {
                return Err("Invalid raw map selection".into());
            }
        }
        for c in self
            .mute_buttons(0)
            .chain(self.mute_buttons(1))
            .chain(self.cycle_button)
        {
            if c.kind() != 2 {
                return Err("Hotkeys must be buttons".into());
            }
        }
        if self.cycle_button.is_some_and(|c| {
            self.mute_buttons(0)
                .chain(self.mute_buttons(1))
                .any(|b| b == c)
        }) {
            return Err("Cycle and mute cannot use the same button".into());
        }
        advanced::validate(self)?;
        self.universal.validate(self)?;
        Ok(())
    }
    pub fn mute_buttons(&self, i: usize) -> impl Iterator<Item = Control> + '_ {
        let (first, extra) = if i == 0 {
            (self.mute_p1, &self.mute_p1_extra)
        } else {
            (self.mute_p2, &self.mute_p2_extra)
        };
        first.into_iter().chain(extra.iter().copied())
    }
    pub fn muted(&self, mode: Mode, primary: Option<State>) -> [bool; 2] {
        std::array::from_fn(|i| {
            mode == Mode::Dual
                && primary.is_some_and(|s| self.mute_buttons(i).any(|b| s.pressed(b)))
        })
    }
    pub fn target(&self, mode: Mode, source: Control, player: Player) -> Option<Control> {
        self.target_for(false, mode, source, player)
    }
    pub fn target_for(
        &self,
        secondary: bool,
        mode: Mode,
        source: Control,
        player: Player,
    ) -> Option<Control> {
        (if secondary {
            &self.secondary_profiles
        } else {
            &self.profiles
        })[mode.index()]
        .iter()
        .find(|b| b.source == source && b.player == player)
        .map(|b| b.target)
    }
    pub fn set_target(
        &mut self,
        mode: Mode,
        source: Control,
        player: Player,
        target: Option<Control>,
    ) {
        self.set_target_for(false, mode, source, player, target);
    }
    pub fn profile(&self, secondary: bool, mode: Mode) -> &[Binding] {
        (if secondary {
            &self.secondary_profiles
        } else {
            &self.profiles
        })[mode.index()]
        .as_slice()
    }
    pub fn profile_mut(&mut self, secondary: bool, mode: Mode) -> &mut Vec<Binding> {
        &mut (if secondary {
            &mut self.secondary_profiles
        } else {
            &mut self.profiles
        })[mode.index()]
    }
    pub fn copy_profile(
        &mut self,
        from_secondary: bool,
        from: Mode,
        to_secondary: bool,
        to: Mode,
    ) -> Result<(), String> {
        let mut draft = self.clone();
        let bindings = self.profile(from_secondary, from).to_vec();
        // Copy is exact; reject incompatible destinations rather than silently losing mappings.
        *draft.profile_mut(to_secondary, to) = bindings;
        *draft.advanced_mut(to_secondary, to) = self.advanced(from_secondary, from).clone();
        draft.validate()?;
        *self = draft;
        Ok(())
    }
    pub fn set_target_for(
        &mut self,
        secondary: bool,
        mode: Mode,
        source: Control,
        player: Player,
        target: Option<Control>,
    ) {
        let profile = &mut (if secondary {
            &mut self.secondary_profiles
        } else {
            &mut self.profiles
        })[mode.index()];
        profile.retain(|b| {
            !(b.source == source
                && (b.player == player || (mode == Mode::Split && target.is_some())))
        });
        if let Some(target) = target {
            profile.push(Binding {
                source,
                player,
                target,
            });
        }
        let bindings = profile.clone();
        self.advanced_mut(secondary, mode)
            .rules
            .retain(|r| bindings.contains(&r.binding));
    }
}

fn translate(source: Control, target: Control, value: i32) -> i32 {
    match (source.kind(), target.kind()) {
        (0, 1) => (value.max(0) * 255 + 16383) / 32767,
        (1, 0) => (value * 32767 + 127) / 255,
        _ => value,
    }
}
pub fn released(s: State) -> bool {
    s.buttons == 0
        && s.axes.into_iter().all(|v| i32::from(v).abs() < 4000)
        && s.triggers.into_iter().all(|v| v < 16)
}
/// Every call constructs complete new reports. Missing input is always neutral.
pub fn route(config: &Config, mode: Mode, input: Option<State>) -> [State; 2] {
    route_pair(config, mode, input, None)
}

/// Secondary uses its own profile; default is empty. Hotkeys belong to Primary.
pub fn route_pair(
    config: &Config,
    mode: Mode,
    primary: Option<State>,
    secondary: Option<State>,
) -> [State; 2] {
    let mut out = [State::default(); 2];
    let muted = config.muted(mode, primary);
    if let Some(state) = primary {
        advanced::route_source(config, mode, false, state, &mut out);
    }
    if let Some(state) = secondary {
        advanced::route_source(config, mode, true, state, &mut out);
    }
    if mode == Mode::Dual {
        for i in 0..2 {
            if muted[i] {
                out[i] = State::default();
            }
        }
    }
    out
}

/// Edge detection starts disarmed after connect or configuration change.
#[derive(Default)]
pub struct CycleLatch {
    armed: bool,
}
impl CycleLatch {
    pub fn reset(&mut self) {
        self.armed = false;
    }
    pub fn update(&mut self, input: Option<State>, button: Option<Control>) -> bool {
        match (input, button) {
            (Some(s), Some(c)) if s.pressed(c) => {
                let edge = self.armed;
                self.armed = false;
                edge
            }
            (Some(_), Some(_)) => {
                self.armed = true;
                false
            }
            _ => {
                self.reset();
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input() -> State {
        let mut s = State {
            axes: [-32768, 10000, 12000, -18000],
            triggers: [100, 200],
            buttons: 0,
        };
        s.set_button(Control::A, true);
        s.set_button(Control::LB, true);
        s
    }
    #[test]
    fn secondary_independent() {
        let mut c = Config::default();
        c.set_target_for(true, Mode::Split, Control::A, Player::P1, Some(Control::B));
        let [a, b] = route_pair(&c, Mode::Split, None, Some(input()));
        assert!(a.pressed(Control::B));
        assert_eq!(b, State::default());
        assert_eq!(route(&c, Mode::Split, None), [State::default(); 2]);
    }
    #[test]
    fn secondary_cannot_duplicate_split() {
        let mut c = Config::default();
        c.set_target_for(true, Mode::Split, Control::A, Player::P1, Some(Control::A));
        c.set_target_for(true, Mode::Split, Control::A, Player::P2, Some(Control::B));
        assert_eq!(
            c.target_for(true, Mode::Split, Control::A, Player::P1),
            None
        );
        assert!(c.validate().is_ok());
    }
    #[test]
    fn old_config_compatible() {
        let mut v = serde_json::to_value(Config::default()).unwrap();
        v.as_object_mut().unwrap().remove("secondary_profiles");
        let c: Config = serde_json::from_value(v).unwrap();
        assert_eq!(c, Config::default());
    }
    #[test]
    fn secondary_mute() {
        let mut c = Config {
            mute_p1: Some(Control::LB),
            ..Config::default()
        };
        c.set_target_for(true, Mode::Dual, Control::A, Player::P1, Some(Control::A));
        assert_eq!(
            route_pair(&c, Mode::Dual, Some(input()), Some(input()))[0],
            State::default()
        );
    }
    #[test]
    fn analog_translation() {
        let mut c = Config::default();
        c.profiles[3].clear();
        c.set_target(Mode::Split, Control::LT, Player::P1, Some(Control::LX));
        c.set_target(Mode::Split, Control::RX, Player::P2, Some(Control::RT));
        let s = State {
            axes: [0, 0, 32767, 0],
            triggers: [255, 0],
            buttons: 0,
        };
        let [a, b] = route(&c, Mode::Split, Some(s));
        assert_eq!(a.axes[0], 32767);
        assert_eq!(b.triggers[1], 255);
        assert!(c.validate().is_ok());
    }
    #[test]
    fn release_threshold() {
        assert!(released(State::default()));
        assert!(!released(input()));
    }
    #[test]
    fn legacy_import() {
        let legacy:LegacyConfig=serde_json::from_str(r#"{"gp2_movement":false,"gp2_right_stick":true,"gp2_buttons":["B"],"dual_quick_mute_p1":["RB","RS"],"dual_quick_mute_p2":["LB"]}"#).unwrap();
        let mut c = Config::default();
        legacy.apply(&mut c).unwrap();
        assert_eq!(c.target(Mode::Dual, Control::LX, Player::P2), None);
        assert_eq!(
            c.target(Mode::Dual, Control::RX, Player::P2),
            Some(Control::RX)
        );
        assert_eq!(
            c.target(Mode::Dual, Control::B, Player::P2),
            Some(Control::B)
        );
        assert_eq!(
            c.mute_buttons(0).collect::<Vec<_>>(),
            vec![Control::RB, Control::R3]
        );
    }
    #[test]
    fn multiple_mute() {
        let c = Config {
            mute_p1: Some(Control::RB),
            mute_p1_extra: vec![Control::LB],
            ..Config::default()
        };
        assert_eq!(c.muted(Mode::Dual, Some(input())), [true, false]);
        assert_eq!(route(&c, Mode::Dual, Some(input()))[0], State::default());
    }
    #[test]
    fn legacy_invalid_is_atomic() {
        let legacy: LegacyConfig = serde_json::from_str(r#"{"gp2_buttons":["WRONG"]}"#).unwrap();
        let mut c = Config::default();
        let before = c.clone();
        assert!(legacy.apply(&mut c).is_err());
        assert_eq!(c, before);
    }
    #[test]
    fn defaults_valid() {
        assert!(Config::default().validate().is_ok());
    }
    #[test]
    fn p1_p2_dual() {
        let c = Config::default();
        let s = input();
        let n = State::default();
        assert_eq!(route(&c, Mode::P1, Some(s)), [s, n]);
        assert_eq!(route(&c, Mode::P2, Some(s)), [n, s]);
        assert_eq!(route(&c, Mode::Dual, Some(s)), [s, s]);
    }
    #[test]
    fn split_axes_buttons() {
        let [a, b] = route(&Config::default(), Mode::Split, Some(input()));
        assert_eq!(a.axes, [-32768, 10000, 0, 0]);
        assert_eq!(b.axes, [12000, -18000, 0, 0]);
        assert!(!a.pressed(Control::A));
        assert!(b.pressed(Control::A));
        assert_eq!(a.triggers, [100, 0]);
        assert_eq!(b.triggers, [0, 200]);
    }
    #[test]
    fn disconnect_all_modes() {
        for m in Mode::ALL {
            assert_eq!(route(&Config::default(), m, None), [State::default(); 2]);
        }
    }
    #[test]
    fn split_reassign() {
        let mut c = Config::default();
        c.set_target(Mode::Split, Control::A, Player::P1, Some(Control::B));
        let [a, b] = route(&c, Mode::Split, Some(input()));
        assert!(a.pressed(Control::B));
        assert!(!b.pressed(Control::A));
        assert!(c.validate().is_ok());
        assert_eq!(
            c.target(Mode::Dual, Control::A, Player::P2),
            Some(Control::A)
        );
    }
    #[test]
    fn reject_duplicate() {
        let mut c = Config::default();
        c.profiles[3].push(Binding {
            source: Control::A,
            player: Player::P1,
            target: Control::A,
        });
        assert!(c.validate().is_err());
    }
    #[test]
    fn unmapped_is_neutral() {
        let mut c = Config::default();
        c.profiles[3].clear();
        assert_eq!(route(&c, Mode::Split, Some(input())), [State::default(); 2]);
    }
    #[test]
    fn hotkey_consumed_and_edges() {
        let c = Config::default();
        let mut s = input();
        s.set_button(Control::Guide, true);
        let mut l = CycleLatch::default();
        assert!(!l.update(Some(s), c.cycle_button));
        assert!(!l.update(Some(input()), c.cycle_button));
        assert!(l.update(Some(s), c.cycle_button));
        assert!(!l.update(Some(s), c.cycle_button));
        assert!(!route(&c, Mode::Dual, Some(s))[0].pressed(Control::Guide));
        l.update(None, c.cycle_button);
        assert!(!l.update(Some(s), c.cycle_button));
    }
    #[test]
    fn mute() {
        let c = Config {
            mute_p1: Some(Control::LB),
            ..Config::default()
        };
        let [a, b] = route(&c, Mode::Dual, Some(input()));
        assert_eq!(a, State::default());
        assert!(b.pressed(Control::A));
        assert!(!b.pressed(Control::LB));
    }
    #[test]
    fn analog_bounds() {
        assert_eq!(normalized(i16::MIN), -1.0);
        assert_eq!(normalized(i16::MAX), 1.0);
        assert_eq!(invert_axis(i16::MIN), i16::MAX);
        assert_eq!(trigger_from_sdl(32767), 255);
        assert_eq!(trigger_from_sdl(-1), 0);
    }
    #[test]
    fn json_roundtrip() {
        let c = Config::default();
        let s = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&s).unwrap(), c);
    }
    #[test]
    fn axis_collision_is_deterministic() {
        let mut c = Config::default();
        c.set_target(Mode::Split, Control::RX, Player::P1, Some(Control::LX));
        let [a, _] = route(&c, Mode::Split, Some(input()));
        assert_eq!(a.axes[0], -32768);
    }
}
