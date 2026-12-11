# Development status: 0.9.5

Compiled and ran the standalone Swift feedback store tests on Linux. The tests cover per-slot storage, invalid lengths, little-endian decoding, expiry, clearing and concurrent access. This does not compile CoreHID or IOKit. Swift parser checks passed for the bridge. Bash syntax, seven JSON files, four TOML files, one plist, three YAML files and three Python files passed parsing. The direct UI string audit found 314 keys with no missing direct calls. Both legacy fixtures match the original archive bytes. The release record audit returned 1 with 201 unchecked items, no Cargo.lock and workspace version 0.9.5. The record count includes overlapping roadmap and acceptance items. It is not a test pass rate. The Rust toolchain is absent and the download host could not be resolved. Native compilation, Rust tests, CI, output and feedback probes, hardware acceptance, signature and notarization did not run. See V01–V05 in the manual guide.

## Prior snapshot

# Development status: 0.9.4

Source changes only. The new native output probe, checked cleanup and snapshot timestamp changes have not been compiled. Native builds, Rust tests, hardware acceptance and distribution signatures remain open. See P01–P05 in the manual guide. The local environment has no Rust/Cargo or .NET SDK, and the toolchain download endpoint is unreachable. The output probe was not run. Static checks passed for 7 JSON, 4 TOML, 1 plist, 3 YAML and 2 Python files, shell syntax and Swift parser syntax. The translation audit reports 308 keys with no missing direct tr calls. Both legacy fixtures match the original bytes. These checks do not establish native compilation or runtime compatibility.

## Prior snapshot

# Development status: 0.9.3

Source changes only. The static translation audit reports 308 keys, no duplicates and no missing direct `tr` calls. Checked JSON, TOML, plist, YAML, Python, Bash and Swift parser syntax. Checked both original legacy fixtures byte for byte. The previous core source, examples and checkpoint files remain unchanged. No Rust/Cargo, Windows/macOS SDK or target hardware is available. Rust tests, GUI focus behavior, native compilation, signing and acceptance remain open. Use N01–N06 in the manual acceptance guide.

## Prior snapshot

# Development status: 0.9.2

Source changes only. Checked 7 JSON files, 4 TOML files, 1 plist, 3 CI YAML files, Python script syntax, Bash script syntax and Swift parser syntax. Checked both legacy fixtures against the original archive. SHA-256: `e1e9ff87df76b9fb25da9331b5ad801854c358d7fec964eb645c36dfc272bf0c`. Reviewed updated Markdown links and version references. No Rust/Cargo or .NET SDK is available. No native compilation, Linux Rust tests, CI, signing or hardware acceptance ran. The new Linux workflow and native checks are pending. Use R01–R05 in the manual acceptance guide.

## Prior snapshot

# Development status: 0.9.1

Source changes only. Checked both legacy fixtures against the original archive (SHA-256 e1e9ff87df76b9fb25da9331b5ad801854c358d7fec964eb645c36dfc272bf0c). Parsed 7 JSON files, 4 TOML files, 1 plist and the Python smoke script. Checked Bash script syntax and Swift source syntax (`swiftc -frontend -parse`). Reviewed relative links in the updated documentation. The archive was checked separately. No Rust or .NET compiler, Windows/macOS SDK, driver, signing credentials or hardware is available here. Native compilation, test execution, signing, notarization and hardware acceptance remain open. Use the manual guide and acceptance checklist.

## Prior snapshot

# Development status: 0.9.0

The source includes release packaging, file-based diagnostics, configuration migration, rolling backups and CI smoke checks. The previous source snapshots for 0.7.0 and 0.8.0 remain unchanged. No Rust or .NET compiler, Windows/macOS SDK, signing credentials or target hardware is available here. No native build, package creation, smoke test against an executable or performance measurement ran. Archive integrity, JSON/TOML/plist parsing, original fixture equality and script syntax checks do not establish runtime compatibility.

## Prior snapshot

# Development status: 0.8.0

Source changes include pacing, bounded timing metrics, configuration frames, reduced hidden-window telemetry, reused input buffers and size-specific native build flags. The routing benchmark and regression tests are present. No Rust compiler, Windows/macOS SDK or target hardware is available. Native compilation, tests, performance measurements and release acceptance remain open.

## Prior snapshot

# Development status: 0.7.0

Source changes include desktop input, direct routing and a configurable count of two to four virtual controllers. New core test cases cover routing, cancellation, feedback and migration. Rust/Cargo, Windows and macOS SDKs and hardware are unavailable. No native builds or Rust tests ran. Archive, configuration and shell script checks are separate from hardware acceptance.

## Prior snapshot

# Development status: 0.6.0

The archive includes Device Engine 0.3.4, Advanced Binding Engine 0.4.1, macOS work 0.5.1 and UI/UX 0.6.0. Source inspection, fixture equality and basic file checks are recorded for this version. No Rust compiler, Windows or macOS SDK, driver, signing identity or target hardware is available here. Compilation, CI, user testing and hardware acceptance remain open. The archive contains no executable or Cargo.lock.

## Prior snapshot

# Development status: 0.5.0

The archive includes the Device Engine changes for 0.3.3 and the initial CoreHID implementation. Swift source syntax and shell script syntax were checked on Linux. The Apple CoreHID and Windows SDKs, Rust/Cargo and physical devices are unavailable here. No type checking against the macOS SDK, native compilation, signing, notarization, CI or hardware validation took place. Acceptance remains open.

## Prior snapshot

# Development status: 0.4.0

Source changes only. New core tests are present. Rust, the target operating systems and .NET SDK are unavailable in this environment. No compilation, CI or hardware validation ran. The archive contains no executable or Cargo.lock. The advanced binding and Device Engine checkpoints remain open.

## Prior snapshot

# Development status: 0.3.2

Source changes only. The new Windows PnP and HidHide paths have not been compiled or exercised. Session isolation is experimental. The driver must support the session IOCTLs. No Rust, .NET SDK or target hardware is available here. Archive integrity and fixture equality are checked separately.

## Prior snapshot

# Development status: 0.3.1

Source changes only. No Rust, Windows/macOS SDK, .NET SDK, driver or hardware tests ran. Basic archive and configuration checks are recorded for this snapshot. HidHide service diagnostics are read-only. The Device Engine checkpoint remains open.

## Prior snapshot

# Development status — 0.3.0

This snapshot contains source changes only. No Rust/Cargo/.NET SDK or target hardware is available in the execution environment; compilation, unit tests and device integration have not been run. Archive integrity and basic config file parsing are checked only. See [device-engine.md](device-engine.md) for open items.

## Prior snapshot

# Development status — 0.2.1

The original archive was read and the exact binds.json was copied into two fixture paths. SHA-256 equality verified. Executed the original Python `filter_for_gp2` function with eight synthetic normalized controller states; reproduced the original Quick Mute branch in an isolated oracle. Independently modeled the expected new mapping and compared against all eight golden reports, excluding the intentionally consumed Guide bit. Parsed all JSON/TOML and the macOS Info.plist; `bash -n scripts/build-macos.sh` passed.

No Rust/Cargo, Windows/macOS target runtime, .NET SDK, HIDMaestro driver or gamepads were available. Rust integration tests are written, not executed. No Rust compilation, native compilation, signing, CI or hardware validation took place. No Cargo.lock or compiled binary is included. The experimental macOS HID backend remains subject to Apple authorization and recognition by games. Physical raw maps can differ between SDL versions or transports even if reported counts agree. The two persisted settings files are not a joint transaction.
