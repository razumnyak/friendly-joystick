# Changes in 0.9.5

- Add opt-in macOS Relative events mode with a listen-only mouse event tap. Disarm on access loss, disabled tap or sampling failure. Keep Cursor as the default.
- Add CoreHID ABI 3 with a four-byte custom feedback report, one-second expiry and per-slot feedback storage. Clear feedback while routing is suspended or disabled.
- Add `--probe-feedback` on macOS 15 and later. Test the custom report through IOKit without routing physical input or driving motors.
- Add GameController counts and candidate names to the independent macOS visibility report. Keep them distinct from verified HID markers.
- Add Swift feedback store tests, Rust configuration regression tests and a release record audit. Add manual checks V01–V05.

The Windows HIDMaestro backend remains in place. Legacy fixture bytes are unchanged. The new pointer mode adds an optional configuration value. Older binaries may reject it. Native builds and hardware acceptance remain open.
