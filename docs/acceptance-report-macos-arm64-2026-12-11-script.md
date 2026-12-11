# Acceptance report for macOS arm64, 2026-12-11

- Build version / commit / SHA-256: Portable Joy 0.9.5. This source archive has no Git metadata. ZIP SHA-256 is `67b82332af8430322c01326d8a807902c28f5f763eece67e752f5f18400c27f4`.
- OS / version / architecture: macOS 15.3.1 (24D70), arm64.
- Rust / .NET or Xcode / driver versions: Rust 1.99.1, Swift 6.1.2, Command Line Tools with macOS SDK 15.5.
- Physical devices (model, transport, polling rate): No physical-device tests in this run.
- Date / tester: 2026-12-11, Codex.
- Artifact location: `dist/Portable Joy.app` and `dist/portable-joy-macos-arm64.zip`.

Use Pass, Fail, Blocked or Open. Record separate rows for different operating systems, devices and transports. Link each row to the acceptance checklist or roadmap item. Keep all criteria open until you record the result.

| Case / checkpoint | Expected | Actual | Status | Evidence / issue |
|---|---|---|---|---|
| [Build, macOS arm64](acceptance.md#build-and-automated-tests) | Build Rust, SDL3 and both macOS bridges with the project script. | The corrected script built an app and ZIP from a clean Cargo target directory. A second run built the final sources. The executable specifies macOS 13.0. | Pass | `scripts/build-macos.sh`, `dist/build-size.json` |
| Workspace tests, macOS arm64 | Pass the Rust suite with the lockfile. | 85 tests passed. The doctest runner found zero doctests. | Pass | `cargo test --locked --workspace` |
| Workspace quality checks | Pass format and strict Clippy checks. | Formatting passes. Strict Clippy still reports eight arguments in `joy_core::performance::Window::record`. | Fail | `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` |
| Native smoke, macOS arm64 | Load the bridge, validate CLI and check inactive worker IPC. | The full smoke script passed. It tested migration, recovery, invalid requests and shutdown. It created no virtual outputs. | Pass | `python3 scripts/smoke-release.py` on the local audit bundle |
| Windows build and native checks | Build with MSVC and the HIDMaestro bridge and run Windows acceptance. | No Windows host, MSVC target or .NET toolchain was available in this run. | Blocked | Windows build and driver checks remain open. |
| D01 | | | Open | |
| D02 | | | Open | |
| D03 | | | Open | |
| D04 | | | Open | |
| D05 | | | Open | |
| D06 | | | Open | |
| D07 | | | Open | |
| D08 | | | Open | |
| B01 | | | Open | |
| B02 | | | Open | |
| B03 | | | Open | |
| macOS / each API | Exercise output and input on target hosts. | Diagnostics loaded CoreHID. Input Monitoring was denied and the virtual HID entitlement was absent. This run did not exercise virtual outputs. | Blocked | `--diagnostics` on the local bundle |
| U01 | | | Open | |
| U02 | | | Open | |
| U03 | | | Open | |
| U04 | | | Open | |
| Universal input | | | Open | |
| Performance | | | Open | |
| Failure and recovery | | | Open | |
| R01 | | | Open | |
| R02 | | | Open | |
| R03 | | | Open | |
| R04 | | | Open | |
| R05 | | | Open | |
| N01 | | | Open | |
| N02 | | | Open | |
| N03 | | | Open | |
| N04 | | | Open | |
| N05 | | | Open | |
| [N06](acceptance.md) | Rust tests and direct translation-key check pass. | 85 Rust tests passed. The key check covered all direct calls and found 314 keys. | Pass | `cargo test --locked --workspace`, `python3 scripts/check-ui-strings.py` |
| P01 | | | Open | |
| P02 | | | Open | |
| P03 | | | Open | |
| P04 | | | Open | |
| P05 | | | Open | |
| V01 | | | Open | |
| V02 | | | Open | |
| V03 | | | Open | |
| V04, macOS | Run the feedback store and universal configuration tests. | Swift feedback store checks passed. All 11 Rust universal input tests passed. | Pass | `target/release-audit/feedback-store-tests`, `tests.log` |
| V05 | Review the release gate and evidence. | The gate returned 1. `Cargo.lock` exists. The workspace is at 0.9.5 and 201 checklist items remain open. | Open | `target/release-audit/readiness.json` |
| Packaging, macOS arm64 | Build and verify a local test bundle. | The app from the project script passed strict signature verification with an ad-hoc signature. The ZIP and SHA-256 are in the audit directory. | Pass | `codesign --verify --deep --strict`, `portable-joy-macos-arm64.zip.sha256` |
| Distribution signing and notarization | Verify the distribution signature and Apple notarization. | A Developer ID signature and notarization were not tested. | Open | Local ad-hoc signature only. |

## Follow-up launch check

- Build: Portable Joy 0.9.5, macOS arm64. Executable UUID: `EC154FA7-9919-3FF8-B4DC-35B07FADA55E`.
- **Pass, application launch.** The owner confirmed that the rebuilt app opened on macOS 15.3.1 after the SDL initialization change.
- **Blocked, Bluetooth controller acceptance.** No Bluetooth controller was available for this check. Input routing, reconnect and rumble remain open.

## Release decision

- Open or blocked required criteria: Windows native build, physical device tests, GUI acceptance, platform compatibility and distribution.
- Regressions and issue links: Strict Clippy is open. See the quality check row.
- Scope changes approved by the owner: None recorded.
- Decision: not accepted
