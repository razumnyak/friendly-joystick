# 0.3.0 — Device Engine (development)

- Added `roadmaps/` with individual checkpoints from 0.2.1 to 1.0.0, preserving the agreed task descriptions.
- Added per-role link state machine, release barrier and explicit weak identity reconfirmation.
- Added transport, battery, VID/PID, vibration capability and quarantine diagnostics.
- Improved virtual input quarantine and failure cleanup, including macOS conservative admission.
- Added Windows XInput vibration forwarding through HIDMaestro bridge ABI 2, strength and enable controls, finite motor requests and safe stop.
- Added HidHide manual isolation guidance; no global system settings are changed by the application.
- Existing bindings, legacy import and experimental macOS output remain intact. Configuration schema 1 is additive; older configs get vibration disabled and strength 100 by default.

Not complete: automated system isolation, opaque/identical controller disambiguation, universal cross-transport identity, macOS feedback, and compiled/appliance validation. No compiler/SDK/hardware available in this environment. The 0.3.0 roadmap remains open.
