# Changes in 0.9.2

## Settings

The GUI uses a bounded reader for modern and legacy imports. It validates the existing settings before it replaces them. A failed validation preserves the current file and its `.previous` copy. Configuration and preference warnings are independent. The save limit is 16 MiB.

`--recover-config` validates a Rust configuration and writes a new review directory. It preserves the source bytes. It rejects legacy input and does not alter installed settings. The GUI export path uses the same exclusive-create writer as the CLI.

## IPC

Both pipe readers reject frames larger than 32 MiB and incomplete frames. An invalid command ends the worker after it attempts neutral output and releases its resources. The worker reports a fatal error. The GUI stops accepting frames after a fatal event. A clean command pipe closure keeps the existing shutdown behavior.

## Verification and interface

Linux CI runs the portable workspace tests and offline CLI smoke checks. The tests cover bounded frames, recovery and preservation of damaged settings. Native smoke checks also exercise invalid command frames. Application status messages have more Russian translations. Technical diagnostics and advanced controller navigation remain incomplete.

No native build or hardware validation ran for this source snapshot. The platform limits from 0.9.1 remain open.
