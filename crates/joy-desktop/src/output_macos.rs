//! System-visible generic HID outputs. CoreHID on macOS 15+, IOKit on 13/14.
use joy_core::{State, generic_hid_report};
use libloading::Library;
use std::{
    ffi::{CStr, c_char},
    sync::OnceLock,
};
unsafe extern "C" {
    fn pj_mac_hid_check() -> i32;
    fn pj_mac_hid_create(count: u32) -> i32;
    fn pj_mac_hid_send(index: u32, report: *const u8, length: usize) -> i32;
    fn pj_mac_hid_close();
    fn pj_mac_hid_error() -> *const c_char;
    fn pj_mac_descriptor(length: *mut usize) -> *const u8;
    fn pj_mac_corehid_available() -> i32;
}
type Create = unsafe extern "C" fn(*const u8, usize, u32) -> i32;
type Send = unsafe extern "C" fn(u32, *const u8, usize) -> i32;
type Close = unsafe extern "C" fn() -> i32;
type Error = unsafe extern "C" fn(*mut u8, usize) -> usize;
type Feedback = unsafe extern "C" fn(u32) -> u32;
type ClearFeedback = unsafe extern "C" fn();
struct CoreApi {
    _library: Library,
    create: Create,
    send: Send,
    close: Close,
    error: Error,
    feedback: Feedback,
    clear_feedback: ClearFeedback,
}
static CORE: OnceLock<Result<CoreApi, String>> = OnceLock::new();
impl CoreApi {
    fn load() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let macos = exe.parent().ok_or("Invalid app bundle path")?;
        let contents = macos.parent().ok_or("Invalid app bundle path")?;
        if macos.file_name().and_then(|p| p.to_str()) != Some("MacOS")
            || contents.file_name().and_then(|p| p.to_str()) != Some("Contents")
        {
            return Err("CoreHID requires the packaged Portable Joy.app".into());
        }
        let path = contents.join("Frameworks/libPortableJoyCoreHID.dylib");
        let library = unsafe { Library::new(&path) }
            .map_err(|e| format!("CoreHID bridge {}: {e}", path.display()))?;
        unsafe {
            let abi = library
                .get::<unsafe extern "C" fn() -> u32>(b"pj_corehid_abi\0")
                .map_err(|e| e.to_string())?;
            if abi() != 3 {
                return Err("Unsupported CoreHID bridge ABI".into());
            }
            let create = *library
                .get(b"pj_corehid_create\0")
                .map_err(|e| e.to_string())?;
            let send = *library
                .get(b"pj_corehid_send\0")
                .map_err(|e| e.to_string())?;
            let close = *library
                .get(b"pj_corehid_close\0")
                .map_err(|e| e.to_string())?;
            let error = *library
                .get(b"pj_corehid_error\0")
                .map_err(|e| e.to_string())?;
            let feedback = *library
                .get(b"pj_corehid_feedback\0")
                .map_err(|e| e.to_string())?;
            let clear_feedback = *library
                .get(b"pj_corehid_clear_feedback\0")
                .map_err(|e| e.to_string())?;
            Ok(Self {
                _library: library,
                create,
                send,
                close,
                error,
                feedback,
                clear_feedback,
            })
        }
    }
    fn failure(&self, operation: &str) -> String {
        let mut buf = [0u8; 1024];
        let len = unsafe { (self.error)(buf.as_mut_ptr(), buf.len()) };
        format!(
            "CoreHID {operation}: {}. Check virtual HID authorization.",
            String::from_utf8_lossy(&buf[..len.min(buf.len())])
        )
    }
}
fn modern() -> bool {
    unsafe { pj_mac_corehid_available() != 0 }
}
fn core() -> Result<&'static CoreApi, String> {
    CORE.get_or_init(CoreApi::load)
        .as_ref()
        .map_err(Clone::clone)
}
fn legacy_error() -> String {
    unsafe {
        CStr::from_ptr(pj_mac_hid_error())
            .to_string_lossy()
            .into_owned()
    }
}
#[derive(Clone, Copy)]
enum Backend {
    Core(&'static CoreApi),
    Legacy,
}
pub fn backend_name() -> &'static str {
    if modern() { "CoreHID" } else { "IOKit" }
}
pub struct Outputs {
    backend: Backend,
    last: [Option<State>; 4],
    count: usize,
    poisoned: bool,
}
impl Outputs {
    pub fn check() -> Result<(), String> {
        if modern() {
            core().map(|_| ())
        } else if unsafe { pj_mac_hid_check() } == 0 {
            Ok(())
        } else {
            Err(legacy_error())
        }
    }
    pub fn create(count: u8) -> Result<Self, String> {
        let backend = if modern() {
            let api = core()?;
            let mut len = 0;
            let ptr = unsafe { pj_mac_descriptor(&mut len) };
            let code = unsafe { (api.create)(ptr, len, u32::from(count)) };
            if code != 0 {
                let error = api.failure("create");
                if code == -2 {
                    return Err(format!("FATAL_OUTPUT_TIMEOUT: {error}"));
                }
                return Err(error);
            }
            Backend::Core(api)
        } else {
            if unsafe { pj_mac_hid_create(u32::from(count)) } != 0 {
                return Err(legacy_error());
            }
            Backend::Legacy
        };
        Ok(Self {
            backend,
            last: [Some(State::default()); 4],
            count: usize::from(count),
            poisoned: false,
        })
    }
    pub fn clear_feedback(&self) {
        if !self.poisoned
            && let Backend::Core(api) = self.backend
        {
            unsafe { (api.clear_feedback)() };
        }
    }
    pub fn feedback_supported(&self) -> bool {
        matches!(self.backend, Backend::Core(_)) && !self.poisoned
    }
    pub fn feedback(&self) -> [joy_core::device_engine::Rumble; 4] {
        use joy_core::device_engine::Rumble;
        std::array::from_fn(|i| {
            if i >= self.count || self.poisoned {
                return Rumble::default();
            }
            match self.backend {
                Backend::Core(api) => {
                    let value = unsafe { (api.feedback)(i as u32) };
                    Rumble {
                        low: value as u16,
                        high: (value >> 16) as u16,
                    }
                }
                Backend::Legacy => Rumble::default(),
            }
        })
    }
    pub fn force_neutral(&mut self) -> Result<u8, String> {
        self.last.fill(None);
        self.send([State::default(); 4])
    }
    pub fn close_checked(mut self) -> Result<&'static str, String> {
        if self.poisoned {
            return Err("CoreHID worker cannot be reused".into());
        }
        self.poisoned = true; // Prevent Drop from calling close a second time.
        match self.backend {
            Backend::Core(api) => {
                let code = unsafe { (api.close)() };
                if code != 0 {
                    return Err(api.failure("close"));
                }
                Ok("backend_acknowledged")
            }
            Backend::Legacy => {
                unsafe { pj_mac_hid_close() };
                Ok("requested")
            }
        }
    }
    pub fn send(&mut self, states: [State; 4]) -> Result<u8, String> {
        if self.poisoned {
            return Err("FATAL_OUTPUT_TIMEOUT: CoreHID worker cannot be reused".into());
        }
        let mut sent = 0;
        for (i, state) in states.into_iter().take(self.count).enumerate() {
            if self.last[i] == Some(state) {
                continue;
            }
            let report = generic_hid_report(state);
            match self.backend {
                Backend::Core(api) => {
                    let code = unsafe { (api.send)(i as u32, report.as_ptr(), report.len()) };
                    if code != 0 {
                        let error = api.failure("submit");
                        if code == -2 {
                            self.poisoned = true;
                            return Err(format!("FATAL_OUTPUT_TIMEOUT: {error}"));
                        }
                        return Err(error);
                    }
                }
                Backend::Legacy => {
                    if unsafe { pj_mac_hid_send(i as u32, report.as_ptr(), report.len()) } != 0 {
                        return Err(legacy_error());
                    }
                }
            }
            self.last[i] = Some(state);
            sent += 1;
        }
        Ok(sent)
    }
}
impl Drop for Outputs {
    fn drop(&mut self) {
        if self.poisoned {
            return;
        }
        match self.backend {
            Backend::Core(api) => {
                unsafe { (api.close)() };
            }
            Backend::Legacy => unsafe { pj_mac_hid_close() },
        }
    }
}
