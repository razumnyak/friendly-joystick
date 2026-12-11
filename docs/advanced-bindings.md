# Advanced bindings

Open Edit bindings. Select the input role and mode. Change the target in the main table. All 21 standard controls can target any of the 21 virtual controls.

The editor waits for the worker to acknowledge suspension. The preview and worker use separate instances of the same stateful routing engine. Select Apply & save to commit the draft. Discard edits restores the acknowledged configuration.

## Conversion rules

Open Binding conditions to edit a mapped source and target. A rule can require up to four other physical buttons. All required buttons must be held. The condition does not consume those buttons. Their own bindings still apply.

| Source | Target | Conversion |
|---|---|---|
| Button | Button | Pressed or released |
| Button | Stick axis | Positive or negative value, with strength 1–100% |
| Button | Trigger | Strength 1–100% |
| Stick axis | Button | Direction and threshold 1–100% |
| Trigger | Button | Threshold 1–100% |
| Analog | Analog | Existing normalized translation |

The default threshold is 50%. Either direction accepts the magnitude of a stick axis. For a button mapped to a stick, Either sends a positive value. Conversion uses calibrated input. The press threshold is evaluated on each sample. A release margin lowers the threshold while the rule is latched. For example, a press threshold of 60% and margin of 15% give a release threshold of 45%. The latch resets when the input is lost, the mode or layer changes, the modifier condition fails, or the output is muted. It also resets on configuration changes and suspension. A zero margin preserves earlier behavior. The stateless `route_pair` helper evaluates a single sample without latch history.

Several inputs can target the same control. Buttons use OR. Triggers use the highest value. Sticks use the value with the largest absolute magnitude. Equal stick magnitudes use the first binding in routing order. Each sample produces a complete output report, including releases.

## Hold layers

A layer contains a complete alternate profile for one role and mode. It does not inherit live changes to the base profile. Use Copy base bindings to copy the current base profile and rules into a layer.

1. Open Hold layers and select Add hold layer.
2. Enter a name. Select one to four modifier buttons in Hold.
3. Edit Layer bindings and Layer conditions.
4. Enable Consume hold buttons if the layer must suppress its own modifiers in virtual output.
5. Apply the draft.

A layer is active while all its modifiers are held. If several layers match, the one with the most modifiers wins. Equal-size chords use list order. Move up changes this order. Releasing a modifier selects the next matching layer or the base profile. The engine evaluates binding conditions against the state before layer consumption. A consumed modifier can therefore still satisfy a condition in the selected layer.

Cycle and consumed Quick Mute buttons are reserved on Primary. The engine removes them before evaluating conditions and layers. The editor warns about a chord that uses a reserved button. Quick Mute still neutralizes the target player after merging both physical sources.

A Split profile permits at most one destination per source in each layer and in the base profile. P1 and P2 restrict the target player in every layer. A role and mode can contain up to eight layers. A layer name must be unique within the profile. Two layers cannot use the same set of modifier buttons.

## Calibration

Each role has independent stick and trigger curves. The exponent is 50–300%, where 100% is linear. A value above 100% reduces small movements. A value below 100% increases them. Dead zone and inversion apply before the curve. Stick gain applies after it. Circular limit caps the radial magnitude at 1 without changing the direction.

The default calibration preserves existing input values. Circular limit defaults to off to preserve existing diagonal behavior. Existing radial dead zones and linear gain use the previous formula.

## Named presets

A preset stores the eight base profiles, all conditions and layers, and calibration for both roles. It does not store device assignments, raw maps, hotkeys, overlay settings, vibration settings or polling rate. These remain global. A configuration can contain up to 32 presets.

Open Named presets. Enter a name and select Save new preset. To reuse a saved preset, select its name and Load into draft. Use Replace preset to overwrite its contents, or Delete preset to remove it. These operations affect the draft until Apply & save. Discard edits cancels them.

Import and export include presets. See `examples/advanced-config.json` for an example. Presets with advanced fields require 0.4.0 or later.

## Compatibility

The configuration schema number remains 1. Missing advanced fields, curve fields and hysteresis use defaults. A 0.3.2 configuration loads without changes to routing or calibration. Older applications may reject new fields.

Importing an original `binds.json` replaces the Primary Dual base profile, its conditions and its layers. The import reports a warning if it removes advanced rules or layers. Other roles, modes, saved presets and calibration remain unchanged. Existing legacy hotkey, raw map and overlay migration behavior remains in place.

The platform adapters still send standard virtual gamepad reports. No Windows driver or macOS API change is required by these rules. Compilation and device operation have not been verified for this version.
