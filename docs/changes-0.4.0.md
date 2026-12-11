# 0.4.0 changes

- Add button-to-axis, button-to-trigger, axis-to-button and trigger-to-button conversion.
- Add direction, threshold, output strength and held button conditions per binding.
- Add up to eight hold layers per role and mode. Longer chords win, with list order as the tie breaker.
- Preserve destination restrictions for P1, P2 and Split in every layer.
- Add independent stick and trigger response curves and an optional circular magnitude limit.
- Add named presets for routing and calibration, with save, load, replace and delete in the draft editor.
- Copy, reset and clear conditions and layers with their base profile. Remove obsolete rules after remapping a target.
- Use the active layer for vibration destinations and display the selected layer in the device monitor.
- Keep legacy import atomic. Replace Primary Dual advanced settings with a warning. Preserve all other mode profiles and presets.
- Include an advanced configuration example and 14 new core test cases.

The Windows HIDMaestro adapter and experimental macOS IOKit adapter remain unchanged. The Device Engine checkpoints remain open. The CoreHID backend is planned for 0.5.0.

Source only. Rust compilation and hardware validation have not run.
