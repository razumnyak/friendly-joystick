# Changes in 0.9.0

- Add Windows ZIP and macOS DMG packaging scripts with SHA-256 files.
- Add file-based diagnostic reports with a bounded native probe and optional HIDMaestro driver detection.
- Add offline validation and migration for legacy and current configurations. Preserve the source bytes and reject existing destinations.
- Keep one previous copy of each changed settings file. Replace settings through a temporary file in the same directory.
- Add migration and recovery regression cases. Run release smoke checks and workspace tests in native CI before packaging.

The routing engine, default two outputs, optional desktop input, existing bridge ABI versions and configuration schema are unchanged. The new optional Windows diagnostic export does not change ABI 3. This snapshot contains source only. No native package or release acceptance test ran here.
