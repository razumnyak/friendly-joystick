# 0.5.0

Includes the 0.3.3 Device Engine work and preserves the advanced binding engine from 0.4.0.

- Conflicting stable IDs remain blocked for the inventory process. Controllers with these IDs require individual session selection.
- IOKit can identify a physical macOS controller when its VID, PID, serial and transport match.
- Windows can read persistent HidHide coverage for the selected interfaces. The temporary list includes verified SDL gamepad interfaces in the same container. The worker checks driver settings during isolation.
- Shutdown neutralizes and closes virtual devices before clearing temporary isolation.
- macOS 15+ uses the CoreHID Swift bridge. macOS 13–14 retains IOKit. Both publish generic HID devices.
- The macOS UI reports Input Monitoring access and the virtual HID entitlement. It can request Input Monitoring on explicit user action.
- The macOS build script packages and signs the Swift library. A separate script submits the signed app for notarization.

Configuration schema and legacy fixtures are unchanged. Rust and native target compilation, driver operation and device recognition are unverified. See [macOS backend](macos.md) and [Device Engine](device-engine.md).
