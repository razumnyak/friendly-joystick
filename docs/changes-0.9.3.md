# Changes in 0.9.3

## Interface

- Add Settings navigation alongside the existing Binding navigation. R3 switches between them. The new mode sends local egui key events before the UI pass. It does not send system keyboard events.
- Use LB/Y and RB/X to move focus. Use the D-pad to adjust a focused control, A to activate it and B to cancel a menu. The regular keyboard remains available for text entry.
- Require a fresh worker snapshot (less than 250 ms old), acknowledged suspension when active, a unique Primary SDL instance and a released button state before accepting input. Stop navigation during capture, pending commands, focus loss, desktop input or an identity change. Ignore button chords. A controller action cannot close a dirty draft through Back.
- Translate source labels, raw indices, device transport and origin, performance metrics, import status, muted overlay messages and selected application errors. Keep SDK and OS diagnostic details, user names and configuration values unchanged.
- Keep collapsing section identifiers independent of the displayed language.

## Verification

Add portable tests for navigation edges and source labels. Add `scripts/check-ui-strings.py` to check duplicate keys and direct `tr` calls. The check does not inspect every dynamic string or establish visual correctness.

Native GUI behavior, keyboard focus traversal within menus and full translation require acceptance on Windows and macOS. No binaries or Cargo.lock are included. See [manual acceptance](manual-acceptance.ru.md) and [checkpoint](../roadmaps/0.9.3.md).
