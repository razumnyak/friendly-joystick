# Acceptance checklist (0.2.0–0.9.4, pending)

Source delivery checks are not runtime tests. No Rust/Cargo/.NET toolchain, Windows host, driver or physical controller was available here. All checks below are pending until run in the relevant environment.

## Build and automated tests

- [ ] Resolve dependencies and commit a valid Cargo.lock.
- [ ] `cargo test --locked -p joy-core` (21 tests: mode isolation, split, disconnect, remap, duplicate rejection, neutral state, hotkey, mute, normalization, JSON, merge, secondary, analog translation, release, legacy import).
- [ ] `cargo test --locked --workspace --target x86_64-pc-windows-msvc` (also tests selection uniqueness and IPC serialization).
- [ ] `cargo fmt --all` and `cargo clippy --workspace --all-targets` reviewed.
- [ ] Publish NativeAOT SDK bridge and build embedded release EXE. `--check-bridge` verifies all five ABI exports without requiring a driver.
- [ ] `scripts/smoke-ipc.ps1` confirms Mode acknowledgement while inactive and graceful Shutdown.
- [ ] Run EXE on clean Windows 11 x64 with separately installed driver; confirm no adjacent bridge DLL is needed. Inspect temporary extraction, exact-byte verification and cleanup.

## Device and routing

- [ ] Xbox USB and Bluetooth: all standard buttons, axes and extrema, triggers, D-pad, stick clicks; test Guide availability.
- [ ] DualSense USB and Bluetooth: positional mapping, axes, triggers and D-pad.
- [ ] Enable creates two separate system-visible Xbox controllers; Disable and Exit remove only this instance's targets.
- [ ] P1/P2 route only to their target; Dual duplicates; Split right stick maps to P2 left stick. No stray virtual input.
- [ ] Remap every input, unbind and restore; Split never duplicates one source to both players. Change one profile and verify the others unchanged.
- [ ] Secondary selection excludes Primary, can be None, and routes only assigned controls. Test simultaneous independent inputs and documented merge rules.
- [ ] Test multiple Quick Mute buttons (OR), both players, hotkey consumption and non-conflicting hotkeys. Guide edge fires once and is not triggered by reconnect while held.
- [ ] Test cross-analog mapping, endpoints and release gate after editing.
- [ ] Unplug Primary during movement; virtual devices persist, Primary contribution neutral. If Secondary is mapped, only Secondary continues.
- [ ] Strong-identity reconnect resumes without recreation; weak identity and unknown hardware require disabling and reselecting. Test identical controllers and verify that virtual or stale devices never loop into input.
- [ ] Missing/invalid DLL, missing driver, driver failure, stale telemetry, worker crash, unexpected GUI exit and repeated Enable/Disable: errors are visible and no stale state is reported as live. Confirm physical/virtual devices after forced kill.
- [ ] Verify optional manual physical-device hiding in the target application; do not hide virtual outputs. Test XInput slot availability/order.

## User interface and persistence

- [ ] Tray is present when disabled, reflects all four active modes, and menus provide Primary, Secondary, Settings, Overlay, Enable/Disable, Exit. Close to tray and reopen from tray; verify no stuck suspension if closing while Apply is pending.
- [ ] Overlay is click-through/no-activate, does not take game focus, updates modes and mute, positions/scales in all four corners and hides when disabled. Check 100/150/200% DPI and fullscreen modes.
- [ ] Edit profiles while disabled and enabled; capture by pressing buttons/moving axes; apply/discard/reset/clear/copy; no input leak while editing and no resume until release.
- [ ] Save and reload profiles and preferences; invalid JSON gives warning; malformed legacy import leaves draft unchanged. Verify old Rust schema and legacy `binds.json` migration.
- [ ] Keyboard/mouse focus order, long names, small/large windows, scaling and accessibility labels; gamepad-only navigation not in this milestone; see the 0.6.0 additions.
- [ ] Second GUI instance is rejected; normal Exit releases the mutex.
- [ ] Long-run 1h/24h stability, CPU/RAM/GPU, observed poll rate, real input-to-output latency P50/P95/P99 and size. No measurements are claimed at delivery.

## 0.2.0 additions (pending)

- [ ] Build app bundles on Apple Silicon and Intel; check app/worker launch, native panel, menu-bar lifecycle and config persistence.
- [ ] Obtain necessary virtual HID authorization, create two generic devices, validate report axes/hat/buttons and recognition in the intended input APIs and games.
- [ ] Verify Windows PnP ancestry enrollment and filtering of real/virtual/opaque paths.
- [ ] Verify per-source calibration defaults are lossless, dead zones and gain, inversion, 60–1000 Hz settings, draft preview isolation, full JSON import/export and visual selection.
- [ ] Verify overlay offsets, scale, visibility and focus on both platforms.

## 0.2.1 migration and raw mapping additions (pending compiled validation)

- [ ] `cargo test -p joy-core --test legacy_original`: original binds.json and Python golden vectors, partial/default imports, malformed atomic rejection, raw decoding.
- [ ] Import exact legacy fixture in GUI; verify pending overlay and two inactive raw maps, Apply, restart and check persistence; Discard leaves both prior files unchanged.
- [ ] Verify raw map selection, creation, editing, draft preview/capture, invalid index and changed layout fail-neutral, role isolation and OS scoping.
- [ ] Verify absolute overlay placement, scaling and native update ABI on Windows/macOS, including DPI changes.

## 0.4.0 additions (pending)

- [ ] Run `cargo test -p joy-core --test advanced_binding` and the original legacy fixture tests.
- [ ] Map a button to both stick directions and a trigger. Verify analog thresholds and releases.
- [ ] Configure held combinations and competing layers. Check priority, modifier consumption, role isolation and hotkey conflicts.
- [ ] Check Split destination restrictions in base profiles and layers.
- [ ] Check curve endpoints, default calibration and circular limits.
- [ ] Save, load, replace and delete presets. Check Apply, Discard, reload and export.
- [ ] Import the original binds.json over advanced Dual rules. Check the warning and preservation of other profiles.
- [ ] Check layer status and vibration destinations with the worker active.

## 0.3.3 and 0.5.0 additions (pending)

- [ ] Connect controllers with conflicting stable serials. Disconnect both and reconnect one. Confirm the worker does not reuse the old stable key.
- [ ] On Windows, inspect verified SDL gamepad interfaces in the same container and check persistent HidHide coverage. Confirm changes to the allow-list or active flag end temporary isolation.
- [ ] Build on macOS 15+ Apple Silicon and Intel with the Swift library. Confirm two CoreHID outputs and neutral reports on shutdown. Confirm the IOKit adapter loads on macOS 13–14.
- [ ] Check Input Monitoring and entitlement diagnostics. Deny creation and confirm the interface shows the error without silent fallback. Validate a stalled output operation ends the worker.
- [ ] Check actual visibility in SDL, IOKit and GameController independently. Do not mark GameController compatibility if the framework filters virtual devices.
- [ ] Sign with an approved Developer ID and entitlements. Run notarization and verify the stapled app.

## Universal input (0.7.0)

- [ ] Start with no physical gamepads and configured keyboard bindings.
- [ ] Verify explicit arm, release gate, Escape, editing and mode change disarm.
- [ ] Verify stationary pointer neutral and pointer velocity on both platforms.
- [ ] Verify opposing key cancellation, mute and combined gamepad/desktop routing.
- [ ] Create and inspect two, three and four output slots. Verify failure cleanup.
- [ ] Verify legacy configuration, named preset and universal JSON migration.

## Performance (0.8.0)

- [ ] Verify fixed and adaptive rates, including held controls, hotkeys and release gates.
- [ ] Verify desktop input retains the configured rate while armed.
- [ ] Verify configuration frames precede snapshots and monitor commands do not replace acknowledgements.
- [ ] Verify hidden/minimized windows do not render the editor and still process tray actions.
- [ ] Compare CPU, GPU, RAM, report rate and worker timing with 0.7.0 on both platforms.
- [ ] Compare `build-size.json` for `release` and `release-small`.

## Release preparation (0.9.0)

- [ ] Run `scripts/smoke-release.py` against both native executables. Check the legacy source bytes and rejection of existing output paths.
- [ ] Verify diagnostics on hosts with a present and absent driver, missing permissions, and a missing or invalid bridge. Confirm that no virtual devices appear.
- [ ] Save valid settings over existing valid files. Verify the `.previous` bytes and recovery after an interrupted save. Invalid current files must reject replacement (0.9.2).
- [ ] Build and package the Windows ZIP and the macOS DMG on both supported architectures. Verify the SHA-256 files and open the packages on clean machines.
- [ ] Complete distribution signing and Apple notarization with approved credentials.
- [ ] Record results of the earlier open checkpoints before declaring a stable release.

## UI/UX (0.6.0)

- [ ] Verify all 21 visual controls on Xbox and DualSense, independent draft and submitted reports, pause acknowledgement and release barrier.
- [ ] Verify focused controller navigation, keyboard and mouse paths, both themes, localization and overlay opacity/content. Record gaps in advanced controller navigation and translation.

## Release hardening (0.9.1)

- [ ] Verify Windows Raw relative mouse mode at screen edges, with cursor locking, across mouse polling rates and after re-arm. Verify disarm on failure and no absolute motion.
- [ ] Verify Cursor compatibility with old configs, Raw relative rejection for mapped axes on macOS and named preset roundtrip.
- [ ] Simulate CoreHID submit timeout on a development host. Verify worker exit without another dispatch, no stale acknowledged state and removal of outputs.
- [ ] Verify fatal events take priority over a queued snapshot; no stale config is saved.
- [ ] Verify package scripts reject stale binaries and version report overwrite.
- [ ] Sign and notarize a distribution DMG on each supported architecture. Verify checksums and stapling.
- [ ] Complete the [manual guide](manual-acceptance.ru.md) and record evidence with the [report template](acceptance-report.md).

## Recovery and IPC (0.9.2)

- [ ] R01–R02: compare file hashes after a rejected save over invalid installed settings.
- [ ] R03: validate recovery output and verify that installed files and existing destinations remain unchanged.
- [ ] R04: check invalid and incomplete commands on both native hosts.
- [ ] R05: run core, storage and IPC tests and the offline smoke checks on Linux.
- [ ] Check translated application status messages in Russian and English. Technical diagnostics remain untranslated.

## Interface and navigation (0.9.3)

- [ ] N01: verify mode switching, focus traversal, buttons, sliders and menus on both controller layouts.
- [ ] N02: verify advanced settings, raw maps, universal input and draft apply/discard using the new mode. Record text-entry exceptions.
- [ ] N03: verify neutral virtual reports throughout navigation and the release barrier after exit.
- [ ] N04: verify focus loss, capture, pending commands, disconnection, identity changes and stale snapshots. Check chord rejection.
- [ ] N05: check Russian and English dynamic labels, language switching, overlay and tray. Check stored source values and user names.
- [ ] N06: run `python3 scripts/check-ui-strings.py` and the Rust tests. Record results separately from native GUI tests.

## Native output diagnostics (0.9.4)

- [ ] P01: check both bridge aliases without an external extraction directory.
- [ ] P02: probe neutral outputs for each supported count. Verify removal in an external monitor.
- [ ] P03: check independent macOS visibility masks, open failures and both backends.
- [ ] P04: reject invalid requests, existing destinations and concurrent GUI use. Verify failure cleanup.
- [ ] P05: verify stale snapshots are rejected after a GUI stall.

## Platform compatibility (0.9.5)

- [ ] V01: verify macOS relative events, release, permission loss, disarm and non-suppression.
- [ ] V02: verify the custom CoreHID feedback round trip, slot isolation and expiry for two to four outputs.
- [ ] V03: record GameController observation separately from actual input compatibility.
- [ ] V04: run the feedback store and universal configuration tests on native hosts.
- [ ] V05: review the release record gate and evidence before marking acceptance.
