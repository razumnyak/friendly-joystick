use joy_core::{Config, Control, LegacyConfig, Mode, Player, State, route};
use serde::Deserialize;

const ORIGINAL: &str = include_str!("fixtures/original-binds.json");
#[derive(Deserialize)]
struct Case {
    held: Vec<String>,
    input: State,
    original: [State; 2],
}

#[test]
fn original_file_migrates_every_supported_section() {
    let mut c = Config::default();
    // User changes outside Primary Dual must survive import.
    c.set_target(Mode::Split, Control::A, Player::P1, Some(Control::X));
    c.set_target_for(true, Mode::Dual, Control::B, Player::P2, Some(Control::Y));
    c.primary_calibration.stick_deadzone = [5, 7];
    let before = c.clone();
    let report = LegacyConfig::parse(ORIGINAL)
        .unwrap()
        .apply(&mut c)
        .unwrap();
    assert_eq!(report.imported_maps, 2);
    assert!(report.overlay.enabled);
    assert_eq!(report.overlay.scale, 100);
    assert_eq!(report.overlay.position, None);
    assert_eq!(c.mute_p1, Some(Control::RB));
    assert_eq!(c.mute_p2, Some(Control::LB));
    assert!(!c.consume_mute_buttons);
    let expected = [
        Control::LX,
        Control::LY,
        Control::RX,
        Control::RY,
        Control::Up,
        Control::Down,
        Control::Left,
        Control::Right,
        Control::B,
        Control::Start,
    ];
    for source in Control::ALL {
        assert_eq!(c.target(Mode::Dual, source, Player::P1), Some(source));
        assert_eq!(
            c.target(Mode::Dual, source, Player::P2),
            expected.contains(&source).then_some(source)
        );
    }
    for m in [Mode::P1, Mode::P2, Mode::Split] {
        assert_eq!(c.profile(false, m), before.profile(false, m));
    }
    assert_eq!(c.secondary_profiles, before.secondary_profiles);
    assert_eq!(c.primary_calibration, before.primary_calibration);
    assert!(c.raw_primary.is_none());
    assert!(c.raw_secondary.is_none());
    let xbox = c
        .raw_maps
        .iter()
        .find(|m| m.name == "controller (xbox one for windows)")
        .unwrap();
    let ds = c.raw_maps.iter().find(|m| m.name == "dualsense").unwrap();
    assert_eq!(
        xbox.axes,
        [Some(0), Some(1), Some(2), Some(3), Some(4), Some(5)]
    );
    assert_eq!(xbox.buttons[14], Some(11));
    assert_eq!(ds.axes, xbox.axes);
    assert_eq!(ds.invert_y, [true, true]);
    assert_eq!(
        ds.buttons,
        [
            Some(0),
            Some(1),
            Some(2),
            Some(3),
            Some(9),
            Some(10),
            Some(7),
            Some(8),
            Some(11),
            Some(12),
            Some(13),
            Some(14),
            Some(6),
            Some(4),
            Some(15)
        ]
    );
    assert_eq!(
        serde_json::from_str::<Config>(&serde_json::to_string(&c).unwrap()).unwrap(),
        c
    );
}
#[test]
fn original_python_golden_routing() {
    let mut c = Config::default();
    LegacyConfig::parse(ORIGINAL)
        .unwrap()
        .apply(&mut c)
        .unwrap();
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("fixtures/legacy-routing-golden.json")).unwrap();
    for case in cases {
        // Intentional difference: the new cycle hotkey is consumed, and the original
        // normalized-state oracle does not emulate a mode switch. Keep Dual selected.
        let mut expected = case.original;
        for s in &mut expected {
            s.set_button(Control::Guide, false);
        }
        assert_eq!(
            route(&c, Mode::Dual, Some(case.input)),
            expected,
            "held: {:?}",
            case.held
        );
    }
}
#[test]
fn raw_dualsense_decoding() {
    let mut c = Config::default();
    LegacyConfig::parse(ORIGINAL)
        .unwrap()
        .apply(&mut c)
        .unwrap();
    let ds = c.raw_maps.iter().find(|m| m.name == "dualsense").unwrap();
    let axes = [1000, 2000, -3000, -4000, -32768, 32767];
    let mut buttons = [false; 16];
    buttons[9] = true;
    buttons[15] = true;
    buttons[13] = true;
    let s = ds.decode(&axes, &buttons, 2).unwrap();
    assert_eq!(s.axes, [1000, -2000, -3000, 4000]);
    assert_eq!(s.triggers, [0, 255]);
    assert!(s.pressed(Control::LB));
    assert!(s.pressed(Control::Guide));
    assert!(s.pressed(Control::Left));
    assert!(s.pressed(Control::Right));
    assert!(ds.decode(&axes, &buttons[..15], 0).is_err());
    assert!(ds.decode(&axes[..5], &buttons, 0).is_err());
}
#[test]
fn partial_defaults_bom_and_atomic_error() {
    let mut c = Config::default();
    let r = LegacyConfig::parse(
        "\u{feff}{\"overlay\":{\"enabled\":false,\"position\":{\"x\":120,\"y\":30},\"scale\":2.5}}",
    )
    .unwrap()
    .apply(&mut c)
    .unwrap();
    assert!(!r.overlay.enabled);
    assert_eq!(r.overlay.position, Some([120, 30]));
    assert_eq!(r.overlay.scale, 250);
    assert_eq!(c.mute_p1, Some(Control::R3));
    assert_eq!(c.mute_p2, Some(Control::L3));
    let before = c.clone();
    assert!(
        LegacyConfig::parse(r#"{"pygame_maps":{"xbox":{"lx":-1}}}"#)
            .unwrap()
            .apply(&mut c)
            .is_err()
    );
    assert_eq!(c, before);
    assert!(LegacyConfig::parse(r#"{"version":1}"#).is_err());
    assert!(LegacyConfig::parse(r#"{"unrelated":true}"#).is_err());
}
#[test]
fn dpad_always_and_digital_trigger() {
    let mut c = Config::default();
    LegacyConfig::parse(r#"{"gp2_movement":false,"gp2_triggers":["rt"],"pygame_maps":{"dualsense":{"buttons":{"LT_BUTTON":10,"RT_BUTTON":null}}}}"#).unwrap().apply(&mut c).unwrap();
    assert_eq!(c.target(Mode::Dual, Control::LX, Player::P2), None);
    assert_eq!(
        c.target(Mode::Dual, Control::Up, Player::P2),
        Some(Control::Up)
    );
    assert_eq!(
        c.target(Mode::Dual, Control::RT, Player::P2),
        Some(Control::RT)
    );
    let mut buttons = [false; 11];
    buttons[10] = true;
    let s = c.raw_maps[0].decode(&[-32768; 6], &buttons, 1).unwrap();
    assert_eq!(s.triggers, [255, 0]);
    assert!(s.pressed(Control::Up));
}
