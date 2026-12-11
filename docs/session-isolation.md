# Windows session isolation

HidHide can expose a temporary blacklist owned by the process that adds entries. Portable Joy uses this optional API only after a user requests session hiding. The API is described in the upstream [developer guide](https://github.com/nefarius/HidHide/blob/master/DEVELOPER.md). Some released drivers do not implement it. Do not install an unsigned driver to use this feature.

## Operation

1. Open the HidHide configuration client. Add the Portable Joy executable to the normal allow-list. Enable hiding.
2. Start Portable Joy and enable virtual output. Select the intended physical devices.
3. Open Devices & isolation. Select **Refresh HidHide status**.
4. Select **Hide selected interfaces for this session**. The worker checks the active flag, normal allow-list and its executable path. It rejects missing or unverified HID interface IDs.
5. Select **Release session hiding** to remove the entries. Disable and Exit also end the session.

The worker checks support for the optional clear operation before adding entries. On failure it attempts to clear a partial request. If cleanup fails, the worker exits so the driver's documented process-exit cleanup can run. The worker also clears entries when selection or input availability changes. It does not reapply hiding after reconnection. Request hiding again if needed.

The UI reports that the driver accepted the request. It does not claim that another application can no longer see the controller. Composite devices can expose more interfaces than SDL reports. Existing handles, other allow-listed applications and external configuration changes can affect visibility. The application never writes persistent HidHide settings or changes global flags. Manual configuration remains the fallback. No driver or hardware tests have run.

Windows Container IDs group PnP interfaces, as described by [Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/devpkey-device-containerid). They are used only to prevent duplicate role selection. They are not evidence of identity across USB and Bluetooth.

The worker now includes other verified gamepad HID interfaces from the selected Windows container. It does not add non-gamepad PnP siblings. It checks configuration flags and executable access every two seconds and clears the temporary list if these change. The persistent coverage check reads the installed driver without modifying it. It works independently of the optional session API.
