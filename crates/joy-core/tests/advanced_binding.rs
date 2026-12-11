use joy_core::{
    Binding, Calibration, Config, Control, LegacyConfig, Mode, Player, State,
    advanced::{Direction, Layer, Rule, Settings},
    normalized, route, route_pair,
};
fn pressed(buttons: &[Control]) -> State {
    let mut s = State::default();
    for c in buttons {
        s.set_button(*c, true);
    }
    s
}
fn bind(c: &mut Config, source: Control, target: Control, player: Player, settings: Settings) {
    c.set_target(Mode::Split, source, player, Some(target));
    c.advanced_mut(false, Mode::Split).rules.push(Rule {
        binding: Binding {
            source,
            target,
            player,
        },
        settings,
    });
}
#[test]
fn digital_to_stick_and_trigger() {
    let mut c = Config::default();
    c.profiles[3].clear();
    bind(
        &mut c,
        Control::A,
        Control::LX,
        Player::P1,
        Settings {
            direction: Direction::Negative,
            ..Default::default()
        },
    );
    bind(
        &mut c,
        Control::B,
        Control::RT,
        Player::P2,
        Settings {
            strength: 50,
            ..Default::default()
        },
    );
    c.validate().unwrap();
    let out = route(&c, Mode::Split, Some(pressed(&[Control::A, Control::B])));
    assert_eq!(out[0].axes[0], i16::MIN);
    assert_eq!(out[1].triggers[1], 127);
    assert_eq!(
        route(&c, Mode::Split, Some(State::default())),
        [State::default(); 2]
    );
}
#[test]
fn axis_to_button_direction_and_threshold() {
    let mut c = Config::default();
    c.profiles[3].clear();
    bind(
        &mut c,
        Control::RX,
        Control::B,
        Player::P2,
        Settings {
            direction: Direction::Negative,
            threshold: 60,
            ..Default::default()
        },
    );
    c.validate().unwrap();
    for (value, expected) in [(-32768, true), (-19660, false), (32767, false), (0, false)] {
        let mut s = State::default();
        s.axes[2] = value;
        assert_eq!(
            route(&c, Mode::Split, Some(s))[1].pressed(Control::B),
            expected
        );
    }
}
#[test]
fn trigger_to_button() {
    let mut c = Config::default();
    c.profiles[3].clear();
    c.set_target(Mode::Split, Control::LT, Player::P1, Some(Control::A));
    for (value, expected) in [(127, false), (128, true), (255, true), (0, false)] {
        let s = State {
            triggers: [value, 0],
            ..Default::default()
        };
        assert_eq!(
            route(&c, Mode::Split, Some(s))[0].pressed(Control::A),
            expected
        );
    }
}
#[test]
fn binding_chord_requires_all_and_releases() {
    let mut c = Config::default();
    c.profiles[3].clear();
    bind(
        &mut c,
        Control::A,
        Control::X,
        Player::P1,
        Settings {
            modifiers: vec![Control::LB, Control::RB],
            ..Default::default()
        },
    );
    c.validate().unwrap();
    assert!(
        !route(&c, Mode::Split, Some(pressed(&[Control::A, Control::LB])))[0].pressed(Control::X)
    );
    assert!(
        route(
            &c,
            Mode::Split,
            Some(pressed(&[Control::A, Control::LB, Control::RB]))
        )[0]
        .pressed(Control::X)
    );
    assert!(
        !route(&c, Mode::Split, Some(pressed(&[Control::A, Control::RB])))[0].pressed(Control::X)
    );
}
fn layer(name: &str, modifiers: Vec<Control>, player: Player) -> Layer {
    Layer {
        name: name.into(),
        modifiers,
        consume: true,
        bindings: vec![
            Binding {
                source: Control::A,
                player,
                target: Control::Y,
            },
            Binding {
                source: Control::LB,
                player,
                target: Control::LB,
            },
        ],
        rules: vec![],
    }
}
#[test]
fn most_specific_layer_wins_and_consumes_modifiers() {
    let mut c = Config::default();
    c.primary_advanced[3].layers = vec![
        layer("one", vec![Control::LB], Player::P1),
        layer("two", vec![Control::LB, Control::RB], Player::P2),
    ];
    c.validate().unwrap();
    let [a, b] = route(
        &c,
        Mode::Split,
        Some(pressed(&[Control::A, Control::LB, Control::RB])),
    );
    assert_eq!(a, State::default());
    assert!(b.pressed(Control::Y));
    assert!(!b.pressed(Control::LB));
    assert!(
        route(&c, Mode::Split, Some(pressed(&[Control::A, Control::LB])))[0].pressed(Control::Y)
    );
    assert!(route(&c, Mode::Split, Some(pressed(&[Control::A])))[1].pressed(Control::A));
}
#[test]
fn equal_priority_uses_order_and_roles_are_independent() {
    let mut c = Config::default();
    c.primary_advanced[3].layers = vec![
        layer("one", vec![Control::LB], Player::P1),
        layer("two", vec![Control::RB], Player::P2),
    ];
    c.secondary_advanced[3].layers = vec![layer("other", vec![Control::LB], Player::P2)];
    let input = Some(pressed(&[Control::A, Control::LB, Control::RB]));
    let [a, b] = route_pair(&c, Mode::Split, input, input);
    assert!(a.pressed(Control::Y));
    assert!(b.pressed(Control::Y));
    c.primary_advanced[3].layers.swap(0, 1);
    assert_eq!(route(&c, Mode::Split, input)[0], State::default());
}
#[test]
fn consumed_hotkey_cannot_activate_layer() {
    let mut c = Config::default();
    c.primary_advanced[3]
        .layers
        .push(layer("guide", vec![Control::Guide], Player::P1));
    assert!(
        route(
            &c,
            Mode::Split,
            Some(pressed(&[Control::Guide, Control::A]))
        )[1]
        .pressed(Control::A)
    );
}
#[test]
fn layer_validation_and_remap_cleanup() {
    let mut c = Config::default();
    c.primary_advanced[3]
        .layers
        .push(layer("one", vec![Control::LB], Player::P1));
    c.primary_advanced[3].layers[0].bindings.push(Binding {
        source: Control::A,
        player: Player::P2,
        target: Control::B,
    });
    assert!(c.validate().is_err());
    c.primary_advanced[3].layers.clear();
    bind(
        &mut c,
        Control::A,
        Control::X,
        Player::P1,
        Settings {
            modifiers: vec![Control::LB],
            ..Default::default()
        },
    );
    c.set_target(Mode::Split, Control::A, Player::P2, Some(Control::B));
    assert!(c.primary_advanced[3].rules.is_empty());
    c.validate().unwrap();
}
#[test]
fn presets_store_routes_not_global_settings() {
    let mut c = Config::default();
    c.save_preset("Default", false).unwrap();
    c.set_target(Mode::Split, Control::A, Player::P1, Some(Control::X));
    c.primary_calibration.stick_curve[0] = 200;
    c.poll_hz = 500;
    c.save_preset("Custom", false).unwrap();
    assert!(c.save_preset("custom", false).is_err());
    c.load_preset("Default").unwrap();
    assert_eq!(c.primary_calibration, Calibration::default());
    assert_eq!(c.poll_hz, 500);
    assert_eq!(
        c.target(Mode::Split, Control::A, Player::P2),
        Some(Control::A)
    );
    c.load_preset("Custom").unwrap();
    assert_eq!(c.primary_calibration.stick_curve[0], 200);
    assert_eq!(
        c.target(Mode::Split, Control::A, Player::P1),
        Some(Control::X)
    );
    assert_eq!(
        c,
        serde_json::from_str::<Config>(&serde_json::to_string(&c).unwrap()).unwrap()
    );
}
#[test]
fn calibration_defaults_curve_and_radial_limit() {
    let mut raw = State::default();
    raw.axes = [16384, 0, i16::MAX, i16::MAX];
    raw.triggers = [128, 0];
    assert_eq!(Calibration::default().apply(raw), raw);
    let mut cal = Calibration::default();
    cal.stick_curve[0] = 200;
    cal.trigger_curve[0] = 200;
    cal.radial_limit[1] = true;
    let output = cal.apply(raw);
    assert!((output.axes[0] - 8192).abs() < 4);
    assert_eq!(output.triggers[0], 64);
    let m = normalized(output.axes[2]).hypot(normalized(output.axes[3]));
    assert!((m - 1.0).abs() < 0.001);
}
#[test]
fn legacy_import_replaces_only_primary_dual_advanced() {
    let mut c = Config::default();
    c.primary_advanced[2]
        .layers
        .push(layer("one", vec![Control::LB], Player::P1));
    c.primary_advanced[3]
        .layers
        .push(layer("keep", vec![Control::RB], Player::P2));
    c.save_preset("Previous", false).unwrap();
    let report = LegacyConfig::parse(include_str!("fixtures/original-binds.json"))
        .unwrap()
        .apply(&mut c)
        .unwrap();
    assert!(c.primary_advanced[2].layers.is_empty());
    assert_eq!(c.primary_advanced[3].layers.len(), 1);
    assert_eq!(c.presets[0].primary_advanced[2].layers.len(), 1);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("rules and layers"))
    );
}
#[test]
fn previous_config_uses_empty_advanced_and_linear_curves() {
    let c: Config = serde_json::from_str(include_str!("../../../examples/config.json")).unwrap();
    c.validate().unwrap();
    assert!(
        c.primary_advanced
            .iter()
            .all(|p| p.layers.is_empty() && p.rules.is_empty())
    );
    assert_eq!(c.primary_calibration.stick_curve, [100; 2]);
    assert!(c.presets.is_empty());
}
#[test]
fn example_configuration_is_valid() {
    let c: Config =
        serde_json::from_str(include_str!("../../../examples/advanced-config.json")).unwrap();
    c.validate().unwrap();
    assert_eq!(c.presets[0].name, "Default");
    let s = pressed(&[Control::A]);
    assert_eq!(route(&c, Mode::Split, Some(s))[1].triggers[1], 204);
    let s = pressed(&[Control::A, Control::LB, Control::RB]);
    assert!(route(&c, Mode::Split, Some(s))[0].pressed(Control::X));
}
#[test]
fn feedback_follows_active_layer() {
    use joy_core::device_engine::{Rumble, feedback_for_input};
    let mut c = Config::default();
    c.rumble_enabled = true;
    c.primary_advanced[3]
        .layers
        .push(layer("P2 only", vec![Control::LB], Player::P2));
    let motors = [
        Rumble {
            low: 100,
            high: 200,
        },
        Rumble {
            low: 300,
            high: 400,
        },
    ];
    assert_eq!(
        feedback_for_input(
            &c,
            Mode::Split,
            false,
            Some(pressed(&[Control::LB])),
            [false, false],
            motors
        ),
        motors[1]
    );
    assert_eq!(
        feedback_for_input(&c, Mode::Split, false, None, [false, false], motors),
        Rumble::default()
    );
}

#[test]
fn hysteresis_holds_until_release_and_resets_on_disconnect() {
    let mut c = Config::default();
    c.profiles[3].clear();
    bind(
        &mut c,
        Control::RX,
        Control::A,
        Player::P2,
        Settings {
            threshold: 60,
            hysteresis: 15,
            ..Default::default()
        },
    );
    c.validate().unwrap();
    let mut router = joy_core::advanced::Router::default();
    for (value, expected) in [
        (18000, false),
        (22000, true),
        (18000, true),
        (13000, false),
        (18000, false),
        (22000, true),
    ] {
        let s = State {
            axes: [0, 0, value, 0],
            ..Default::default()
        };
        assert_eq!(
            router.route(&c, Mode::Split, Some(s), None)[1].pressed(Control::A),
            expected
        );
    }
    assert_eq!(
        router.route(&c, Mode::Split, None, None),
        [State::default(); 2]
    );
    let s = State {
        axes: [0, 0, 18000, 0],
        ..Default::default()
    };
    assert!(!router.route(&c, Mode::Split, Some(s), None)[1].pressed(Control::A));
}
