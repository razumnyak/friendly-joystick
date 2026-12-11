use joy_core::{Control, State, invert_axis, trigger_from_sdl};
use sdl3::gamepad::{Axis, Button, Gamepad};

/// SDL3 standard positional mapping: Cross/South -> A, Circle/East -> B, etc.
pub fn read(pad: &Gamepad) -> Option<State> {
    if !pad.connected() {
        return None;
    }
    let mut s = State {
        axes: [
            pad.axis(Axis::LeftX),
            invert_axis(pad.axis(Axis::LeftY)),
            pad.axis(Axis::RightX),
            invert_axis(pad.axis(Axis::RightY)),
        ],
        triggers: [
            trigger_from_sdl(pad.axis(Axis::TriggerLeft)),
            trigger_from_sdl(pad.axis(Axis::TriggerRight)),
        ],
        buttons: 0,
    };
    for (control, button) in [
        (Control::A, Button::South),
        (Control::B, Button::East),
        (Control::X, Button::West),
        (Control::Y, Button::North),
        (Control::LB, Button::LeftShoulder),
        (Control::RB, Button::RightShoulder),
        (Control::L3, Button::LeftStick),
        (Control::R3, Button::RightStick),
        (Control::Up, Button::DPadUp),
        (Control::Down, Button::DPadDown),
        (Control::Left, Button::DPadLeft),
        (Control::Right, Button::DPadRight),
        (Control::Back, Button::Back),
        (Control::Start, Button::Start),
        (Control::Guide, Button::Guide),
    ] {
        s.set_button(control, pad.button(button));
    }
    pad.connected().then_some(s)
}

// The joystick belongs to Gamepad; do not open or close the borrowed pointer.
// SDL3 C ABI is used for raw indices, not SDL Gamepad enums.
use std::ffi::{c_int, c_void};
unsafe extern "C" {
    fn SDL_GetGamepadFromID(id: u32) -> *mut c_void;
    fn SDL_GetGamepadJoystick(gamepad: *mut c_void) -> *mut c_void;
    fn SDL_GetNumJoystickAxes(joystick: *mut c_void) -> c_int;
    fn SDL_GetNumJoystickButtons(joystick: *mut c_void) -> c_int;
    fn SDL_GetNumJoystickHats(joystick: *mut c_void) -> c_int;
    fn SDL_GetJoystickAxis(joystick: *mut c_void, index: c_int) -> i16;
    fn SDL_GetJoystickButton(joystick: *mut c_void, index: c_int) -> bool;
    fn SDL_GetJoystickHat(joystick: *mut c_void, index: c_int) -> u8;
}
fn opened_gamepad(pad: &Gamepad) -> Option<std::ptr::NonNull<c_void>> {
    let id = pad.id().ok()?;
    // SDL returns the existing handle. The caller keeps its Gamepad open while using it.
    std::ptr::NonNull::new(unsafe { SDL_GetGamepadFromID(id.0) })
}

pub fn read_raw(pad: &Gamepad) -> Result<crate::protocol::RawSample, String> {
    let mut sample = crate::protocol::RawSample::default();
    read_raw_into(pad, &mut sample)?;
    Ok(sample)
}
pub fn read_raw_into(pad: &Gamepad, sample: &mut crate::protocol::RawSample) -> Result<(), String> {
    if !pad.connected() {
        return Err("Controller disconnected".into());
    }
    let handle = opened_gamepad(pad).ok_or("Raw joystick unavailable")?;
    unsafe {
        let joystick = SDL_GetGamepadJoystick(handle.as_ptr());
        if joystick.is_null() {
            return Err("Raw joystick unavailable".into());
        }
        let axes = SDL_GetNumJoystickAxes(joystick);
        let buttons = SDL_GetNumJoystickButtons(joystick);
        let hats = SDL_GetNumJoystickHats(joystick);
        if !(0..=1024).contains(&axes)
            || !(0..=1024).contains(&buttons)
            || !(0..=1024).contains(&hats)
        {
            return Err("Invalid SDL raw layout".into());
        }
        sample.axes.clear();
        sample
            .axes
            .extend((0..axes).map(|i| SDL_GetJoystickAxis(joystick, i)));
        sample.buttons.clear();
        sample
            .buttons
            .extend((0..buttons).map(|i| SDL_GetJoystickButton(joystick, i)));
        sample.hat = if hats > 0 {
            SDL_GetJoystickHat(joystick, 0)
        } else {
            0
        };
        sample.hat_count = hats as usize;
        if !pad.connected() {
            return Err("Controller disconnected".into());
        }
        Ok(())
    }
}

unsafe extern "C" {
    fn SDL_GetGamepadConnectionState(gamepad: *mut c_void) -> c_int;
    fn SDL_GetGamepadPowerInfo(gamepad: *mut c_void, percent: *mut c_int) -> c_int;
    fn SDL_GetGamepadProperties(gamepad: *mut c_void) -> u32;
    fn SDL_GetBooleanProperty(
        props: u32,
        name: *const std::ffi::c_char,
        default_value: bool,
    ) -> bool;
    fn SDL_RumbleGamepad(gamepad: *mut c_void, low: u16, high: u16, duration: u32) -> bool;
}
pub fn capabilities(pad: &Gamepad) -> (String, Option<u8>, bool) {
    unsafe {
        let Some(handle) = opened_gamepad(pad) else {
            return ("Unknown".into(), None, false);
        };
        let ptr = handle.as_ptr();
        let mut battery = -1;
        let transport = match SDL_GetGamepadConnectionState(ptr) {
            1 => "Wired",
            2 => "Wireless",
            _ => "Unknown",
        };
        SDL_GetGamepadPowerInfo(ptr, &mut battery);
        let props = SDL_GetGamepadProperties(ptr);
        let rumble =
            props != 0 && SDL_GetBooleanProperty(props, c"SDL.joystick.cap.rumble".as_ptr(), false);
        (
            transport.into(),
            (0..=100).contains(&battery).then_some(battery as u8),
            rumble,
        )
    }
}
pub fn rumble(
    pad: &Gamepad,
    motors: joy_core::device_engine::Rumble,
    duration: u32,
) -> Result<(), String> {
    if !pad.connected() {
        return Err("Controller disconnected".into());
    }
    let handle = opened_gamepad(pad).ok_or("SDL3 rumble unavailable or rejected")?;
    if unsafe { SDL_RumbleGamepad(handle.as_ptr(), motors.low, motors.high, duration) } {
        Ok(())
    } else {
        Err("SDL3 rumble unavailable or rejected".into())
    }
}
