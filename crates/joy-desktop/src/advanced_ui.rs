use crate::locale::tr;
use eframe::egui::{self, Ui};
use joy_core::{
    Binding, Config, Control, Mode, Player, State,
    advanced::{self, Direction, Layer, Rule, Settings},
};

fn chord_ui(ui: &mut Ui, modifiers: &mut Vec<Control>, excluded: Option<Control>) {
    let label = if modifiers.is_empty() {
        "None".into()
    } else {
        modifiers
            .iter()
            .map(|c| c.name())
            .collect::<Vec<_>>()
            .join(" + ")
    };
    ui.menu_button(label, |ui| {
        for c in Control::BUTTONS {
            let mut checked = modifiers.contains(&c);
            if ui
                .add_enabled(
                    checked || (modifiers.len() < 4 && excluded != Some(c)),
                    egui::Checkbox::new(&mut checked, c.name()),
                )
                .changed()
            {
                modifiers.retain(|m| *m != c);
                if checked {
                    modifiers.push(c);
                }
            }
        }
    });
}
fn rules_ui(
    ui: &mut Ui,
    bindings: &[Binding],
    rules: &mut Vec<Rule>,
    filter: Option<Control>,
    reserved: &[Control],
) {
    for (i, b) in bindings.iter().copied().enumerate() {
        if filter.is_some_and(|c| c != b.source) {
            continue;
        }
        ui.push_id(i, |ui| {
            let mut settings = rules
                .iter()
                .find(|r| r.binding == b)
                .map(|r| r.settings.clone())
                .unwrap_or_default();
            let original = settings.clone();
            let label = format!(
                "{} → {} {}",
                b.source.name(),
                if b.player == Player::P1 { "P1" } else { "P2" },
                b.target.name()
            );
            ui.collapsing(label, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Require buttons"));
                    chord_ui(ui, &mut settings.modifiers, Some(b.source));
                });
                if settings.modifiers.iter().any(|c| reserved.contains(c)) {
                    ui.colored_label(
                        egui::Color32::YELLOW,
                        tr("This condition uses a reserved hotkey."),
                    );
                }
                if b.source.kind() == 0 && b.target.kind() == 2
                    || b.source.kind() == 2 && b.target.kind() == 0
                {
                    ui.horizontal(|ui| {
                        ui.label(tr("Direction"));
                        egui::ComboBox::from_id_salt("direction")
                            .selected_text(tr(settings.direction.name()))
                            .show_ui(ui, |ui| {
                                for direction in Direction::ALL {
                                    ui.selectable_value(
                                        &mut settings.direction,
                                        direction,
                                        tr(direction.name()),
                                    );
                                }
                            });
                    });
                    if b.source.kind() == 2 {
                        ui.label(tr("Either sends the positive direction."));
                    }
                }
                if b.source.kind() != 2 && b.target.kind() == 2 {
                    ui.add(
                        egui::Slider::new(&mut settings.threshold, 1..=100)
                            .suffix("%")
                            .text(tr("Press threshold")),
                    );
                    let limit = settings.threshold.saturating_sub(1);
                    settings.hysteresis = settings.hysteresis.min(limit);
                    ui.add(
                        egui::Slider::new(&mut settings.hysteresis, 0..=limit)
                            .suffix("%")
                            .text(tr("Release margin")),
                    );
                    ui.label(format!(
                        "{}: {}%",
                        tr("Release threshold"),
                        settings.threshold - settings.hysteresis
                    ));
                }
                if b.source.kind() == 2 && b.target.kind() != 2 {
                    ui.add(
                        egui::Slider::new(&mut settings.strength, 1..=100)
                            .suffix("%")
                            .text(tr("Output strength")),
                    );
                }
                if ui.button(tr("Reset rule")).clicked() {
                    settings = Settings::default();
                }
            });
            if settings != original {
                rules.retain(|r| r.binding != b);
                if settings != Settings::default() {
                    rules.push(Rule {
                        binding: b,
                        settings,
                    });
                }
            }
        });
    }
}
fn layer_bindings_ui(ui: &mut Ui, mode: Mode, layer: &mut Layer) {
    egui::Grid::new("layer-bindings")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            ui.label(tr("Input"));
            ui.label(tr("P1"));
            ui.label(tr("P2"));
            ui.end_row();
            for source in Control::ALL {
                ui.label(source.name());
                for player in Player::ALL {
                    let mut target = layer
                        .bindings
                        .iter()
                        .find(|b| b.source == source && b.player == player)
                        .map(|b| b.target);
                    let old = target;
                    let enabled = !(mode == Mode::P1 && player == Player::P2
                        || mode == Mode::P2 && player == Player::P1);
                    ui.add_enabled_ui(enabled, |ui| {
                        egui::ComboBox::from_id_salt((source, player.index()))
                            .selected_text(target.map(Control::name).unwrap_or(tr("Unbound")))
                            .width(130.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut target, None, tr("Unbound"));
                                for c in Control::ALL {
                                    ui.selectable_value(&mut target, Some(c), c.name());
                                }
                            });
                    });
                    if target != old {
                        layer.bindings.retain(|b| {
                            !(b.source == source
                                && (b.player == player
                                    || (mode == Mode::Split && target.is_some())))
                        });
                        if let Some(target) = target {
                            layer.bindings.push(Binding {
                                source,
                                player,
                                target,
                            });
                        }
                        let bindings = &layer.bindings;
                        layer.rules.retain(|r| bindings.contains(&r.binding));
                    }
                }
                ui.end_row();
            }
        });
}
pub fn binding_ui(
    ui: &mut Ui,
    config: &mut Config,
    mode: Mode,
    secondary: bool,
    filter: Option<Control>,
    live: Option<State>,
) {
    ui.push_id((mode.index(), secondary, "advanced"), |ui| {
        let base = config.profile(secondary, mode).to_vec();
        let state = live.map(|s| advanced::prepared(config, mode, secondary, s));
        let reserved: Vec<Control> = if secondary { vec![] } else {
            config.cycle_button.into_iter().chain(config.mute_buttons(0).chain(config.mute_buttons(1)).filter(|_| mode == Mode::Dual && config.consume_mute_buttons)).collect()
        };
        let profile = config.advanced_mut(secondary, mode);
        egui::CollapsingHeader::new(tr("Binding conditions")).id_salt("Binding conditions").show(ui, |ui| { rules_ui(ui, &base, &mut profile.rules, filter, &reserved); });
        egui::CollapsingHeader::new(tr("Hold layers")).id_salt("Hold layers").show(ui, |ui| {
            let active = state.and_then(|s| advanced::active_layer(profile, s)).map(|l| l.name.clone());
            if let Some(name) = active { ui.label(format!("{}: {name}",tr("Preview layer"))); }
            else if live.is_some() { ui.label(tr("Preview layer: Base")); }
            ui.label(tr("A held chord selects a complete alternate profile. Longer chords take priority."));
            let base_rules = profile.rules.clone();
            let mut remove = None;
            let mut move_up = None;
            for (i, layer) in profile.layers.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{}.", i + 1));
                        ui.text_edit_singleline(&mut layer.name);
                        if ui.add_enabled(i > 0, egui::Button::new(tr("Move up"))).clicked() { move_up = Some(i); }
                        if ui.button(tr("Remove layer")).clicked() { remove = Some(i); }
                    });
                    ui.horizontal_wrapped(|ui| { ui.label(tr("Hold")); chord_ui(ui, &mut layer.modifiers, None); ui.checkbox(&mut layer.consume,tr("Consume hold buttons")); });
                    if layer.modifiers.iter().any(|c| reserved.contains(c)) { ui.colored_label(egui::Color32::YELLOW, tr("This chord uses a reserved hotkey. Change the chord or hotkey.")); }
                    ui.horizontal(|ui| {
                        if ui.button(tr("Copy base bindings")).clicked() { layer.bindings = base.clone(); layer.rules = base_rules.clone(); }
                        if ui.button(tr("Clear layer")).clicked() { layer.bindings.clear(); layer.rules.clear(); }
                    });
                    egui::CollapsingHeader::new(tr("Layer bindings")).id_salt("Layer bindings").show(ui, |ui| layer_bindings_ui(ui, mode, layer));
                    egui::CollapsingHeader::new(tr("Layer conditions")).id_salt("Layer conditions").show(ui, |ui| rules_ui(ui, &layer.bindings, &mut layer.rules, None, &reserved));
                    ui.separator();
                });
            }
            if let Some(i) = remove { profile.layers.remove(i); }
            else if let Some(i) = move_up { profile.layers.swap(i, i - 1); }
            let next_modifier = [Control::LB, Control::RB, Control::L3, Control::R3, Control::Back, Control::Start].into_iter().chain(Control::BUTTONS).find(|c| !reserved.contains(c) && !profile.layers.iter().any(|l| l.modifiers.as_slice() == [*c]));
            if ui.add_enabled(profile.layers.len() < 8 && next_modifier.is_some(), egui::Button::new(tr("Add hold layer"))).clicked()
                && let Some(c) = next_modifier {
                    let name = (1..=99).map(|n| format!("Layer {n}")).find(|name| !profile.layers.iter().any(|l| l.name.eq_ignore_ascii_case(name))).unwrap_or_else(|| "New layer".into());
                    profile.layers.push(Layer { name, modifiers: vec![c], consume: true, bindings: base.clone(), rules: profile.rules.clone() });
                }
        });
    });
}
pub fn preset_ui(
    ui: &mut Ui,
    config: &mut Config,
    name: &mut String,
) -> Option<Result<String, String>> {
    let mut result = None;
    egui::CollapsingHeader::new(tr("Named presets")).id_salt("Named presets").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Name")); ui.text_edit_singleline(name);
            ui.menu_button(tr("Choose preset"), |ui| {
                for preset in &config.presets { if ui.button(preset.name.as_str()).clicked() { *name = preset.name.clone(); ui.close(); } }
            });
        });
        let exists = config.presets.iter().any(|p| p.name.eq_ignore_ascii_case(name.trim()));
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!exists && !name.trim().is_empty(), egui::Button::new(tr("Save new preset"))).clicked() { result = Some(config.save_preset(name, false).map(|_| "Preset saved in draft".into())); }
            if ui.add_enabled(exists, egui::Button::new(tr("Load into draft"))).clicked() { result = Some(config.load_preset(name.trim()).map(|_| "Preset loaded into draft".into())); }
            if ui.add_enabled(exists, egui::Button::new(tr("Replace preset"))).clicked() { result = Some(config.save_preset(name, true).map(|_| "Preset replaced in draft".into())); }
            if ui.add_enabled(exists, egui::Button::new(tr("Delete preset"))).clicked() { config.presets.retain(|p| !p.name.eq_ignore_ascii_case(name.trim())); result = Some(Ok("Preset removed from draft".into())); }
        });
        ui.label(tr("Presets store routing profiles, layers, calibration and universal bindings. Apply & save commits the draft."));
    });
    result
}
