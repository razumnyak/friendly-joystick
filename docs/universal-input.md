# Universal input

Portable Joy 0.7.0 adds keyboard and mouse bindings to the existing gamepad profiles. It can request two, three or four virtual controllers. Two is the default. Windows uses HIDMaestro. macOS uses CoreHID or IOKit. The new native bridge ABIs require a fresh build.

## Configure and use

1. Open Edit bindings with emulation disabled.
2. Choose a mode. Open Keyboard, mouse & extra outputs.
3. Choose the virtual controller count. Add a binding and select the source, player and destination.
4. Set the direction, strength or press threshold when the source and destination support it.
5. Select Apply & save. Select Back, then Enable.
6. If the selected mode has keyboard or mouse bindings, select Arm keyboard / mouse.
7. Release mapped keys and mouse buttons. Stop moving the pointer briefly.

Press Escape or select Disarm keyboard / mouse to stop desktop input. The tray also has a disarm action. Disable stops all output and removes the virtual controllers.

The worker never arms desktop input from a configuration file, a preset or a startup command. A mode, configuration or physical device selection change disarms it. Entering the editor disarms it. The worker sends neutral desktop contributions after disarm. Other available sources can continue. If desktop input access fails, the worker disarms it and reports the error.

For keyboard-only or mouse-only operation, set both physical roles to None before Enable. Select Add WASD + mouse layout in an empty universal profile to create a starting layout. W/S and A/D drive the left stick, pointer motion drives the right stick, mouse buttons drive the triggers and Space drives A. The layout uses P1 except in P2 mode. It does not overwrite gamepad profiles.

## Routing

The four existing modes retain their rules. P1 and P2 route only to their corresponding player. Dual can route the same universal source to each configured player. Split permits one destination per source. Gamepad routes to P1/P2 stay in the existing editor. Universal gamepad routes target P3/P4. To use a physical control for P3/P4 in Split, clear the same control from the base and hold layers first. The application rejects conflicting assignments.

The engine combines physical gamepads and desktop sources into complete reports. For desktop keys and mouse buttons on one stick axis, opposing directions cancel at equal strength. Other axes use the largest absolute value. Triggers use the largest value. Buttons use OR. Quick Mute suppresses all contributions to the selected P1/P2 output in Dual. The Cycle button and consumed modifiers remain reserved for gamepad routes. Universal routes support direction, strength and threshold. Chords and hold layers remain part of the P1/P2 gamepad engine.

Open Preview universal routing to simulate a key, mouse button or axis. The preview uses the same merge function as the worker. It can also include live gamepad input. It does not read system keys or submit virtual reports. The main window shows acknowledged reports for all configured outputs.

## Platform input

Windows polls configured keys and mouse buttons with GetAsyncKeyState. Cursor mode uses GetCursorPos. Raw relative mode registers a mouse-only Raw Input window while armed and when a mouse axis is mapped. It sums relative counts per tick. It ignores absolute motion and disarms on overflow or read failure. It does not suppress other applications' input. macOS uses the Core Graphics keyboard and button state APIs and CGEventGetLocation. Relative events mode uses a listen-only Core Graphics event tap to accumulate pointer deltas. The macOS worker checks Input Monitoring before sampling. Use Devices & isolation to request access if needed. The application does not request access automatically.

The Windows key identifiers follow virtual key codes. macOS uses ANSI physical key positions. A non-US keyboard layout can differ. The first version supports letters, digits, function keys, arrows, common editing and modifier keys, five mouse buttons and two pointer axes. Escape is reserved for disarm.

Mouse sensitivity uses screen units per second in Cursor mode and counts per second in Raw relative mode. Relative events uses OS movement units per second. A stationary pointer sends zero. The worker discards the initial sample and gaps longer than 250 ms. Screen boundaries, pointer acceleration, cursor warping and cursor locking can affect movement. Hardware raw mouse input on macOS, mouse wheel routing, short-press event buffering, per-device keyboard selection and input suppression remain open. Both relative modes require native testing. Physical keys and mouse events still reach other applications. Avoid arming while entering text in another application. The application does not record key sequences or transmit desktop input over the network.

## Output and configuration

The configured output count stays fixed for an active worker. Disable output before changing it. Windows supports four requested Xbox output slots through NativeAOT ABI 3. macOS generic HID uses CoreHID ABI 3 or the updated IOKit bridge. Application recognition and available XInput slots depend on the OS, driver and other connected devices. The source code cannot guarantee four usable slots.

Windows feedback can follow P3/P4 gamepad routes. Keyboard and mouse have no rumble destination. CoreHID feedback can follow the same routes when a compatible client sends the Portable Joy output report. Standard game rumble and IOKit feedback remain unavailable.

The optional `universal` field contains the output count, mouse speed and four route lists. `mouse_motion` defaults to `Cursor`. `RawRelative` is an opt-in Windows option. `RelativeEvents` is an opt-in macOS option. Unsupported modes reject arming when mouse axes are mapped. Older versions may reject the new field. Older configuration files omit this field and retain two outputs and empty universal routes. New presets include universal settings. Older presets keep the current universal settings when loaded, subject to validation. Legacy `binds.json` migration leaves universal settings unchanged. See `examples/universal-config.json` for a complete example.

The Windows and macOS implementations have not been compiled or tested on target hardware. The checkpoint remains open until those checks pass.
