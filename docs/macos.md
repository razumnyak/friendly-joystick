# macOS backend

Portable Joy uses SDL3 for physical Xbox and DualSense controllers. The Rust core routes input to two to four independent generic HID gamepads. The egui desktop includes a native menu bar item and an AppKit overlay. The application does not impersonate Xbox or Sony hardware.

## Output

On macOS 15 and later, `native/macos/CoreHIDBridge.swift` uses `HIDVirtualDevice`. The build puts the Swift library in `Contents/Frameworks`. Rust loads it by its path in the application bundle and checks the C ABI version. Each virtual device has its own delegate and report state. All devices use a 13-byte gamepad input report. CoreHID ABI 3 adds a four-byte vendor-defined output report. The adapter publishes neutral input when it creates or closes the devices. Each asynchronous operation has a 750 ms timeout. The worker exits if creation or report submission times out. It does not retry automatically.

On macOS 13 and 14, `native/macos/bridge.m` resolves `IOHIDUserDeviceCreate` and `IOHIDUserDeviceHandleReport` from IOKit. Both backends use product names `Portable Joy Virtual P1` through `Portable Joy Virtual P4` and distinct `PJ-VIRTUAL-1` through `PJ-VIRTUAL-4` serials. A CoreHID failure on macOS 15 or later does not silently switch to IOKit.

Generic HID does not guarantee GameController recognition. Apple has documented checks that ignore virtual HID input in GameController. Applications using SDL or IOKit may see the devices. Verify all requested outputs in the intended application. CoreHID accepts a Portable Joy feedback report from compatible clients. IOKit has no virtual feedback. Standard game rumble and system-wide hiding of physical controllers are not implemented.

## Permissions

Open **Devices & isolation** and select **Check macOS permissions**. This shows the Input Monitoring access status and whether the executable reports a virtual HID entitlement. Select **Request Input Monitoring** only when you need to request access. The system handles authorization. Desktop input requires an explicit arm action and Input Monitoring access. See [Universal input](universal-input.md). The entitlement check does not prove that the system permits device creation. Ad-hoc signing does not grant restricted entitlements. Do not disable system protections or run the GUI as root.

The following commands check the packaged executable. The output check verifies that the bridge loads, not that the devices can be created.

```sh
'dist/Portable Joy.app/Contents/MacOS/portable_joy' --check-output
'dist/Portable Joy.app/Contents/MacOS/portable_joy' --mac-permissions
'dist/Portable Joy.app/Contents/MacOS/portable_joy' --list-devices
```

## Check virtual visibility

Enable virtual outputs. In Devices & isolation, select Check virtual device visibility. An independent process inspects the IOKit inventory and SDL3 Gamepad API. It checks P1 through P4 separately. Unused slots may report Not observed. If the process does not exit within five seconds, the desktop stops it. A device not observed by this probe may still exist in another API. The probe also observes GameController counts and candidate names. These values cannot establish controller identity or input delivery.

You can run the same read-only diagnostic from a terminal while emulation is active:

```sh
'dist/Portable Joy.app/Contents/MacOS/portable_joy' --inspect-virtual
```

The separate `--probe-output 2 output-probe.json` command creates neutral devices only. Close the GUI first. It records IOKit and SDL3 visibility before, during and after the probe. A mask uses one bit per P1–P4. SDL requires exact product and serial matches, so a renamed or unidentified device may not be counted. An SDL error does not erase the IOKit result. The probe cannot establish input delivery or GameController recognition. The GameController counts and candidate names are recorded separately. See [release preparation](release.md#neutral-output-probe).

Use the device panel to request a finite physical vibration pulse with emulation disabled. For CoreHID feedback and a diagnostic round trip, see [platform compatibility](platform-compatibility.md). The physical pulse and the virtual feedback probe test different paths.

## Package and distribute

Install an Xcode toolchain with the macOS 15 SDK or newer. Build on the intended host architecture. `scripts/build-macos.sh` builds Rust and the Swift library, signs nested code, signs the app and creates a ZIP. The default signing identity is ad-hoc.

If you have an Apple-approved signing identity and entitlements, provide the existing files and identity before building:

```sh
export PJ_MAC_SIGN_IDENTITY='Developer ID Application: YOUR TEAM'
export PJ_MAC_ENTITLEMENTS='/path/to/approved.entitlements.plist'
bash scripts/build-macos.sh
```

If you have a configured notarytool keychain profile, submit the signed package:

```sh
export PJ_MAC_NOTARY_PROFILE='your-notary-profile'
bash scripts/notarize-macos.sh
```

The script submits the ZIP, staples the ticket to the app, checks the ticket and repackages the app. It requires Apple credentials and a Developer ID Application signature. The project contains no credentials or granted entitlements.

## Relative pointer events

In Edit bindings, select Relative events (macOS). The worker installs a listen-only Core Graphics event tap while desktop input is armed and a mouse axis is mapped. It sums move and drag deltas per tick. It does not listen for keyboard events or suppress pointer events. A disabled event tap, lost permission or excessive queue load disarms desktop input. Cursor remains the default. Relative events are not hardware raw counts.

## References

- [CoreHID virtual devices](https://developer.apple.com/documentation/corehid/hidvirtualdevice)
- [Creating virtual devices](https://developer.apple.com/documentation/corehid/creatingvirtualdevices)
- [Apple virtual HID entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.hid.virtual.device)
- [Apple Developer Forums: virtual controllers and GameController](https://developer.apple.com/forums/thread/812774)
- [IOHIDUserDevice API header](https://github.com/opensource-apple/IOKitUser/blob/master/hid.subproj/IOHIDUserDevice.h)

The implementation has not been compiled against the Apple SDK. Signing, notarization, device authorization and visibility remain unverified.
