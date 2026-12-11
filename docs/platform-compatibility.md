# Platform compatibility

## CoreHID feedback

CoreHID ABI 3 retains the 13-byte input report. It adds a vendor-defined output report under usage page `0xFF00`. The report has no ID. It contains four bytes in little-endian order: low-frequency amplitude (`u16`), then high-frequency amplitude (`u16`). Each amplitude ranges from 0 to 65535. The client sends zero to stop both motors. A nonzero request expires after one second. Refresh it before expiry.

The worker routes feedback to the physical controllers according to their active bindings, mute and strength. Forwarding must be enabled in settings. No physical motor is driven by the diagnostic. This custom report does not implement USB PID force feedback or Xbox output packets. Standard games and SDL rumble may not send it.

Close the desktop and run:

```sh
'dist/Portable Joy.app/Contents/MacOS/portable_joy' --probe-feedback 2 feedback-2.json
```

The bounded child creates neutral virtual devices, opens an IOKit client for each exact marker and sends the four-byte report. The child checks the value and slot isolation in the bridge. It also checks expiry and closes the outputs. The parent stops the child after 40 seconds. Repeat for 3 and 4 slots. The destination must not exist. macOS 13–14 and Windows reject this probe. The IOKit client and virtual device are in the same diagnostic process. The result tests the OS report path, not another application's input API or physical motors.

## GameController

The independent visibility process reports counts and candidate names from `GCController.controllers`. It records exact product-name candidates and manufacturer-name candidates separately. GameController does not expose a stable HID serial for this comparison. The counts are not proof of identity or compatibility. Apple documents checks that can ignore virtual HID devices. Test the actual application.

## System isolation

Windows uses optional HidHide. The permanent configuration remains under the user's control. The temporary API requires a compatible driver. Verify hiding with another process, including all physical interfaces and virtual output slots. No driver is installed by Portable Joy.

macOS does not implement system-wide hiding. An exclusive IOKit open is not a substitute for the current SDL input path: seizing an interface can also deny SDL access. A separate authorized capture backend and hardware validation are necessary before enabling such a mode. Portable Joy does not seize devices or bypass platform protection. Self-filtering prevents known virtual devices from becoming sources but does not hide physical input from other apps.

## Release blockers

Native builds, Cargo.lock, hardware acceptance, signed HidHide session support, standard game rumble and system-wide isolation on macOS, GameController compatibility, distribution signing, and full controller navigation and localization remain open. A stable release requires those criteria or an explicit scope decision from the owner. Use the manual acceptance guide. A passing source audit does not replace an OS or hardware test.

References: [CoreHID virtual device delegate](https://developer.apple.com/documentation/corehid/hidvirtualdevicedelegate), [IOHIDDeviceSetReport](https://developer.apple.com/documentation/iokit/1588656-iohiddevicesetreport), [CGEventTapCreate](https://developer.apple.com/documentation/coregraphics/cgevent/tapcreate%28tap%3Aplace%3Aoptions%3Aeventsofinterest%3Acallback%3Auserinfo%3A%29), [GameController](https://developer.apple.com/documentation/gamecontroller/gccontroller), [Apple Developer Forums](https://developer.apple.com/forums/thread/812774).
