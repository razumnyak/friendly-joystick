# 0.2.1

- Full legacy migration of the original file's eight top-level settings, including the two physical raw maps and overlay options.
- Exact filtered Dual P2 profile and identity Dual P1 profile; legacy non-consuming Quick Mute behavior is configurable.
- Raw mapping editor with live SDL3 axis/button/hat samples, custom maps, per-device/OS/layout assignment and preview. No automatic activation of imported pygame indices.
- Legacy overlay position and expanded 50–300% scale on Windows and macOS; staged import applies after acknowledgement.
- Input errors are visible and invalid raw maps neutralize only the affected source. Draft preview and capture use the draft mapping, not a stale applied map.
- Standalone core migration CLI, original fixture and eight Python-derived golden cases; regression tests included.
- Windows HIDMaestro and experimental macOS IOKit output backends retained. No new driver dependency.

Development snapshot: no Rust compiler, Cargo, target OS or controller was available. Python reference and structural data checks were executed; Rust/native compilation, tests, hardware behavior and release packaging remain unverified. See `legacy-import.md`.
