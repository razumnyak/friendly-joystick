# Changes in 0.7.0

- Add keyboard and mouse sources with explicit session arming and Escape disarm.
- Allow emulation without a physical gamepad when desktop bindings exist.
- Add direct routes to P1/P2 and gamepad routes to P3/P4.
- Add a configurable count of two to four virtual outputs. Rebuild both native bridges.
- Add the universal binding editor, a WASD starting layout and simulated preview.
- Combine gamepad and desktop input without changing existing default mappings.
- Extend Windows feedback to extra gamepad routes and macOS visibility checks to P3/P4.
- Include universal bindings in new named presets. Preserve them during legacy migration.

The implementation uses pointer velocity from screen coordinates. It does not yet implement raw relative mouse input, per-device keyboard selection or desktop input suppression. Native builds, device recognition and hardware checks remain open. See [Universal input](universal-input.md).
