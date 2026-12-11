# 0.2.0 development changes

- Common Windows/macOS desktop and worker modules, platform dispatch for outputs, overlay and single-instance locking.
- Experimental macOS generic HID descriptor, native C ABI bridge, report serialization, AppKit overlay, app bundle, local signing and CI build jobs.
- Windows PnP origin checks improve filtering and allow strong-identity newly attached devices with recognized physical ancestry.
- Per-role calibration and adjustable polling rates; optional fields preserve 0.1.x profile compatibility.
- Visual selection of controls, live draft routing preview, import/export full profile JSON, compatible profile copying and hotkey-reservation feedback.
- Overlay offsets and scale persisted, corner anchored and clamped to visible screen.
- Neutral-release gate after configuration and device changes; latch resets when Primary reconnects.
- Windows build-only switch, output availability and SDL listing commands.

No old virtual driver dependency is reintroduced. No automatic driver installation or privilege escalation. No game-specific behavior. No executable or platform validation claimed.
