# Changes in 0.3.1

- Assign unique session keys to devices that have no stable identity or share a conflicting identity. Do not persist these keys.
- Add a worker preparation command so the user can select session-only devices before creating outputs.
- Match exact MAC-like serials across product IDs for Sony and Microsoft. Reject all-zero and all-F serials for this matching rule.
- Reject equivalent Primary and Secondary selections. Keep a release barrier after explicit mode changes.
- Record the connection class for raw map assignments. Block matched raw maps when the connection class or identity changes. Require confirmation for older assignments without this field.
- Show PnP device IDs when Windows exposes them. Add read-only HidHide service status and retain manual configuration.
- Add `AGENTS.md` and rewrite the README with the STE80 method.

The Windows rumble implementation and experimental macOS IOKit backend carry over from 0.3.0. This release does not implement automated system-level hiding, macOS rumble or CoreHID.
