# Changes in 0.9.4

- Bridge checks now use a bounded child process with a private extraction directory. The Windows build script no longer supplies a directory.
- `--probe-output` creates 2–4 temporary neutral virtual gamepads in a child process. It refuses concurrent GUI use and existing report paths. The parent writes a file-based report and imposes a 25-second deadline.
- The macOS probe observes IOKit and SDL3 in independent processes before, during and after creation. It preserves IOKit results when SDL fails and reports SDL open failures.
- The Windows ABI 3 bridge has an optional checked cleanup export. Normal Shutdown and the probe report cleanup errors when supported. CoreHID also returns a checked close result. Legacy IOKit still returns no status.
- The GUI timestamps snapshots when the IPC reader receives them and discards snapshots older than two seconds.
- Native smoke checks reject invalid probe requests without creating devices. Acceptance cases P01–P05 remain open.

The configuration schema, controller bindings, and earlier checkpoints are unchanged. No native build or hardware test ran. macOS virtual vibration, system-wide isolation, and GameController compatibility remain open. Windows HidHide session API availability still requires validation. See [manual acceptance](manual-acceptance.ru.md).
