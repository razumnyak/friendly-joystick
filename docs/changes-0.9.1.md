# Changes in 0.9.1

- Windows has an opt-in Raw relative mouse mode. It sums relative mouse packets per worker tick. It ignores absolute motion and disarms on a read error or overflow. Cursor mode remains the default. macOS rejects Raw relative when a mouse axis is mapped.
- A CoreHID report timeout marks the output unusable. The worker exits without another asynchronous report or close call. Ordinary close attempts neutral reports for all owned pads even if one fails.
- The desktop handles a fatal event or closed worker stream before applying queued telemetry. It does not persist an acknowledgement from a terminated worker.
- Package scripts check the executable version and target. `--version-report` writes metadata without starting the GUI, SDL or the output adapter. The release smoke script checks version and overwrite rejection.
- `scripts/notarize-dmg.sh` signs and submits a separate distribution image. It validates the stapled app first and preserves the local DMG.
- The Russian manual acceptance guide groups the open checks by version. The evidence template and STE80 reference accompany it.

The original configuration fixture and historical roadmaps are unchanged. The default serialized universal configuration has no new field. A Raw relative configuration adds `mouse_motion: "RawRelative"`. Older versions that reject unknown fields cannot import that option.

Native compilation and device acceptance remain open. Generic HID rumble, system-wide macOS isolation and GameController compatibility are not implemented or established. Full controller navigation and localization remain open. Do not label this version stable.
