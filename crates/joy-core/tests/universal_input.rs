use joy_core::{
    Config, Control, Mode, Player, State,
    advanced::{Direction, Router, Settings},
    universal::{self, Key, Route, Source},
};
use std::collections::HashMap;
fn rule(source: Source, slot: u8, target: Control, direction: Direction) -> Route {
    Route {
        source,
        slot,
        target,
        settings: Settings {
            direction,
            ..Settings::default()
        },
    }
}
#[test]
fn older_config_keeps_two_outputs() {
    let cfg = Config::default();
    let encoded = serde_json::to_value(&cfg).unwrap();
    assert!(encoded.get("universal").is_none());
    let decoded: Config = serde_json::from_value(encoded).unwrap();
    assert_eq!(decoded, cfg);
    assert_eq!(cfg.universal.output_count, 2);
    let mut state = State::default();
    state.set_button(Control::B, true);
    let base = Router::default().route(&cfg, Mode::Dual, Some(state), None);
    let out = universal::combine(&cfg, Mode::Dual, base, [Some(state), None], &HashMap::new());
    assert_eq!(&out[..2], &base);
    assert_eq!(out[2..], [State::default(); 2]);
}
#[test]
fn keyboard_routes_without_gamepad_and_releases() {
    let mut c = Config::default();
    let source = Source::Key(Key::W);
    c.universal.routes[Mode::P1.index()].push(rule(source, 1, Control::LY, Direction::Positive));
    c.validate().unwrap();
    let out = universal::combine(
        &c,
        Mode::P1,
        [State::default(); 2],
        [None; 2],
        &HashMap::from([(source, 1)]),
    );
    assert_eq!(out[0].axes[1], 32767);
    let out = universal::combine(
        &c,
        Mode::P1,
        [State::default(); 2],
        [None; 2],
        &HashMap::new(),
    );
    assert_eq!(out, [State::default(); 4]);
}
#[test]
fn opposite_desktop_buttons_cancel() {
    let mut c = Config::default();
    let a = Source::Key(Key::A);
    let d = Source::Key(Key::D);
    c.universal.routes[0] = vec![
        rule(a, 1, Control::LX, Direction::Negative),
        rule(d, 1, Control::LX, Direction::Positive),
    ];
    c.validate().unwrap();
    let out = universal::combine(
        &c,
        Mode::P1,
        [State::default(); 2],
        [None; 2],
        &HashMap::from([(a, 1), (d, 1)]),
    );
    assert_eq!(out[0].axes[0], 0);
}
#[test]
fn pointer_speed_is_rate_independent() {
    assert_eq!(universal::pointer_axis(8.0, 0.01, 1600), 16384);
    assert_eq!(universal::pointer_axis(16.0, 0.02, 1600), 16384);
    assert_eq!(universal::pointer_axis(-100.0, 0.01, 1600), -32768);
    assert_eq!(universal::pointer_axis(1.0, 0.5, 1600), 0);
    assert_eq!(universal::pointer_axis(0.0, 0.01, 1600), 0);
}
#[test]
fn extra_player_and_split_validation() {
    let mut c = Config::default();
    c.universal.output_count = 4;
    let source = Source::Primary(Control::A);
    c.universal.routes[Mode::Split.index()].push(rule(source, 3, Control::X, Direction::Either));
    assert!(c.validate().is_err());
    c.set_target(Mode::Split, Control::A, Player::P2, None);
    c.validate().unwrap();
    let mut state = State::default();
    state.set_button(Control::A, true);
    let base = Router::default().route(&c, Mode::Split, Some(state), None);
    let out = universal::combine(&c, Mode::Split, base, [Some(state), None], &HashMap::new());
    assert!(out[2].pressed(Control::X));
    assert!(!out[0].pressed(Control::A));
    assert!(!out[1].pressed(Control::A));
    c.universal.output_count = 2;
    assert!(c.validate().is_err());
}
#[test]
fn mute_applies_to_desktop_routes() {
    let mut c = Config::default();
    c.mute_p1 = Some(Control::LB);
    let source = Source::Key(Key::Space);
    c.universal.routes[Mode::Dual.index()] = vec![
        rule(source, 1, Control::A, Direction::Either),
        rule(source, 2, Control::A, Direction::Either),
    ];
    c.validate().unwrap();
    let mut raw = State::default();
    raw.set_button(Control::LB, true);
    let out = universal::combine(
        &c,
        Mode::Dual,
        [State::default(); 2],
        [Some(raw), None],
        &HashMap::from([(source, 1)]),
    );
    assert_eq!(out[0], State::default());
    assert!(out[1].pressed(Control::A));
}
#[test]
fn legacy_import_preserves_new_routes() {
    let mut c = Config::default();
    c.universal.output_count = 3;
    c.universal.routes[Mode::Dual.index()].push(rule(
        Source::Key(Key::Space),
        3,
        Control::A,
        Direction::Either,
    ));
    let before = c.universal.clone();
    joy_core::LegacyConfig::parse(include_str!("fixtures/original-binds.json"))
        .unwrap()
        .apply(&mut c)
        .unwrap();
    assert_eq!(c.universal, before);
}
#[test]
fn extra_feedback_follows_role() {
    use joy_core::device_engine::{Rumble, feedback_for_all};
    let mut c = Config::default();
    c.rumble_enabled = true;
    c.universal.output_count = 3;
    c.universal.routes[Mode::Dual.index()].push(rule(
        Source::Secondary(Control::A),
        3,
        Control::A,
        Direction::Either,
    ));
    let motor = Rumble {
        low: 10000,
        high: 3000,
    };
    let values = [
        Rumble::default(),
        Rumble::default(),
        motor,
        Rumble::default(),
    ];
    assert_eq!(
        feedback_for_all(
            &c,
            Mode::Dual,
            true,
            Some(State::default()),
            [false; 2],
            values
        ),
        motor
    );
    assert!(
        feedback_for_all(
            &c,
            Mode::Dual,
            false,
            Some(State::default()),
            [false; 2],
            values
        )
        .silent()
    );
}
#[test]
fn named_preset_restores_universal_routes() {
    let mut c = Config::default();
    c.universal.output_count = 3;
    c.universal.routes[Mode::Dual.index()].push(rule(
        Source::Key(Key::Space),
        3,
        Control::A,
        Direction::Either,
    ));
    let before = c.universal.clone();
    c.save_preset("desktop", false).unwrap();
    c.universal = Default::default();
    c.load_preset("desktop").unwrap();
    assert_eq!(c.universal, before);
}

#[test]
fn mouse_motion_defaults_to_cursor_and_roundtrips_raw() {
    use joy_core::universal::{MouseMotion, UniversalConfig};
    let old = serde_json::json!({"output_count":2,"mouse_full_speed":1600,"routes":[[],[],[],[]]});
    let mut config: UniversalConfig = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(config.mouse_motion, MouseMotion::Cursor);
    assert_eq!(serde_json::to_value(&config).unwrap(), old);
    config.mouse_motion = MouseMotion::RawRelative;
    let encoded = serde_json::to_value(&config).unwrap();
    assert_eq!(encoded["mouse_motion"], "RawRelative");
    assert_eq!(
        serde_json::from_value::<UniversalConfig>(encoded).unwrap(),
        config
    );
}

#[test]
fn relative_events_roundtrip_and_legacy_import_preserve_mode() {
    use joy_core::universal::MouseMotion;
    let mut config = Config::default();
    config.universal.mouse_motion = MouseMotion::RelativeEvents;
    config.universal.routes[0].push(rule(Source::MouseX, 1, Control::RX, Direction::Either));
    config.validate().unwrap();
    let encoded = serde_json::to_value(&config).unwrap();
    assert_eq!(encoded["universal"]["mouse_motion"], "RelativeEvents");
    let mut decoded: Config = serde_json::from_value(encoded).unwrap();
    assert_eq!(decoded, config);
    let before = decoded.universal.clone();
    joy_core::LegacyConfig::parse(include_str!("fixtures/original-binds.json"))
        .unwrap()
        .apply(&mut decoded)
        .unwrap();
    assert_eq!(decoded.universal, before);
    config.save_preset("relative", false).unwrap();
    config.universal = Default::default();
    config.load_preset("relative").unwrap();
    assert_eq!(config.universal, before);
}
