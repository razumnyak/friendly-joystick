# Release preparation

Version 0.9.5 contains the build and packaging source. Native executables, DMGs and signed distribution files are not included in the source archive.

## Package Windows

1. Build on Windows x64 with `scripts/build-windows.ps1`.
2. Run the release smoke checks against `dist/portable_joy.exe`.
3. Run `scripts/package-windows.ps1`.
4. Verify the ZIP and EXE checksums in `dist`.

The ZIP contains the executable, SDK notices, README and size report. The driver remains a separate installation. The script checks the executable version and target before packaging. Sign the executable before packaging if you have an approved certificate. The script does not sign the executable or install drivers. The GUI and worker use the same executable. Do not reuse an older embedded bridge if you want the driver probe export.

## Package macOS

1. Build on the target architecture with `bash scripts/build-macos.sh`.
2. Run the release smoke checks against the app executable.
3. For distribution, sign with the approved Developer ID and entitlements. Run `bash scripts/notarize-macos.sh` with the configured notarytool profile.
4. Run `bash scripts/package-macos.sh`.
5. For distribution, run `bash scripts/notarize-dmg.sh` with the same approved identity and profile.
6. Verify the DMG and ZIP checksums. Check the package on a clean target host.

The DMG contains the app and an Applications link. The script verifies the app signature and disk image. It does not notarize or sign the DMG. The separate notarize-dmg script signs and submits a copy. It writes a distribution DMG and checksum only after notarization and stapling checks. If a package changes, regenerate its checksum. The app uses the existing macOS 13+ deployment target. CoreHID still requires macOS 15+ and authorization.

## Diagnostics

Use `--version-report <new-report.json>` to check the executable version, OS and architecture without loading the native bridge.

Use `--diagnostics <new-report.json>` on the built executable. The report records the application version, OS, architecture, configuration validity and native dependencies. The native probe runs in a child process with a 15-second deadline. On Windows it checks bridge loading, the optional SDK driver status export and HidHide status. On macOS it checks bridge loading and permissions. The SDL inventory returns a device count only. It does not export raw input, device names, serials or binding content. Error messages can contain local paths. Review the report before sharing it.

The command creates no virtual devices. Driver detection does not verify controller creation. Permission checks do not verify Apple GameController compatibility. A successful exit means that the report was written. Inspect each status in the report.

Use `--check-output` or `--check-bridge` to check bridge loading only. Both commands create a private extraction directory and stop the diagnostic child after 15 seconds if it does not exit. They do not need `PJ_BRIDGE_DIR` from the caller.

### Neutral output probe

Close Portable Joy, including its tray item, and close other controller applications. Run `--probe-output <2|3|4> <new-report.json>` on a native executable. This test creates temporary virtual controllers. The child holds the instance lock, submits neutral reports and closes the backend. It does not route physical input or change device hiding. The parent stops the child after 25 seconds if it does not exit. Exit code 0 means creation and neutral submission succeeded and close returned. Exit code 1 means the probe or report failed. Exit code 2 means the arguments are invalid. The command rejects existing report files.

The `probe.close` field is `backend_acknowledged` if the backend reports successful cleanup. It is `requested` if the backend has no checked close export. Neither value proves system removal. On macOS, `visibility` holds observations from separate processes: `before`, `during` and `after`. The masks use bit 0 for P1 through bit 3 for P4. A null mask means the API was unavailable. Zero means no exact markers were observed. Check SDL open failures separately. The probe does not establish GameController recognition. If the report records a failure or timeout, verify removal before enabling output again.

## Configuration review and recovery

`--validate-config <source> <new-report.json>` checks a recognized legacy or current Rust file. Exit code 0 means the file passed validation. Exit code 1 means validation or report creation failed. The report describes invalid input if it could be written. Exit code 2 means the arguments are invalid.

`--migrate-config <source> <new-directory>` starts from defaults for legacy input. It writes:

- `original.json`: exact source bytes.
- `config.json`: normalized configuration.
- `preferences.json`: overlay preferences for legacy input only.
- `migration-report.json`: source format, schema version and legacy warnings.

The destination must not exist. If writing fails, the incomplete directory remains for inspection. Do not use an incomplete migration. Files larger than 16 MiB are rejected by these CLI commands. The modern schema rejects unsupported fields. Legacy import reports unsupported fields and retains the source bytes. Modern preferences are not migrated by this command. The output does not replace installed settings or start the worker. Use the GUI to apply a reviewed configuration or merge legacy settings into existing profiles.

Before replacing a changed configuration or preference file, the GUI saves its exact previous bytes to a `.previous` file in the same directory. It writes the replacement to a temporary file and then replaces the destination. If the backup cannot be saved, the original stays in place. If the current file is invalid, the GUI rejects the save and preserves both files. Each file keeps one previous version. The two files are separate operations, not a joint transaction. If you need to keep more than one version, copy the backup elsewhere.

To restore a configuration:

1. Close Portable Joy, including its tray item and worker.
2. Copy the settings directory to a safe location.
3. Run `--recover-config <config.json.previous> <new-directory>` against the copy of the previous configuration.
4. Check `migration-report.json` and the recovered `config.json`. The command rejects a legacy file and never overwrites a directory.
5. Move the damaged installed `config.json` to a separate path. Copy the reviewed `config.json` into the settings directory.
6. Restart Portable Joy. Check the bindings before you enable output.

Preferences are separate. To restore preferences, keep a copy of both files, then copy the selected `preferences.json.previous` to `preferences.json` while the application is closed. Restart and check the overlay, language and device selections. The recovery command validates Rust configurations only.

## Smoke checks

```powershell
python scripts/smoke-release.py dist/portable_joy.exe
```

```sh
python3 scripts/smoke-release.py 'dist/Portable Joy.app/Contents/MacOS/portable_joy'
```

The script checks executable metadata, migration, exact source preservation, invalid configuration rejection, recovery, report overwrite rejection, bridge loading, configuration frames, inactive mode acknowledgement worker shutdown and rejection of malformed or incomplete IPC commands. It also checks both bridge-check aliases and rejection of invalid probe arguments and existing reports. It does not create virtual outputs. `--offline-only` skips native diagnostics and the worker. Python is a build/test tool, not a runtime requirement.

The native CI workflows run the checks before uploading packages. The Linux workflow checks the portable core, settings storage, IPC framing and offline CLI. They have not run for this snapshot. Keep the generated Cargo.lock and review all open acceptance criteria before tagging a stable release.

## Release record gate

Run `python3 scripts/release-readiness.py --require-ready`. The command lists unchecked roadmap and acceptance items and checks the workspace version and lockfile presence. It returns exit code 1 while any record is open. A zero exit code does not validate the evidence or the native packages. Review the acceptance reports before a stable release.

For the optional CoreHID feedback probe, see [platform compatibility](platform-compatibility.md). Do not use its result to certify standard game rumble.
