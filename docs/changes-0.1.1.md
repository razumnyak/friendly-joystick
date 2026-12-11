# Changes from 0.1.0

- Added persistent tray, dynamic generated mode icons, native overlay with corner/scale, and single-instance protection.
- Worker now starts on Enable and terminates on Disable. Disabled desktop continues SDL inventory. Added watchdog and restart path.
- Added Primary/Secondary selection with independent remapping profiles, explicit no-secondary state and conservative reconnect identity handling.
- Expanded binding editor with per-mode/source controls, clear/reset/copy, input capture, pause/resume with neutral release, multi-button Quick Mute and explicit legacy JSON import.
- Added cross-analog conversion, full report rebuild, observed polling frequency and core-only routing timing.
- Added embedded NativeAOT bridge build path and driver-free bridge/IPC smoke checks. No retired virtual bus dependency.
- Added core tests, protocol/device-selection tests, default configuration example and updated hardware acceptance checklist.

Decisions needing Windows validation: HIDMaestro 2.3.0 baseline, conservative identity filtering, parent/child pipe protocol, embedded bridge extraction, native overlay behavior and actual Xbox/DualSense compatibility. Secondary defaults unbound; missing Primary does not suppress an explicitly mapped Secondary. Keyboard/mouse settings; no controller-only navigation. No automatic driver install or device hiding. The older raw controller mappings are replaced by SDL's standard mapping rather than imported.
