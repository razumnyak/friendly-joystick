# Changes in 0.6.0

- Require explicit confirmation after a controller without a unique serial disappears. Reject recycled SDL IDs for weak selections.
- Neutralize output and close isolation on command pipe EOF. Add an optional finite physical vibration request in the device panel.
- Add analog-to-button hysteresis. Reset latches on input loss, routing changes and suspension. Preserve old configuration defaults.
- Add a macOS visibility probe for P1/P2 through IOKit and SDL3 Gamepad API. Run it in an independent process with a bounded lifetime.
- Draw Xbox and DualSense models with selectable controls, live state and numeric readings.
- Add a controller navigation mode for base bindings. Require confirmed suspension and window focus before editing. Preserve mouse and keyboard access.
- Display effective routes, layers and merged output values. Use the stateful routing engine in the draft preview.
- Add light/dark preferences, English/Russian UI strings and an overlay composer with opacity and compact/detailed content.
- Preserve the original legacy fixture, named presets and import behavior. Keep HIDMaestro on Windows and CoreHID/IOKit on macOS.

Source only. The physical vibration request is not a macOS virtual rumble implementation. System-wide hiding on macOS, GameController support, signed HidHide session API support, compilation and hardware acceptance remain open. The Russian translation is partial. The overlay composer previews an approximate screen, not actual fullscreen behavior.
