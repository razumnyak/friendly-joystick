# Acceptance report for macOS arm64, 2026-12-11

- Build version / commit / SHA-256: Portable Joy 0.9.5. This source archive has no Git metadata. ZIP SHA-256 is `db662c4affb5b2d46fbdd2e966471e835e6095790e45605cc74218327e891e1f`.
- OS / version / architecture: macOS 15.3.1 (24D70), arm64.
- Rust / .NET or Xcode / driver versions: Rust 1.99.1, Swift 6.1.2, Command Line Tools with macOS SDK 15.5.
- Physical devices (model, transport, polling rate): No physical-device tests in this run.
- Date / tester: 2026-12-11, Codex.
- Artifact location: Local audit files in `target/release-audit/`.

Use Pass, Fail, Blocked or Open. Record separate rows for different operating systems, devices and transports. Link each row to the acceptance checklist or roadmap item. Keep all criteria open until you record the result.

| Case / checkpoint | Expected | Actual | Status | Evidence / issue |
|---|---|---|---|---|
| [Build, macOS arm64](acceptance.md#build-and-automated-tests) | Compile and link Rust, SDL3 and both macOS bridges. | The standard release Cargo build failed to link `___isPlatformVersionAtLeast`, including with the macOS 13.0 deployment target. A build with `-C default-linker-libraries=yes` succeeded. The Swift CoreHID library compiled separately. | Fail | `build.log`, `build-linker-retry.log`. The workaround command is below. |
| Workspace tests, macOS arm64 | Pass the Rust suite with the lockfile. | 85 tests passed. The doctest runner found zero doctests. | Pass | `tests.log` |
| Workspace quality checks | Pass format and strict Clippy checks. | Both checks reported existing issues. | Fail | `fmt.log`, `clippy.log` |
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
| macOS / each API | | | Open | |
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
| Packaging, macOS arm64 | Build and verify a local test bundle. | The manually assembled app passed strict signature verification with an ad-hoc signature. The ZIP and SHA-256 are in the audit directory. | Pass | `codesign --verify --deep --strict`, `portable-joy-macos-arm64.zip.sha256` |
| Distribution signing and notarization | Verify the distribution signature and Apple notarization. | A Developer ID signature and notarization were not tested. | Open | Local ad-hoc signature only. |

## macOS build workaround

```sh
MACOSX_DEPLOYMENT_TARGET=13.0 cargo rustc --locked --release -p portable-joy --bin portable_joy -- -C default-linker-libraries=yes
```

The Swift compiler used a writable module cache under `target/release-audit/`. The test bundle used the resulting Rust executable, the Swift library and the project Info.plist.

## Release decision

- Open or blocked required criteria: Windows native build, physical device tests, GUI acceptance, platform compatibility and distribution.
- Regressions and issue links: Standard release linking fails on this host. See the Build row.
- Scope changes approved by the owner: None recorded.
- Decision: not accepted
