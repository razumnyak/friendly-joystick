# Portable Joy 0.9.5

Portable Joy routes physical gamepads, keyboard and mouse to two to four independent virtual gamepads that other applications can use. It uses Rust 2024, egui/eframe, wgpu and SDL3. Windows is the first target. macOS support is experimental. This archive contains source code. It does not contain a tested executable.

## Build

### Windows x64

Install Rust stable with the MSVC target, Visual Studio Build Tools (C++ workload), CMake and the .NET 10 SDK. The Windows output adapter uses HIDMaestro 2.3.0 through a small NativeAOT C ABI bridge.

Install the compatible HIDMaestro driver separately. Follow the [official setup instructions](https://hidmaestro.org/docs/reference/driver-install-and-signing/). Portable Joy does not install drivers, modify certificates or request elevated privileges automatically.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-windows.ps1
# Optional size-oriented profile, build only:
powershell -ExecutionPolicy Bypass -File scripts/build-windows.ps1 -Small -SkipChecks
```

The build produces `dist/portable_joy.exe`, SDK notices and README. The EXE contains the bridge and extracts it into a private temporary directory for the worker. The system driver remains a separate requirement.

To use an official SDK that you downloaded separately, pass `-HidMaestroSdk C:\path\HIDMaestro.Core.dll`. The script checks the pinned hash and notices. If the dependency lockfile is absent, the script generates it. Commit the generated lockfile for repeatable builds.

### macOS (experimental)

Install Xcode or its Command Line Tools with the macOS 15 SDK or newer, Rust stable and CMake. Build on the target host architecture (Apple Silicon or Intel). The app targets macOS 13 or later.

```sh
bash scripts/build-macos.sh
# or bash scripts/build-macos.sh --small
open 'dist/Portable Joy.app'
```

The script produces `dist/Portable Joy.app` and `dist/portable-joy-macos-<arch>.zip`. macOS does not use .NET or the Windows driver. On macOS 15 or later, the worker uses CoreHID through a bundled Swift library. On macOS 13 and 14, the Objective-C bridge resolves the IOKit IOHIDUserDevice APIs at runtime. Both backends request two to four generic HID gamepads. They do not emulate Xbox hardware. The Objective-C bridge also provides the AppKit overlay.

Virtual-device availability, authorization and visibility in SDL and other applications remain unverified. Apple GameController can ignore virtual HID devices. You can monitor physical devices and edit profiles if virtual-device creation fails. Open **Devices & isolation** to check Input Monitoring and the virtual HID entitlement. Request Input Monitoring only if needed. See [macOS development notes](docs/macos.md) for authorization, signing and notarization.

Do not disable system protections or run the GUI as root to make virtual-device creation work.

## Operation

1. Choose an Xbox or DualSense controller as Primary. You can choose a different controller as Secondary.
2. Select **Enable**. If either selected controller has a session-only identity, select the controller again in the worker, then select **Enable**. The worker attempts to create the configured number of virtual devices (two by default). The interface shows actual output state after the worker acknowledges creation.
3. Choose P1, P2, Dual or Split. Press the configured Cycle button to advance one mode. Guide is the default. If the OS does not expose Guide, choose another button.
4. Open **Edit bindings**. Editing suspends virtual output while the worker is active. Select a role and mode. Choose P1/P2 target controls in the table. Use **Find by input** to capture a new press or movement after the control returns to neutral. You can also click a controller element. The stick center selects the stick button. The area around it selects the nearest axis. The same rows support ordinary keyboard and mouse navigation.
5. Select **Apply & save** to commit a valid draft. Select **Discard** to restore the acknowledged configuration. **Back** resumes output after held controls return to neutral. The draft preview uses the latest physical state. It sends no reports to the driver.
6. Close the main window to keep the tray or menu bar item. Select **Disable** to stop the worker and remove its outputs. Select **Exit** to close the application. If the worker is still in device selection, select **Cancel session** to close it.

The optional overlay does not activate its window. You can choose a compact or detailed layout, set opacity, corner, scale and offsets. The editor previews the layout. The native overlay uses the acknowledged mode and measured polling rate.

## Keyboard and mouse

Open Edit bindings, choose a mode and open Keyboard, mouse & extra outputs. You can assign keyboard keys, mouse buttons, pointer motion and extra gamepad routes. Choose two to four virtual controllers with emulation disabled. For an empty profile, Add WASD + mouse layout creates a starting layout. You can also import `examples/universal-config.json`.

To use desktop input without gamepads, select None for both physical roles. Enable output, then select Arm keyboard / mouse. Release mapped keys and buttons before input starts. Escape, the disarm action, changing mode, applying settings or entering the editor stops desktop input. The worker does not arm desktop input automatically. Desktop input remains visible to other applications.

Cursor mode uses screen-coordinate velocity. Cursor locking, screen edges and acceleration can affect its response. On Windows, select Raw relative in the universal editor to use relative mouse counts instead. The receiver registers only while desktop input is armed and a mouse axis is mapped. It ignores absolute motion. If sampling fails or overflows, the worker disarms desktop input. The cursor remains available to other applications. On macOS, select Relative events to use Core Graphics pointer deltas. This mode is not hardware raw input. It listens only while armed and does not suppress other applications. The editor has a simulated preview that does not poll system keys. See [Universal input](docs/universal-input.md) for platform details, output limits and the current routing rules.

## Interface

The controller drawings use the connected device's vendor to choose an Xbox or DualSense layout. Select a control on the drawing or use the control list. The editor shows the selected control and its destination. The routing view reports the active layer, target and merged output value. A merged value may also include another source. The live view uses worker snapshots. The draft preview uses its own instance of the same stateful routing engine.

Open Edit bindings and enable Controller navigation to edit base bindings with Primary. Use the D-pad to select a control or preview a target. LB and RB change mode. X selects a player and Y selects an input role. A commits the target to the draft. B cancels the choice. Start applies a valid draft. Back closes the editor only if no unsaved edits remain. The editor waits for the worker to acknowledge suspension. Press R3 to switch to Settings navigation. Use LB/Y or RB/X to move focus, the D-pad to adjust a focused control, A to activate it and B to cancel a menu. Press R3 again to return to Binding navigation. The editor stops controller navigation on focus loss, capture, pending commands or an identity change. It waits for all buttons to be released before rearming. Use the keyboard to enter text. Mouse and keyboard remain available.

Appearance stores the light or dark theme and English or Russian language in `preferences.json`. Russian translations cover UI labels, input sources, performance counters and common status messages. Technical SDK and OS errors, device names, identifiers and some diagnostic strings retain their source text.

See [interface guide](docs/ui-ux.md) for the overlay editor and interaction rules.

## Bindings and configuration

Each of the four modes has independent Primary and Secondary profiles. Each profile covers 21 standard controls: four stick axes, two triggers and 15 buttons. P1 and P2 restrict the destination. Dual permits up to two destinations for each source. Split permits one destination on either virtual player. Unbound controls send no input. The default Split profile maps the right stick to the P2 left stick.

The editor supports all combinations of buttons, stick axes and triggers. Open Binding conditions to set direction, threshold, release margin, output strength or required buttons. The release margin defaults to zero. A nonzero margin sets a lower release threshold for analog-to-button bindings. A hold layer can replace a complete profile while its modifier buttons are held. See [advanced bindings](docs/advanced-bindings.md). If several inputs target the same stick, the largest absolute value wins. If their magnitudes match, the first input wins. Triggers use the largest value. Buttons use OR. Secondary profiles are empty by default.

Quick Mute in Dual uses Primary hotkeys. It neutralizes the selected output after the engine merges both sources. The engine always consumes the Cycle button. You can disable consumption of Quick Mute buttons. The legacy importer disables it to preserve the behavior of the original non-muted player. To forward the Cycle button, reassign or disable the Cycle hotkey.

You can reset, clear and copy compatible profiles with their conditions and layers. New named presets store all eight profiles, both calibration settings and universal bindings. Older presets keep the current universal settings. Save, load, replace or delete a preset in the draft. Apply & save commits the draft. You can import or export the complete configuration, import legacy Dual bindings and preview the result. The editor rejects a copy to an incompatible mode. It does not drop mappings silently. Export requires a new file path. It never overwrites an existing file.

Legacy `binds.json` migration includes Dual P1/P2 bindings, mute behavior, overlay enable, position and scale, and raw physical mappings. It clears conditions and layers from Primary Dual with a warning when present. It preserves other modes and named presets. See the [migration guide](docs/legacy-import.md). The original fixture is `examples/legacy-binds.json`. The file `examples/legacy-expected-config.json` contains independently constructed expected output. It does not contain a compiled Rust result.

Raw maps remain inactive until you assign one to a connected device. Open Edit bindings, then Physical mapping (legacy / SDL3). Inspect the live raw axes and buttons. Choose an imported map or create a new one. Adjust indices, trigger range and Y direction. Preview the result before you apply the map. A raw assignment records the device key, operating system, connection class and layout counts. A change to the matched identity, connection class or counts blocks that input until you reassign the map or select standard SDL3. Earlier assignments without a connection class need confirmation. These checks cannot prove that the physical button order matches.

Each input role has its own calibration. You can set radial stick dead zones, per-stick gain, axis inversion and separate trigger dead zones. The default settings preserve the input: zero dead zone, 100% gain and no inversion. Each stick and trigger has a response curve. An optional circular limit caps the stick magnitude at 1. Calibration applies before routing in every profile of that role. Choose a polling rate of 60/125/250/500/1000 Hz. The interface reports the measured rate and routing time.

The application stores configuration files atomically in the user's profile:

- Windows: `%LOCALAPPDATA%\PortableJoy\config.json`, `preferences.json`.
- macOS: `~/Library/Application Support/PortableJoy/config.json`, `preferences.json`.

The application retains schema version 1 and reads earlier configurations. Missing new fields use defaults, except that older raw assignments require a connection class before use. Older releases with strict validation may reject new fields. The application saves only device keys that it considers stable. Import and export require user action. The application does not sync settings in the background.

## Device handling and limits

If a physical controller disconnects, its contribution becomes neutral. The virtual devices remain created until Disable, Exit or output failure. Known unique serial identities can reconnect automatically. A controller known only by its Windows interface path needs confirmation after disconnect. The engine waits for held controls to return to neutral before routing the reconnected source.

Controllers with duplicate or opaque identities receive distinct SDL session keys. Select the controller in the worker before enabling output. These keys do not persist across processes or reconnects. If a strong identity collides, the inventory blocks automatic reuse of that identity for the rest of the process. A matching MAC-like serial from Sony or Microsoft can match across product IDs. This does not guarantee that all USB and Bluetooth representations share an identifier. Windows also inspects PnP ancestry for newly connected devices. A Windows interface path identifies an interface and does not necessarily identify the same physical unit after a port change. When Windows reports a physical Container ID, the engine rejects two roles that share that container. The Container ID does not replace existing selection keys.

The inventory excludes known virtual devices. It quarantines newly appearing devices when their origin or identity does not meet its enrollment rules. The inventory checks deferred devices again every two seconds. Known virtual devices remain excluded. It may not identify all third-party virtual devices or all HIDMaestro representations. On macOS, IOKit can verify new devices by exact VID, PID, serial and physical transport. New unverified devices can require Disable and Enable before selection. Hardware checks are necessary before relying on these rules.

Input filtering does not hide physical controllers from other applications. In **Devices & isolation**, Windows users can read the HidHide service state, active flag, allow-list mode and executable access. They can copy the executable path, PnP device ID or Container ID. Select **Check persistent hiding for selected controllers** to check which verified interfaces appear in the persistent blacklist. If a query fails, the interface reports the error.

To request temporary hiding, configure HidHide in its own client. Enable hiding and add this executable to the normal allow-list. Enable virtual output in Portable Joy. Select **Hide selected interfaces for this session**. The worker requests hiding for verified physical HID interfaces only. The installed driver must support the session blacklist API. Older drivers can reject the request. The worker releases its entries on selection change, disconnect, Disable or Exit. It also checks the driver flags and application access every two seconds. If they change, it ends the hiding session. The request includes other verified SDL gamepad interfaces in the same physical container. Select **Release session hiding** to release the entries early. The application does not write the persistent blacklist, change the allow-list, enable global hiding or elevate privileges. Other interfaces and already open device handles may remain visible. This feature requires Windows validation. macOS does not yet have system-wide isolation.

Guide availability and Bluetooth capabilities depend on the hardware, OS and SDL. DualSense touchpad gestures, motion, adaptive triggers, HD haptics and LED forwarding are outside the standard 21-control scope. Basic Windows virtual rumble is experimental and defaults to off. On either OS, the device panel can request a 200 ms physical rumble pulse while emulation is disabled. SDL3 must report vibration support. On macOS 15 and later, CoreHID accepts an optional Portable Joy feedback report from compatible clients. Standard game rumble and IOKit feedback remain open.

The worker exchanges JSON commands and snapshots through inherited anonymous pipes with bounded queues. It sends configuration separately and only when it changes. Each received IPC frame has a 32 MiB limit. An incomplete or invalid command ends the worker. It opens no network listeners. It resets reports on disconnect and selection or configuration changes. It stops on IPC failure and cleans up outputs on ordinary exit. Forced termination cannot guarantee native cleanup. The desktop remains available for diagnosis. The reader timestamps each snapshot on receipt. The desktop rejects snapshots older than two seconds. Normal shutdown reports cleanup errors when the backend exposes a checked close operation.

Windows compilation and driver operation remain unverified in this environment. macOS output authorization and system visibility also remain unverified. This archive does not contain a binary or Cargo.lock.

Development: [architecture](docs/architecture.md), [changes](docs/changes-0.9.5.md), [macOS](docs/macos.md), [acceptance checklist](docs/acceptance.md), [verification status](docs/verification.md).

## Performance

The default input rate is 250 Hz. Choose a fixed rate between 60 and 1000 Hz in the binding editor. Adaptive polling is off by default. If you enable it, the worker limits idle polling to 125 Hz after two seconds without active input or output. It restores the configured rate when it detects activity. Short inputs between idle polls can be missed. Desktop input keeps the configured rate while armed. A paused or prepared worker runs at no more than 125 Hz.

The main window shows the measured rate, routing p95, loop p95/p99, report submission time, interval p95, missed deadlines and reports per second. The measurements cover the worker, not the controller-to-game path. Hidden or minimized windows request background telemetry at 10 Hz. The input engine continues to run independently.

Both build scripts write `dist/build-size.json`. The small profile also optimizes the native bridge for size. Run the routing benchmark without a gamepad:

```sh
cargo run --release -p joy-core --example profile_router
```

See [performance](docs/performance.md) for the timing definitions and measurement procedure. No speedup or binary size has been measured for this version.

## Release packages and diagnostics

After a successful native build, package the executable or app:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
```

```sh
bash scripts/package-macos.sh
```

Windows packaging includes the portable EXE, SDK notices, README and size report. It excludes the system driver. macOS packaging creates a compressed DMG with the signed app and an Applications link. Both scripts write SHA-256 files. A local signature does not mean Apple notarized the package. Run the notarization procedure before distribution. See [Release preparation](docs/release.md).

The executable supports file-based version, diagnostic and migration commands. Use `--version-report <new-report.json>` to check the build without loading the bridge. Use a new report path or destination directory. The version, diagnostic and configuration commands do not start the GUI or create virtual devices.

```powershell
Start-Process -FilePath .\dist\portable_joy.exe -ArgumentList '--diagnostics', 'diagnostics.json' -Wait -PassThru
Start-Process -FilePath .\dist\portable_joy.exe -ArgumentList '--validate-config', 'examples/legacy-binds.json', 'validation.json' -Wait -PassThru
Start-Process -FilePath .\dist\portable_joy.exe -ArgumentList '--migrate-config', 'examples/legacy-binds.json', 'migration' -Wait -PassThru
```

```sh
'dist/Portable Joy.app/Contents/MacOS/portable_joy' --diagnostics diagnostics.json
'dist/Portable Joy.app/Contents/MacOS/portable_joy' --validate-config examples/legacy-binds.json validation.json
'dist/Portable Joy.app/Contents/MacOS/portable_joy' --migrate-config examples/legacy-binds.json migration
```

Diagnostics check the bridge, driver detection or macOS permissions, and the installed configuration. They count detected devices without exporting their names or raw input. The commands create no virtual devices. Review error messages for local paths before sharing the report. Migration writes a separate review directory and preserves the source bytes. It does not replace installed settings.

The GUI keeps `config.json.previous` and `preferences.json.previous` when it replaces settings. Each file retains one previous version. The GUI rejects a save if the existing file fails validation. This preserves the damaged file and its previous copy. File loading and saving have a 16 MiB limit. The GUI reports configuration and preference errors separately. Close Portable Joy before restoring either backup. The configuration and preferences remain separate writes.

Use `--recover-config <config.json.previous> <new-directory>` to prepare a validated recovery copy of a Rust configuration. The command rejects legacy and invalid files. It does not change installed settings. See [recovery steps](docs/release.md#configuration-review-and-recovery).

On Linux, run `cargo test --locked --workspace` after generating a lockfile if needed. This tests the portable core, IPC framing and settings storage. The Linux executable supports offline CLI commands only. Run `python3 scripts/check-ui-strings.py` to check direct translation keys. The core CI workflow also runs `scripts/smoke-release.py` with `--offline-only`.

## Native output probe

Close Portable Joy, including its tray item. Close applications that use controllers before you run this test. The test creates temporary neutral virtual controllers. It does not route physical input, forward vibration or change hiding settings.

Windows:

```powershell
Start-Process -FilePath .\dist\portable_joy.exe -ArgumentList '--probe-output', '2', 'output-probe.json' -Wait -PassThru
```

macOS:

```sh
'dist/Portable Joy.app/Contents/MacOS/portable_joy' --probe-output 2 output-probe.json
```

Use a new report path for each run. Repeat with 3 and 4 outputs. The report records creation, neutral submission and close results. On macOS it also records independent IOKit and SDL3 observations before, during and after creation. A successful call does not prove that another application receives input. Use the [manual guide](docs/manual-acceptance.ru.md) for removal, compatibility and other checks.

## Development checkpoints

Use `python3 scripts/release-readiness.py --require-ready` to list open release records. It does not validate hardware evidence. See [roadmaps](roadmaps/README.md) for version checkpoints and [Device Engine](docs/device-engine.md) for identity, reconnection, optional vibration and isolation. Rebuild the HIDMaestro bridge for ABI 3 and the CoreHID bridge for ABI 3. Do not reuse older bridge binaries. Configuration and legacy import support remain in place. The [0.3.4 checkpoint](roadmaps/0.3.4.md) records further Device Engine work. The [0.4.1 checkpoint](roadmaps/0.4.1.md) tracks hysteresis. The [0.5.1 checkpoint](roadmaps/0.5.1.md) tracks macOS visibility. The [0.6.0 checkpoint](roadmaps/0.6.0.md) tracks the interface. The [0.7.0 checkpoint](roadmaps/0.7.0.md) tracks universal input. The [0.8.0 checkpoint](roadmaps/0.8.0.md) tracks performance. The [0.9.0 checkpoint](roadmaps/0.9.0.md) tracks release preparation. The [0.9.1 checkpoint](roadmaps/0.9.1.md) tracks release hardening. The [0.9.2 checkpoint](roadmaps/0.9.2.md) tracks recovery and IPC checks. The [0.9.3 checkpoint](roadmaps/0.9.3.md) tracks navigation and translation. The [0.9.4 checkpoint](roadmaps/0.9.4.md) tracks native output probes and shutdown. The [0.9.5 checkpoint](roadmaps/0.9.5.md) tracks platform compatibility and release readiness. Acceptance checks remain open.

Follow [AGENTS.md](AGENTS.md) when changing the code or documentation. For native acceptance, use the [manual guide (RU)](docs/manual-acceptance.ru.md), [report template](docs/acceptance-report.md) and [STE80 reference (RU)](docs/ste80.ru.md). Use STE80 for prose. Write short sentences in plain language and keep technical facts, commands and uncertainty unchanged.
