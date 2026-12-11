//! Poll configured controls only while the user has explicitly armed desktop input.
use joy_core::{
    Mode,
    universal::{Key, MouseButton, MouseMotion, Source, UniversalConfig, pointer_axis},
};
use std::{collections::HashMap, time::Instant};

#[derive(Default)]
pub struct Capture {
    armed: bool,
    waiting: bool,
    previous: Option<((f64, f64), Instant)>,
    sources: Vec<Source>,
    raw: Option<platform::RawMouse>,
}
impl Capture {
    pub fn armed(&self) -> bool {
        self.armed
    }
    pub fn waiting(&self) -> bool {
        self.waiting
    }
    pub fn disarm(&mut self) {
        *self = Self::default();
    }
    pub fn arm(&mut self, config: &UniversalConfig, mode: Mode) -> Result<(), String> {
        self.disarm();
        platform::cursor()?;
        self.sources = config.sources(mode);
        if config.mouse_motion != MouseMotion::Cursor
            && self
                .sources
                .iter()
                .any(|s| matches!(s, Source::MouseX | Source::MouseY))
        {
            #[cfg(windows)]
            if config.mouse_motion != MouseMotion::RawRelative {
                return Err("Relative events require macOS. Choose Cursor or Raw relative.".into());
            }
            #[cfg(target_os = "macos")]
            if config.mouse_motion != MouseMotion::RelativeEvents {
                return Err(
                    "Raw relative mouse input requires Windows. Choose Cursor or Relative events."
                        .into(),
                );
            }
            self.raw = Some(platform::RawMouse::open()?);
        }
        self.armed = true;
        self.waiting = true;
        Ok(())
    }
    pub fn sample(
        &mut self,
        config: &UniversalConfig,
        values: &mut HashMap<Source, i32>,
    ) -> Result<(), String> {
        values.clear();
        if !self.armed {
            return Ok(());
        }
        match self.read(config, values) {
            Ok(()) => Ok(()),
            Err(e) => {
                values.clear();
                self.disarm();
                Err(e)
            }
        }
    }
    fn read(
        &mut self,
        config: &UniversalConfig,
        values: &mut HashMap<Source, i32>,
    ) -> Result<(), String> {
        // Check access before querying any configured controls.
        let position = platform::cursor()?;
        if platform::escape() {
            self.disarm();
            return Ok(());
        }
        let now = Instant::now();
        let previous = self.previous.replace((position, now));
        let mut delta = previous
            .map(|((px, py), _)| (position.0 - px, py - position.1))
            .unwrap_or((0.0, 0.0));
        if let Some(raw) = &mut self.raw {
            let (dx, dy) = raw.sample()?;
            delta = (dx, -dy);
        }
        let seconds = previous
            .map(|(_, t)| now.duration_since(t).as_secs_f64())
            .unwrap_or(0.0);
        let (x, y) = (
            pointer_axis(delta.0, seconds, config.mouse_full_speed),
            pointer_axis(delta.1, seconds, config.mouse_full_speed),
        );
        let mut held = false;
        for source in self.sources.iter().copied() {
            let value = match source {
                Source::Key(k) => platform::key(k) as i32,
                Source::MouseButton(b) => platform::button(b) as i32,
                Source::MouseX => x,
                Source::MouseY => y,
                _ => continue,
            };
            if matches!(source, Source::Key(_) | Source::MouseButton(_)) && value != 0 {
                held = true;
            }
            values.insert(source, value);
        }
        if self.waiting {
            // Do not forward the click used to arm, held keys or the initial pointer sample.
            if !held && !platform::button(MouseButton::Left) && delta == (0.0, 0.0) {
                self.waiting = false;
            }
            values.clear();
            return Ok(());
        }
        Ok(())
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{ffi::c_void, marker::PhantomData, ptr::NonNull, rc::Rc};
    use windows_sys::Win32::{
        Foundation::POINT,
        UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::GetCursorPos},
    };
    unsafe extern "C" {
        fn pj_raw_mouse_open() -> *mut c_void;
        fn pj_raw_mouse_sample(handle: *mut c_void, x: *mut i64, y: *mut i64) -> i32;
        fn pj_raw_mouse_close(handle: *mut c_void);
    }
    // The receiver must stay on the input thread that owns its window.
    pub struct RawMouse(NonNull<c_void>, PhantomData<Rc<()>>);
    impl RawMouse {
        pub fn open() -> Result<Self, String> {
            NonNull::new(unsafe { pj_raw_mouse_open() })
                .map(|p| Self(p, PhantomData))
                .ok_or("Cannot register Windows Raw Input mouse".into())
        }
        pub fn sample(&mut self) -> Result<(f64, f64), String> {
            let (mut x, mut y) = (0i64, 0i64);
            if unsafe { pj_raw_mouse_sample(self.0.as_ptr(), &mut x, &mut y) } != 0 {
                return Err(
                    "Raw mouse sample overflow or read failure; desktop input disarmed".into(),
                );
            }
            Ok((x as f64, y as f64))
        }
    }
    impl Drop for RawMouse {
        fn drop(&mut self) {
            unsafe { pj_raw_mouse_close(self.0.as_ptr()) }
        }
    }
    fn down(code: i32) -> bool {
        unsafe { GetAsyncKeyState(code) < 0 }
    }
    pub fn cursor() -> Result<(f64, f64), String> {
        let mut p = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut p) } == 0 {
            Err("Cannot read the current Windows input desktop".into())
        } else {
            Ok((f64::from(p.x), f64::from(p.y)))
        }
    }
    pub fn escape() -> bool {
        down(27)
    }
    pub fn key(k: Key) -> bool {
        down(match k {
            Key::A => 65,
            Key::B => 66,
            Key::C => 67,
            Key::D => 68,
            Key::E => 69,
            Key::F => 70,
            Key::G => 71,
            Key::H => 72,
            Key::I => 73,
            Key::J => 74,
            Key::K => 75,
            Key::L => 76,
            Key::M => 77,
            Key::N => 78,
            Key::O => 79,
            Key::P => 80,
            Key::Q => 81,
            Key::R => 82,
            Key::S => 83,
            Key::T => 84,
            Key::U => 85,
            Key::V => 86,
            Key::W => 87,
            Key::X => 88,
            Key::Y => 89,
            Key::Z => 90,
            Key::Digit0 => 48,
            Key::Digit1 => 49,
            Key::Digit2 => 50,
            Key::Digit3 => 51,
            Key::Digit4 => 52,
            Key::Digit5 => 53,
            Key::Digit6 => 54,
            Key::Digit7 => 55,
            Key::Digit8 => 56,
            Key::Digit9 => 57,
            Key::Space => 32,
            Key::Enter => 13,
            Key::Tab => 9,
            Key::Backspace => 8,
            Key::LeftShift => 160,
            Key::RightShift => 161,
            Key::LeftCtrl => 162,
            Key::RightCtrl => 163,
            Key::LeftAlt => 164,
            Key::RightAlt => 165,
            Key::Up => 38,
            Key::Down => 40,
            Key::Left => 37,
            Key::Right => 39,
            Key::F1 => 112,
            Key::F2 => 113,
            Key::F3 => 114,
            Key::F4 => 115,
            Key::F5 => 116,
            Key::F6 => 117,
            Key::F7 => 118,
            Key::F8 => 119,
            Key::F9 => 120,
            Key::F10 => 121,
            Key::F11 => 122,
            Key::F12 => 123,
        })
    }
    pub fn button(b: MouseButton) -> bool {
        down(match b {
            MouseButton::Left => 1,
            MouseButton::Right => 2,
            MouseButton::Middle => 4,
            MouseButton::Back => 5,
            MouseButton::Forward => 6,
        })
    }
}
#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    unsafe extern "C" {
        fn pj_mac_desktop_cursor(x: *mut f64, y: *mut f64) -> i32;
        fn pj_mac_desktop_key(code: u16) -> i32;
        fn pj_mac_desktop_button(code: u32) -> i32;
    }
    use std::{ffi::c_void, marker::PhantomData, ptr::NonNull, rc::Rc};
    unsafe extern "C" {
        fn pj_mac_relative_open() -> *mut c_void;
        fn pj_mac_relative_sample(handle: *mut c_void, x: *mut i64, y: *mut i64) -> i32;
        fn pj_mac_relative_close(handle: *mut c_void);
    }
    pub struct RawMouse(NonNull<c_void>, PhantomData<Rc<()>>);
    impl RawMouse {
        pub fn open() -> Result<Self, String> {
            NonNull::new(unsafe { pj_mac_relative_open() })
                .map(|p| Self(p, PhantomData))
                .ok_or("Cannot open macOS relative mouse events. Check Input Monitoring.".into())
        }
        pub fn sample(&mut self) -> Result<(f64, f64), String> {
            let (mut x, mut y) = (0i64, 0i64);
            if unsafe { pj_mac_relative_sample(self.0.as_ptr(), &mut x, &mut y) } != 0 {
                return Err("Relative mouse event sampling failed; desktop input disarmed".into());
            }
            Ok((x as f64, y as f64))
        }
    }
    impl Drop for RawMouse {
        fn drop(&mut self) {
            unsafe { pj_mac_relative_close(self.0.as_ptr()) }
        }
    }
    fn down(code: u16) -> bool {
        unsafe { pj_mac_desktop_key(code) != 0 }
    }
    pub fn cursor() -> Result<(f64, f64), String> {
        let (mut x, mut y) = (0.0, 0.0);
        if unsafe { pj_mac_desktop_cursor(&mut x, &mut y) } == 0 {
            Ok((x, y))
        } else {
            Err("macOS Input Monitoring access or pointer sample unavailable".into())
        }
    }
    pub fn escape() -> bool {
        down(53)
    }
    // macOS key codes refer to physical positions on the ANSI keyboard.
    pub fn key(k: Key) -> bool {
        down(match k {
            Key::A => 0,
            Key::B => 11,
            Key::C => 8,
            Key::D => 2,
            Key::E => 14,
            Key::F => 3,
            Key::G => 5,
            Key::H => 4,
            Key::I => 34,
            Key::J => 38,
            Key::K => 40,
            Key::L => 37,
            Key::M => 46,
            Key::N => 45,
            Key::O => 31,
            Key::P => 35,
            Key::Q => 12,
            Key::R => 15,
            Key::S => 1,
            Key::T => 17,
            Key::U => 32,
            Key::V => 9,
            Key::W => 13,
            Key::X => 7,
            Key::Y => 16,
            Key::Z => 6,
            Key::Digit0 => 29,
            Key::Digit1 => 18,
            Key::Digit2 => 19,
            Key::Digit3 => 20,
            Key::Digit4 => 21,
            Key::Digit5 => 23,
            Key::Digit6 => 22,
            Key::Digit7 => 26,
            Key::Digit8 => 28,
            Key::Digit9 => 25,
            Key::Space => 49,
            Key::Enter => 36,
            Key::Tab => 48,
            Key::Backspace => 51,
            Key::LeftShift => 56,
            Key::RightShift => 60,
            Key::LeftCtrl => 59,
            Key::RightCtrl => 62,
            Key::LeftAlt => 58,
            Key::RightAlt => 61,
            Key::Up => 126,
            Key::Down => 125,
            Key::Left => 123,
            Key::Right => 124,
            Key::F1 => 122,
            Key::F2 => 120,
            Key::F3 => 99,
            Key::F4 => 118,
            Key::F5 => 96,
            Key::F6 => 97,
            Key::F7 => 98,
            Key::F8 => 100,
            Key::F9 => 101,
            Key::F10 => 109,
            Key::F11 => 103,
            Key::F12 => 111,
        })
    }
    pub fn button(b: MouseButton) -> bool {
        unsafe {
            pj_mac_desktop_button(match b {
                MouseButton::Left => 0,
                MouseButton::Right => 1,
                MouseButton::Middle => 2,
                MouseButton::Back => 3,
                MouseButton::Forward => 4,
            }) != 0
        }
    }
}
