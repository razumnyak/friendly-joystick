# Legacy binds.json migration

Source: original archive `joystick-6c0c5f6.zip`, commit `6c0c5f66b71fa2bcbb61876d63827d9190ff7b6a`. The shipped fixture `examples/legacy-binds.json` is byte-identical to its `joystick/binds.json` (SHA-256 `e1e9ff87df76b9fb25da9331b5ad801854c358d7fec964eb645c36dfc272bf0c`). The original reference functions are `main.py::filter_for_gp2`, the Dual block of `loop`, `src/devices/config.py`, `src/devices/pygame_common.py` and the Xbox/DualSense mapping factories.

| Field | Import behavior for original fixture |
|---|---|
| gp2_movement | true: LX/LY copied to P2 |
| gp2_right_stick | true: RX/RY copied to P2, not remapped to LX/LY |
| gp2_triggers | empty: neither trigger forwarded to P2 |
| gp2_buttons | B and START only, plus unconditional D-pad as in original |
| dual_quick_mute_p1 | RB neutralizes P1 |
| dual_quick_mute_p2 | LB neutralizes P2 |
| overlay | enabled, automatic top-right placement, 100% scale |
| pygame_maps | both Xbox One and DualSense raw index maps retained, initially inactive |

The original Dual P1 path was identity routing. Import replaces the Primary Dual profile with full identity P1 and the filtered P2 list. Other modes, Secondary profiles, calibration and the existing cycle button are preserved. D-pad is always included regardless of gp2_movement, as in the original Python implementation. Muting neutralizes the designated player only; imported Quick Mute buttons are not consumed on the other output when bound. Guide remains reserved for the cycle hotkey in the new application unless reassigned/disabled; unlike the original it is not forwarded while reserved. The fourth mode remains present; import does not restore the old three-mode cycle or force a mode change. Existing output backends and disconnect safety are retained.

## GUI import

1. Open Edit bindings; if emulation is on, the worker suspends its output.
2. Enter the path to the original file in Import legacy binds.json and click Import. The editor selects the Primary Dual profile and shows warnings and pending overlay settings.
3. Review, then Apply & save. Nothing is written by Import alone; Discard edits removes the staged changes. If a worker is running, persistence happens after its acknowledgement. Bindings and preferences are two distinct files; disk failures are reported, and the two writes are not a single filesystem transaction.
4. Optionally open Physical mapping (legacy / SDL3), inspect raw input, select a raw map for the selected physical device, adjust indices and trigger range, check neutral and full presses, then Apply & save. Default is SDL3 normalized input, which does not depend on pygame numeric indexes. New raw maps can be created and edited in the same editor. Mapped button/axis indexes use -1 to disable; raw D-pad ORs hat 0 with optional D-pad buttons, matching the original. Signed trigger axes default to -32768…32767; positive range can be chosen when the observed controller requires it. Both roles may share a raw map definition.
5. To return to normalized SDL3, select SDL3 standard and apply. Use the modern Import configuration / Export draft for new-format JSON. Export never overwrites an existing file.

A raw map is assigned to a device key, OS and the observed counts of axes, buttons and hats. New device or OS uses standard SDL mapping. Changed layout counts or an out-of-range index neutralize the affected source with a visible error. Counts cannot establish identical physical ordering: switching transport or driver may require remapping even when counts match. Legacy maps are not automatically assigned. Re-importing a map of the same name replaces its definition and clears its assignment; unrelated existing maps are preserved. Missing raw field defaults are resolved using the original Xbox/DualSense factories. Unsupported extra fields are reported; malformed values or invalid/conflicting hotkeys reject migration without mutating the current draft. Unknown button/trigger names are errors rather than silently ignored. The importer accepts an explicit empty object using legacy defaults and recognizes files containing only overlay or raw maps. UTF-8 BOM is accepted; JSON comments are not.

Overlay scale supports 50–300%. An original nonnegative coordinate pair is retained as an absolute top-left position and clamped to the primary/current main screen's usable work area; a negative coordinate selects automatic top-right. Physical coordinates and DPI are not guaranteed to match the old Qt window or between OSes. Corner/offset changes clear imported absolute placement. Imported scale is rounded to integer percentages. The new overlay is visually different.

## CLI (optional)

```sh
cargo run -p joy-core --example migrate_legacy -- examples/legacy-binds.json migrated-config.json
```

Uses the same Rust migration code; starts from default configuration, creates a new destination (fails if it exists), prints the overlay import and warnings to stderr. It does not write preferences or start drivers. Use GUI migration to apply overlay preferences and retain existing user configuration. `examples/legacy-expected-config.json` is an independently constructed example; not generated by executing Rust.

## Compatibility evidence

The exact original file was extracted from the archive. The Python `filter_for_gp2` function and button constants were executed in isolation with normalized synthetic input states, and the original Quick Mute branch was reproduced to generate eight reference cases. The new mapping was independently modeled in Python and matched all eight reference cases after excluding Guide forwarding (intentional difference). Golden input/output vectors are stored in `crates/joy-core/tests/fixtures/legacy-routing-golden.json`; Rust integration tests use both fixtures and cover map parsing, defaults, invalid input atomicity and raw decoding. These Rust tests have not been executed because Cargo/Rust is unavailable in the development environment. SDL3 raw joystick calls use the SDL3 C ABI; compilation and hardware validation on Windows/macOS remain pending. The migration is not claimed to have been executed in a compiled app.

## Offline review directory (0.9.0)

Use `--migrate-config <source> <new-directory>` on the built executable. It accepts the current Rust schema and recognized legacy JSON. It rejects an empty object because the format is ambiguous. The explicit GUI legacy import still accepts that object. The command saves the original bytes, normalized configuration and migration report. For legacy input, it also saves partial overlay preferences. It starts from defaults and does not merge with installed profiles. Use the GUI legacy import to merge with existing profiles. See [Release preparation](release.md).
