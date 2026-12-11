# Changes in 0.8.0

- Add opt-in idle polling and a deadline pacer.
- Add bounded worker timing metrics and count changed virtual reports.
- Send configuration only when its shared revision changes. Buffer pipe writes.
- Reduce hidden-window telemetry to 10 Hz and skip hidden preview work.
- Reuse raw HID and desktop input buffers. Avoid allocation when matching MAC-like serials.
- Skip feedback reads when rumble is disabled. Skip routing while no outputs exist.
- Apply size optimization to both native build paths and report artifact sizes.
- Add a standalone routing benchmark and regression tests for pacing and configuration frames.

Windows and macOS continue to use the existing backend ABIs. Legacy imports, routing modes, presets and the default active rate remain unchanged. No native build, benchmark or hardware measurement ran in this environment. See [performance](performance.md).
