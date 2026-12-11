//! Optional routing rules. Older configurations use the base profile unchanged.
use crate::{Binding, Calibration, Config, Control, Mode, Player, State, translate};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    #[default]
    Either,
    Positive,
    Negative,
}
impl Direction {
    pub const ALL: [Self; 3] = [Self::Either, Self::Positive, Self::Negative];
    pub fn name(self) -> &'static str {
        match self {
            Self::Either => "Either",
            Self::Positive => "Positive",
            Self::Negative => "Negative",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub direction: Direction,
    pub threshold: u8,
    #[serde(default, skip_serializing_if = "zero")]
    pub hysteresis: u8,
    pub strength: u8,
    pub modifiers: Vec<Control>,
}
fn zero(value: &u8) -> bool {
    *value == 0
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            direction: Direction::Either,
            threshold: 50,
            hysteresis: 0,
            strength: 100,
            modifiers: Vec::new(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub binding: Binding,
    pub settings: Settings,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    pub modifiers: Vec<Control>,
    pub consume: bool,
    pub bindings: Vec<Binding>,
    #[serde(default)]
    pub rules: Vec<Rule>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AdvancedProfile {
    pub rules: Vec<Rule>,
    pub layers: Vec<Layer>,
}
pub fn empty_advanced() -> [AdvancedProfile; 4] {
    std::array::from_fn(|_| AdvancedProfile::default())
}
pub fn advanced_empty(a: &[AdvancedProfile; 4]) -> bool {
    a.iter().all(|p| p == &AdvancedProfile::default())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub universal: Option<crate::universal::UniversalConfig>,
    pub profiles: [Vec<Binding>; 4],
    pub secondary_profiles: [Vec<Binding>; 4],
    pub primary_advanced: [AdvancedProfile; 4],
    pub secondary_advanced: [AdvancedProfile; 4],
    pub primary_calibration: Calibration,
    pub secondary_calibration: Calibration,
}
fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 64 && !name.chars().any(char::is_control)
}
fn validate_modifiers(modifiers: &[Control], allow_empty: bool) -> Result<(), String> {
    if (!allow_empty && modifiers.is_empty()) || modifiers.len() > 4 {
        return Err("Choose one to four layer modifiers (zero to four for a binding)".into());
    }
    for (i, c) in modifiers.iter().enumerate() {
        if c.kind() != 2 || modifiers[..i].contains(c) {
            return Err("Modifiers must be distinct buttons".into());
        }
    }
    Ok(())
}
fn held(state: State, modifiers: &[Control]) -> bool {
    modifiers.iter().all(|c| state.pressed(*c))
}

pub fn validate_profile(mode: Mode, bindings: &[Binding], rules: &[Rule]) -> Result<(), String> {
    if bindings.len() > 42 || rules.len() > 42 {
        return Err("Too many bindings or rules".into());
    }
    for (i, b) in bindings.iter().enumerate() {
        if (mode == Mode::P1 && b.player != Player::P1)
            || (mode == Mode::P2 && b.player != Player::P2)
        {
            return Err("Binding targets inactive player".into());
        }
        if bindings[..i]
            .iter()
            .any(|p| p.source == b.source && (mode == Mode::Split || p.player == b.player))
        {
            return Err("Duplicate source/player or Split binding".into());
        }
    }
    for (i, r) in rules.iter().enumerate() {
        if !bindings.contains(&r.binding) || rules[..i].iter().any(|p| p.binding == r.binding) {
            return Err("Rule has no unique binding".into());
        }
        if !(1..=100).contains(&r.settings.threshold) || !(1..=100).contains(&r.settings.strength) {
            return Err("Threshold and strength must be 1–100%".into());
        }
        if r.settings.hysteresis >= r.settings.threshold {
            return Err("Hysteresis must be below press threshold".into());
        }
        if r.settings.hysteresis > 0
            && (r.binding.source.kind() == 2 || r.binding.target.kind() != 2)
        {
            return Err("Hysteresis requires an analog source and digital target".into());
        }
        validate_modifiers(&r.settings.modifiers, true)?;
        if r.settings.modifiers.contains(&r.binding.source) {
            return Err("A binding cannot require its own source button".into());
        }
    }
    Ok(())
}
fn validate_bank(
    profiles: &[Vec<Binding>; 4],
    advanced: &[AdvancedProfile; 4],
) -> Result<(), String> {
    for mode in Mode::ALL {
        let a = &advanced[mode.index()];
        validate_profile(mode, &profiles[mode.index()], &a.rules)?;
        if a.layers.len() > 8 {
            return Err("At most eight layers per profile".into());
        }
        for (i, layer) in a.layers.iter().enumerate() {
            if !valid_name(&layer.name)
                || a.layers[..i]
                    .iter()
                    .any(|l| l.name.eq_ignore_ascii_case(&layer.name))
            {
                return Err("Layer names must be nonempty, unique and at most 64 bytes".into());
            }
            validate_modifiers(&layer.modifiers, false)?;
            if a.layers[..i].iter().any(|l| {
                l.modifiers.len() == layer.modifiers.len()
                    && l.modifiers.iter().all(|c| layer.modifiers.contains(c))
            }) {
                return Err("Two layers cannot use the same chord".into());
            }
            validate_profile(mode, &layer.bindings, &layer.rules)?;
        }
    }
    Ok(())
}
pub fn validate(config: &Config) -> Result<(), String> {
    validate_bank(&config.profiles, &config.primary_advanced)?;
    validate_bank(&config.secondary_profiles, &config.secondary_advanced)?;
    if config.presets.len() > 32 {
        return Err("At most 32 named presets".into());
    }
    for (i, p) in config.presets.iter().enumerate() {
        if !valid_name(&p.name)
            || config.presets[..i]
                .iter()
                .any(|other| other.name.eq_ignore_ascii_case(&p.name))
        {
            return Err("Preset names must be nonempty, unique and at most 64 bytes".into());
        }
        validate_bank(&p.profiles, &p.primary_advanced)?;
        validate_bank(&p.secondary_profiles, &p.secondary_advanced)?;
        p.primary_calibration.validate()?;
        p.secondary_calibration.validate()?;
        if let Some(u) = &p.universal {
            u.validate_banks(
                &p.profiles,
                &p.secondary_profiles,
                &p.primary_advanced,
                &p.secondary_advanced,
            )?;
        }
    }
    Ok(())
}
impl Config {
    pub fn advanced(&self, secondary: bool, mode: Mode) -> &AdvancedProfile {
        &(if secondary {
            &self.secondary_advanced
        } else {
            &self.primary_advanced
        })[mode.index()]
    }
    pub fn advanced_mut(&mut self, secondary: bool, mode: Mode) -> &mut AdvancedProfile {
        &mut (if secondary {
            &mut self.secondary_advanced
        } else {
            &mut self.primary_advanced
        })[mode.index()]
    }
    pub fn clear_advanced(&mut self, secondary: bool, mode: Mode) {
        *self.advanced_mut(secondary, mode) = AdvancedProfile::default();
    }
    pub fn save_preset(&mut self, name: &str, replace: bool) -> Result<(), String> {
        let name = name.trim();
        let mut draft = self.clone();
        let existing = draft
            .presets
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name));
        if existing.is_some() && !replace {
            return Err("Preset already exists. Use Replace to overwrite it.".into());
        }
        if existing.is_none() && replace {
            return Err("Preset not found".into());
        }
        let p = Preset {
            name: name.to_owned(),
            universal: Some(self.universal.clone()),
            profiles: self.profiles.clone(),
            secondary_profiles: self.secondary_profiles.clone(),
            primary_advanced: self.primary_advanced.clone(),
            secondary_advanced: self.secondary_advanced.clone(),
            primary_calibration: self.primary_calibration,
            secondary_calibration: self.secondary_calibration,
        };
        if let Some(i) = existing {
            draft.presets[i] = p;
        } else {
            draft.presets.push(p);
        }
        draft.validate()?;
        *self = draft;
        Ok(())
    }
    pub fn load_preset(&mut self, name: &str) -> Result<(), String> {
        let p = self
            .presets
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .cloned()
            .ok_or("Preset not found")?;
        let mut draft = self.clone();
        draft.profiles = p.profiles;
        draft.secondary_profiles = p.secondary_profiles;
        draft.primary_advanced = p.primary_advanced;
        draft.secondary_advanced = p.secondary_advanced;
        draft.primary_calibration = p.primary_calibration;
        draft.secondary_calibration = p.secondary_calibration;
        if let Some(u) = p.universal {
            draft.universal = u;
        }
        draft.validate()?;
        *self = draft;
        Ok(())
    }
}

/// Most specific held chord wins. Equal-size chords use list order.
pub fn active_layer(profile: &AdvancedProfile, state: State) -> Option<&Layer> {
    let mut selected: Option<&Layer> = None;
    for layer in &profile.layers {
        if !layer.modifiers.is_empty()
            && held(state, &layer.modifiers)
            && selected.is_none_or(|old| layer.modifiers.len() > old.modifiers.len())
        {
            selected = Some(layer);
        }
    }
    selected
}
pub fn effective(
    config: &Config,
    mode: Mode,
    secondary: bool,
    state: State,
) -> (&[Binding], &[Rule], State) {
    let a = config.advanced(secondary, mode);
    if let Some(layer) = active_layer(a, state) {
        let mut source = state;
        if layer.consume {
            for c in &layer.modifiers {
                source.set_button(*c, false);
            }
        }
        (&layer.bindings, &layer.rules, source)
    } else {
        (config.profile(secondary, mode), &a.rules, state)
    }
}
/// Reserved hotkeys are removed before checking layer or binding chords.
pub fn prepared(config: &Config, mode: Mode, secondary: bool, state: State) -> State {
    let mut state = if secondary {
        config.secondary_calibration.apply(state)
    } else {
        config.primary_calibration.apply(state)
    };
    if !secondary {
        if let Some(c) = config.cycle_button {
            state.set_button(c, false);
        }
        if mode == Mode::Dual && config.consume_mute_buttons {
            for c in config.mute_buttons(0).chain(config.mute_buttons(1)) {
                state.set_button(c, false);
            }
        }
    }
    state
}
fn percent(value: i32, max: i32) -> i32 {
    (value.abs() * 100 / max).min(100)
}
pub fn convert(b: Binding, value: i32, settings: &Settings) -> i32 {
    convert_at(b, value, settings, settings.threshold)
}
fn convert_at(b: Binding, value: i32, settings: &Settings, threshold: u8) -> i32 {
    let (source, target) = (b.source.kind(), b.target.kind());
    match (source, target) {
        (2, 0) if value != 0 => {
            if settings.direction == Direction::Negative {
                -(32768 * i32::from(settings.strength) / 100)
            } else {
                32767 * i32::from(settings.strength) / 100
            }
        }
        (2, 1) if value != 0 => 255 * i32::from(settings.strength) / 100,
        (2, 0 | 1) => 0,
        (0, 2) => {
            let allowed = match settings.direction {
                Direction::Either => true,
                Direction::Positive => value > 0,
                Direction::Negative => value < 0,
            };
            (allowed
                && percent(value, if value < 0 { 32768 } else { 32767 }) >= i32::from(threshold))
                as i32
        }
        (1, 2) => (percent(value, 255) >= i32::from(threshold)) as i32,
        _ => translate(b.source, b.target, value),
    }
}
pub fn route_source(
    config: &Config,
    mode: Mode,
    secondary: bool,
    raw: State,
    outputs: &mut [State; 2],
) {
    let state = prepared(config, mode, secondary, raw);
    let (bindings, rules, source) = effective(config, mode, secondary, state);
    let default = Settings::default();
    for b in bindings {
        let settings = rules
            .iter()
            .find(|r| r.binding == *b)
            .map(|r| &r.settings)
            .unwrap_or(&default);
        if held(state, &settings.modifiers) {
            outputs[b.player.index()]
                .merge(b.target, convert(*b, source.value(b.source), settings));
        }
    }
}

/// Latches analog-to-button rules across samples. Reset on configuration or source changes.
#[derive(Default)]
pub struct Router {
    mode: Option<Mode>,
    layers: [Option<usize>; 2],
    latched: [[[bool; 2]; 21]; 2],
}
impl Router {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn reset_role(&mut self, role: usize) {
        if role < 2 {
            self.latched[role] = [[false; 2]; 21];
            self.layers[role] = None;
        }
    }
    pub fn route(
        &mut self,
        config: &Config,
        mode: Mode,
        primary: Option<State>,
        secondary: Option<State>,
    ) -> [State; 2] {
        if self.mode != Some(mode) {
            self.reset();
            self.mode = Some(mode);
        }
        let muted = config.muted(mode, primary);
        let mut out = [State::default(); 2];
        for (role, raw) in [primary, secondary].into_iter().enumerate() {
            let Some(raw) = raw else {
                self.reset_role(role);
                continue;
            };
            let state = prepared(config, mode, role == 1, raw);
            let profile = config.advanced(role == 1, mode);
            let layer = active_layer(profile, state).and_then(|selected| {
                profile
                    .layers
                    .iter()
                    .position(|candidate| std::ptr::eq(candidate, selected))
            });
            if self.layers[role] != layer {
                self.reset_role(role);
                self.layers[role] = layer;
            }
            let (bindings, rules, source) = effective(config, mode, role == 1, state);
            let default = Settings::default();
            let mut next = [[false; 2]; 21];
            for b in bindings {
                let Some(i) = Control::ALL.iter().position(|c| *c == b.source) else {
                    continue;
                };
                let player = b.player.index();
                if muted[player] {
                    continue;
                }
                let settings = rules
                    .iter()
                    .find(|r| r.binding == *b)
                    .map(|r| &r.settings)
                    .unwrap_or(&default);
                if !held(state, &settings.modifiers) {
                    continue;
                }
                let hysteresis =
                    b.source.kind() != 2 && b.target.kind() == 2 && settings.hysteresis > 0;
                let threshold = if hysteresis && self.latched[role][i][player] {
                    settings
                        .threshold
                        .saturating_sub(settings.hysteresis)
                        .max(1)
                } else {
                    settings.threshold
                };
                let value = convert_at(*b, source.value(b.source), settings, threshold);
                if hysteresis {
                    next[i][player] = value != 0;
                }
                out[player].merge(b.target, value);
            }
            self.latched[role] = next;
        }
        out
    }
}
