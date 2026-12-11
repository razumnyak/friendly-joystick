# Architecture 0.8.0

```
Desktop process (same executable on each OS)
  egui/wgpu + tray-icon + settings + input inventory (disabled only)
  native overlay: Win32 GDI / AppKit NSPanel
  preferences, worker supervision, profile draft and preview
            | inherited anonymous pipes, JSON, command IDs
            v
Worker process --worker
  SDL3 discovery and read on main thread -> normalized State
  Optional armed desktop input -> mapped key/button/pointer values
  joy-core: calibration -> reserved hotkeys -> layer selection -> conditions -> conversion -> merge -> mute
  joy-core universal routes -> merge P1/P2 and extra outputs
  two to four complete output states (change-only submission)
            | platform adapter
            +-- Windows: embedded NativeAOT bridge -> HIDMaestro
            +-- macOS: Swift / CoreHID or Objective-C / IOKit -> generic HID reports
```

Core uses no OS, GUI or SDL dependencies. Core's logical coordinate system is signed Y-up; adapters convert to their respective report formats. Mac report layout is 13 bytes: four signed little-endian axes, two unsigned triggers, eleven packed buttons, eight-way hat with neutral 8. A complete report is constructed every tick; no report delta can leave a stale bit on an output. A disappearing physical source is neutral; remaining mapped sources can continue. Config change, selection change and leaving editor use a neutral release gate. A hotkey press switches modes once per edge. Configuration changes are validated before submission and persisted after acknowledgement. Preview computes draft output without mutating the worker.

Platform modules are selected at compile time: `output_windows.rs`/`output_macos.rs`, `overlay_windows.rs`/`overlay_macos.rs`, `instance_windows.rs`/`instance_macos.rs`. Windows reads PnP device ancestry with Configuration Manager APIs; unknown paths are not treated as physical proof. macOS filters its own generic output names and serials, and only new strong-identity devices with nonzero VID are considered while active. SDL path is implementation dependent; not all devices can be identified reliably. The design is deliberately conservative and not full OS-wide device hiding.

The desktop owns windows and tray on its main thread. Worker process owns the output lifecycle. Commands and telemetry use bounded queues. Snapshots share immutable configuration through `Arc<Config>`. The writer sends a `Configuration` frame before the first snapshot for that revision. The reader attaches the configuration to each snapshot before publishing it. `Telemetry` changes the monitor rate without replacing a command acknowledgement. The desktop retains the latest snapshot and fails closed on timeout. The native bridge is unloaded only on process exit. Windows uses a named mutex; macOS uses an advisory exclusive lock with a held file handle. Both use OS user configuration directories.

Windows `build.rs` embeds the pinned bridge; macOS `build.rs` compiles a local Objective-C bridge, links AppKit/Foundation/CoreFoundation/CoreGraphics/IOKit and does not link .NET. App bundling uses the existing binary for both desktop and worker. No fake backend is used if virtual output creation fails.

The advanced module contains optional conditions, conversion parameters and hold layers. Named presets store routing and calibration in the existing configuration. Both desktop preview and worker use `advanced::Router` and `universal::combine`. The output adapters receive the same report type. See [advanced bindings](advanced-bindings.md).

The universal module adds direct desktop routes and P3/P4 gamepad routes. Native adapters take a fixed output count at worker start. The desktop input adapter polls mapped controls only after explicit arming. No key sequence is stored. See [Universal input](universal-input.md).

The worker uses `performance::Pacer` to schedule polls and skip missed deadlines. `IdleRate` selects the rate. A bounded `Window` measures processing and intervals. Native output adapters return the count of changed reports submitted. See [performance](performance.md).
