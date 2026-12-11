//! Migration from the original Python binds.json. Raw pygame indices are data,
//! never SDL3 Gamepad enum values. Activation of a raw map is an explicit opt-in.
use crate::{Binding, Config, Control, Mode, Player, State, invert_axis};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawMapping {
    pub name: String,
    /// LX, LY, RX, RY, LT, RT; None disables the input.
    pub axes: [Option<u16>; 6],
    pub invert_y: [bool; 2],
    /// The order is Control::BUTTONS, not the SDL button enum.
    pub buttons: [Option<u16>; 15],
    pub trigger_buttons: [Option<u16>; 2],
    #[serde(default)]
    pub trigger_positive: [bool; 2],
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSelection {
    pub map: String,
    pub device_key: String,
    pub platform: String,
    pub axis_count: usize,
    pub button_count: usize,
    pub hat_count: usize,
    #[serde(default)]
    pub transport: Option<String>,
}
impl RawSelection {
    pub fn matches(&self, key: &str, platform: &str) -> bool {
        self.device_key == key && self.platform == platform
    }
    pub fn matches_transport(&self, transport: &str) -> bool {
        self.transport
            .as_deref()
            .is_some_and(|t| t == transport && t != "Unknown")
    }
    pub fn matches_layout(&self, axes: usize, buttons: usize, hats: usize) -> bool {
        self.axis_count == axes && self.button_count == buttons && self.hat_count == hats
    }
}
impl RawMapping {
    pub fn decode(&self, axes: &[i16], buttons: &[bool], hat: u8) -> Result<State, String> {
        let axis = |index: Option<u16>| -> Result<Option<i16>, String> {
            index
                .map(|i| {
                    axes.get(usize::from(i)).copied().ok_or_else(|| {
                        format!("{}: axis {i} missing ({} available)", self.name, axes.len())
                    })
                })
                .transpose()
        };
        let button = |index: Option<u16>| -> Result<bool, String> {
            index
                .map(|i| {
                    buttons.get(usize::from(i)).copied().ok_or_else(|| {
                        format!(
                            "{}: button {i} missing ({} available)",
                            self.name,
                            buttons.len()
                        )
                    })
                })
                .transpose()
                .map(|v| v.unwrap_or(false))
        };
        let mut state = State::default();
        for i in 0..4 {
            state.axes[i] = axis(self.axes[i])?.unwrap_or(0);
        }
        for i in 0..2 {
            if self.invert_y[i] {
                state.axes[i * 2 + 1] = invert_axis(state.axes[i * 2 + 1]);
            }
            // pygame reported signed full-range triggers, unlike SDL Gamepad axes.
            if let Some(v) = axis(self.axes[4 + i])? {
                state.triggers[i] = if self.trigger_positive[i] {
                    crate::trigger_from_sdl(v)
                } else {
                    ((i32::from(v) + 32768) * 255 / 65535) as u8
                };
            }
            if button(self.trigger_buttons[i])? {
                state.triggers[i] = 255;
            }
        }
        for (i, c) in Control::BUTTONS.into_iter().enumerate() {
            state.set_button(c, button(self.buttons[i])?);
        }
        for (c, mask) in [
            (Control::Up, 1),
            (Control::Right, 2),
            (Control::Down, 4),
            (Control::Left, 8),
        ] {
            if hat & mask != 0 {
                state.set_button(c, true);
            }
        }
        Ok(state)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlayImport {
    pub enabled: bool,
    pub position: Option<[i32; 2]>,
    pub scale: u16,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    pub overlay: OverlayImport,
    pub warnings: Vec<String>,
    pub imported_maps: usize,
}
#[derive(Deserialize)]
#[serde(default)]
pub struct LegacyConfig {
    gp2_movement: bool,
    gp2_right_stick: bool,
    gp2_triggers: Vec<String>,
    gp2_buttons: Vec<String>,
    dual_quick_mute_p1: Vec<String>,
    dual_quick_mute_p2: Vec<String>,
    overlay: LegacyOverlay,
    pygame_maps: Option<Map<String, Value>>,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}
#[derive(Deserialize)]
#[serde(default)]
struct LegacyOverlay {
    enabled: bool,
    position: LegacyPosition,
    scale: f64,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}
#[derive(Deserialize)]
#[serde(default)]
struct LegacyPosition {
    x: i32,
    y: i32,
}
impl Default for LegacyPosition {
    fn default() -> Self {
        Self { x: -1, y: -1 }
    }
}
impl Default for LegacyOverlay {
    fn default() -> Self {
        Self {
            enabled: true,
            position: LegacyPosition::default(),
            scale: 1.0,
            unknown: Map::new(),
        }
    }
}
impl Default for LegacyConfig {
    fn default() -> Self {
        Self {
            gp2_movement: true,
            gp2_right_stick: false,
            gp2_triggers: vec![],
            gp2_buttons: vec![],
            dual_quick_mute_p1: vec!["RS".into()],
            dual_quick_mute_p2: vec!["LS".into()],
            overlay: LegacyOverlay::default(),
            pygame_maps: None,
            unknown: Map::new(),
        }
    }
}
fn legacy_control(name: &str) -> Option<Control> {
    Some(match name.to_ascii_uppercase().as_str() {
        "A" => Control::A,
        "B" => Control::B,
        "X" => Control::X,
        "Y" => Control::Y,
        "LB" => Control::LB,
        "RB" => Control::RB,
        "LT" => Control::LT,
        "RT" => Control::RT,
        "LS" | "L3" => Control::L3,
        "RS" | "R3" => Control::R3,
        "START" => Control::Start,
        "BACK" => Control::Back,
        "GUIDE" => Control::Guide,
        "DPAD_UP" => Control::Up,
        "DPAD_DOWN" => Control::Down,
        "DPAD_LEFT" => Control::Left,
        "DPAD_RIGHT" => Control::Right,
        _ => return None,
    })
}
fn index(map: &Map<String, Value>, key: &str, default: Option<u16>) -> Result<Option<u16>, String> {
    match map.get(key) {
        None => Ok(default),
        Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| format!("{key}: expected a nonnegative index or null")),
    }
}
fn boolean(map: &Map<String, Value>, key: &str, default: bool) -> Result<bool, String> {
    match map.get(key) {
        None => Ok(default),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| format!("{key}: expected boolean")),
    }
}
fn raw_map(name: String, value: Value, warnings: &mut Vec<String>) -> Result<RawMapping, String> {
    let m = value
        .as_object()
        .ok_or_else(|| format!("{name}: expected mapping object"))?;
    let lower = name.to_lowercase();
    let ds = lower.contains("dualsense")
        || lower.contains("wireless controller") && !lower.contains("xbox");
    let mut axes = [None; 6];
    let defaults = if ds {
        [0, 1, 2, 5, 3, 4]
    } else {
        [0, 1, 2, 3, 4, 5]
    };
    for (i, k) in ["lx", "ly", "rx", "ry", "lt", "rt"].into_iter().enumerate() {
        axes[i] = index(m, k, Some(defaults[i]))?;
    }
    let invert_y = [
        boolean(m, "invert_ly", true)?,
        boolean(m, "invert_ry", true)?,
    ];
    let empty = Map::new();
    let b = match m.get("buttons") {
        None | Some(Value::Null) => &empty,
        Some(v) => v.as_object().ok_or("buttons: expected object or null")?,
    };
    let names = [
        "A",
        "B",
        "X",
        "Y",
        "LB",
        "RB",
        "LS",
        "RS",
        "DPAD_UP_BTN",
        "DPAD_DOWN_BTN",
        "DPAD_LEFT_BTN",
        "DPAD_RIGHT_BTN",
        "START",
        "BACK",
        "GUIDE",
    ];
    // Python replaced its nested button map rather than deep-merging it. A missing
    // guide default (when buttons is supplied) is intentional.
    let defaults = [
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(8),
        Some(9),
        None,
        None,
        None,
        None,
        Some(7),
        Some(6),
        if !ds && !m.contains_key("buttons") {
            Some(11)
        } else {
            None
        },
    ];
    let mut buttons = [None; 15];
    for (i, k) in names.into_iter().enumerate() {
        buttons[i] = index(b, k, defaults[i])?;
    }
    let trigger_buttons = [index(b, "LT_BUTTON", None)?, index(b, "RT_BUTTON", None)?];
    for key in m.keys() {
        if ![
            "lx",
            "ly",
            "rx",
            "ry",
            "lt",
            "rt",
            "invert_ly",
            "invert_ry",
            "buttons",
        ]
        .contains(&key.as_str())
        {
            warnings.push(format!("{name}: ignored unsupported raw field {key}"));
        }
    }
    for key in b.keys() {
        if !names.contains(&key.as_str()) && !["LT_BUTTON", "RT_BUTTON"].contains(&key.as_str()) {
            warnings.push(format!("{name}: ignored unsupported raw button {key}"));
        }
    }
    Ok(RawMapping {
        name,
        axes,
        invert_y,
        buttons,
        trigger_buttons,
        trigger_positive: [false; 2],
    })
}
impl LegacyConfig {
    pub fn parse(text: &str) -> Result<Self, String> {
        let v: Value =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let obj = v.as_object().ok_or("Expected a legacy JSON object")?;
        let keys = [
            "gp2_movement",
            "gp2_right_stick",
            "gp2_buttons",
            "gp2_triggers",
            "dual_quick_mute_p1",
            "dual_quick_mute_p2",
            "overlay",
            "pygame_maps",
        ];
        if obj.contains_key("version")
            || (!obj.is_empty() && !keys.iter().any(|k| obj.contains_key(*k)))
        {
            return Err("Not a recognized legacy binds.json".into());
        }
        serde_json::from_value(v).map_err(|e| e.to_string())
    }
    /// Atomic migration: replace only the Primary Dual profile and legacy hotkeys.
    /// Other modern mode profiles, calibration and secondary routing survive.
    pub fn apply(self, c: &mut Config) -> Result<ImportReport, String> {
        let mut next = c.clone();
        let mut warnings = vec![];
        for k in self.unknown.keys() {
            warnings.push(format!("Ignored unknown legacy field: {k}"));
        }
        for k in self.overlay.unknown.keys() {
            warnings.push(format!("Ignored unknown overlay field: {k}"));
        }
        if !self.overlay.scale.is_finite() || !(0.5..=3.0).contains(&self.overlay.scale) {
            return Err("Legacy overlay scale must be 0.5–3.0".into());
        }
        let overlay = OverlayImport {
            enabled: self.overlay.enabled,
            position: (self.overlay.position.x >= 0 && self.overlay.position.y >= 0)
                .then_some([self.overlay.position.x, self.overlay.position.y]),
            scale: (self.overlay.scale * 100.0).round() as u16,
        };
        if next.advanced(false, Mode::Dual) != &crate::advanced::AdvancedProfile::default() {
            warnings.push("Legacy import replaces Primary Dual rules and layers.".into());
        }
        next.clear_advanced(false, Mode::Dual);
        let profile = &mut next.profiles[Mode::Dual.index()];
        profile.clear();
        profile.extend(Control::ALL.into_iter().map(|source| Binding {
            source,
            player: Player::P1,
            target: source,
        }));
        let mut inputs = vec![Control::Up, Control::Down, Control::Left, Control::Right];
        if self.gp2_movement {
            inputs.extend([Control::LX, Control::LY]);
        }
        if self.gp2_right_stick {
            inputs.extend([Control::RX, Control::RY]);
        }
        for n in self.gp2_triggers {
            let x = legacy_control(&n)
                .filter(|c| c.kind() == 1)
                .ok_or_else(|| format!("Unknown legacy trigger: {n}"))?;
            inputs.push(x);
        }
        for n in self.gp2_buttons {
            let x = legacy_control(&n)
                .filter(|c| c.kind() == 2)
                .ok_or_else(|| format!("Unknown legacy button: {n}"))?;
            inputs.push(x);
        }
        for source in Control::ALL {
            if inputs.contains(&source) {
                profile.push(Binding {
                    source,
                    player: Player::P2,
                    target: source,
                });
            }
        }
        let decode = |names: Vec<String>| -> Result<Vec<Control>, String> {
            let mut out = Vec::new();
            for n in names {
                let b = legacy_control(&n)
                    .filter(|c| c.kind() == 2)
                    .ok_or_else(|| format!("Unknown legacy mute button: {n}"))?;
                if !out.contains(&b) {
                    out.push(b);
                }
            }
            Ok(out)
        };
        let p1 = decode(self.dual_quick_mute_p1)?;
        let p2 = decode(self.dual_quick_mute_p2)?;
        next.mute_p1 = p1.first().copied();
        next.mute_p1_extra = p1.into_iter().skip(1).collect();
        next.mute_p2 = p2.first().copied();
        next.mute_p2_extra = p2.into_iter().skip(1).collect();
        next.consume_mute_buttons = false;
        if let Some(c) = next.cycle_button {
            warnings.push(format!("{} remains reserved for mode cycling; unlike the original, it is not forwarded unless you change that hotkey.",c.name()));
        }
        // Raw maps are portable data, but raw device indices are not portable across OS/drivers.
        let mut imported_maps = 0;
        for (name, value) in self.pygame_maps.unwrap_or_default() {
            let map = raw_map(name, value, &mut warnings)?;
            if let Some(old) = next
                .raw_maps
                .iter()
                .position(|m| m.name.eq_ignore_ascii_case(&map.name))
            {
                let old_name = next.raw_maps[old].name.clone();
                for selection in [&mut next.raw_primary, &mut next.raw_secondary] {
                    if selection.as_ref().is_some_and(|s| s.map == old_name) {
                        *selection = None;
                    }
                }
                next.raw_maps[old] = map;
            } else {
                next.raw_maps.push(map);
            }
            imported_maps += 1;
        }
        if imported_maps > 0 {
            warnings.push("Raw pygame maps imported but inactive. SDL3 standard mapping remains selected until a raw map is explicitly assigned to a physical device.".into());
        }
        next.validate()?;
        *c = next;
        Ok(ImportReport {
            overlay,
            warnings,
            imported_maps,
        })
    }
}
