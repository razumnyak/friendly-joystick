# Changes in 0.3.2

- Windows inventory reads the PnP Container ID for verified physical devices. The tray, main window and worker reject a shared physical container across roles. Existing configuration keys remain unchanged.
- The inventory retries deferred devices every two seconds. Known virtual devices stay excluded.
- The SDL input reader checks connectivity again after sampling.
- HidHide diagnostics read the active flag, allow-list mode, executable access and persistent block-list count.
- The worker supports opt-in session hiding for selected verified physical HID interfaces. It checks prerequisites and releases session entries on topology changes or shutdown. It does not modify persistent settings.
- New tests cover container conflicts, target validation and MULTI_SZ encoding. The tests have not run.

See [session isolation](session-isolation.md). The original legacy fixtures remain unchanged. macOS uses the existing experimental backend.
