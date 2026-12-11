use joy_core::{State, device_engine::Rumble};
use libloading::{
    Library,
    os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library as WinLibrary},
};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
};
const EMBEDDED_BRIDGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bridge.dll"));
use std::sync::OnceLock;

type Abi = unsafe extern "C" fn() -> u32;
type DriverStatus = unsafe extern "C" fn() -> i32;
type Create = unsafe extern "C" fn(u32) -> i32;
type Send = unsafe extern "C" fn(u32, i16, i16, i16, i16, u8, u8, u16) -> i32;
type Feedback = unsafe extern "C" fn(u32) -> u32;
type Close = unsafe extern "C" fn();
type CloseChecked = unsafe extern "C" fn() -> i32;
type Error = unsafe extern "C" fn(*mut u8, u32) -> u32;

struct Api {
    // NativeAOT libraries must remain loaded for the process lifetime.
    _library: &'static Library,
    create: Create,
    driver_status: Option<DriverStatus>,
    send: Send,
    close: Close,
    close_checked: Option<CloseChecked>,
    feedback: Feedback,
    clear_feedback: Close,
    error: Error,
}
static API: OnceLock<Result<Api, String>> = OnceLock::new();
impl Api {
    fn load() -> Result<Self, String> {
        let (path, _lock) = bridge_path()?;
        // Only the embedded or adjacent development DLL is accepted. Resolve dependencies in System32.
        let library =
            unsafe { WinLibrary::load_with_flags(&path, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .map_err(|e| format!("Cannot load HIDMaestro bridge {}: {e}", path.display()))?;
        let library: &'static Library = Box::leak(Box::new(library.into()));
        unsafe {
            let abi = *library
                .get::<Abi>(b"pj_hm_abi\0")
                .map_err(|e| e.to_string())?;
            if abi() != 3 {
                return Err("Unsupported HIDMaestro bridge ABI".into());
            }
            let create = *library
                .get::<Create>(b"pj_hm_create\0")
                .map_err(|e| e.to_string())?;
            let send = *library
                .get::<Send>(b"pj_hm_send\0")
                .map_err(|e| e.to_string())?;
            let close = *library
                .get::<Close>(b"pj_hm_close\0")
                .map_err(|e| e.to_string())?;
            let close_checked = library
                .get::<CloseChecked>(b"pj_hm_close_checked\0")
                .ok()
                .map(|s| *s);
            let error = *library
                .get::<Error>(b"pj_hm_error\0")
                .map_err(|e| e.to_string())?;
            let feedback = *library
                .get::<Feedback>(b"pj_hm_feedback\0")
                .map_err(|e| e.to_string())?;
            let clear_feedback = *library
                .get::<Close>(b"pj_hm_clear_feedback\0")
                .map_err(|e| e.to_string())?;
            let driver_status = library
                .get::<DriverStatus>(b"pj_hm_driver_status\0")
                .ok()
                .map(|s| *s);
            Ok(Self {
                _library: library,
                create,
                driver_status,
                send,
                close,
                close_checked,
                error,
                feedback,
                clear_feedback,
            })
        }
    }
    fn failure(&self, operation: &str) -> String {
        let mut buffer = [0u8; 2048];
        let len = unsafe { (self.error)(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        format!(
            "{operation}: {}",
            String::from_utf8_lossy(&buffer[..len.min(buffer.len())])
        )
    }
}

/// Windows virtual-output adapter. All operations run on the SDL worker thread.
pub struct Outputs {
    api: &'static Api,
    last: [Option<State>; 4],
    count: usize,
    closed: bool,
}
impl Outputs {
    pub fn check() -> Result<(), String> {
        API.get_or_init(Api::load)
            .as_ref()
            .map(|_| ())
            .map_err(Clone::clone)
    }
    pub fn driver_status() -> Result<Option<bool>, String> {
        let api = API.get_or_init(Api::load).as_ref().map_err(Clone::clone)?;
        let Some(probe) = api.driver_status else {
            return Ok(None);
        };
        match unsafe { probe() } {
            1 => Ok(Some(true)),
            0 => Ok(Some(false)),
            _ => Err(api.failure("HIDMaestro driver probe")),
        }
    }
    pub fn create(count: u8) -> Result<Self, String> {
        let api = API.get_or_init(Api::load).as_ref().map_err(Clone::clone)?;
        if unsafe { (api.create)(u32::from(count)) } != 0 {
            return Err(api.failure("HIDMaestro create"));
        }
        Ok(Self {
            api,
            last: [Some(State::default()); 4],
            count: usize::from(count),
            closed: false,
        })
    }
    pub fn clear_feedback(&self) {
        unsafe { (self.api.clear_feedback)() }
    }
    pub fn feedback_supported(&self) -> bool {
        true
    }
    pub fn feedback(&self) -> [Rumble; 4] {
        std::array::from_fn(|i| {
            let v = unsafe { (self.api.feedback)(i as u32) };
            Rumble {
                low: v as u16,
                high: (v >> 16) as u16,
            }
        })
    }
    pub fn force_neutral(&mut self) -> Result<u8, String> {
        self.last.fill(None);
        self.send([State::default(); 4])
    }
    pub fn close_checked(mut self) -> Result<&'static str, String> {
        self.closed = true;
        if let Some(close) = self.api.close_checked {
            if unsafe { close() } != 0 {
                return Err(self.api.failure("HIDMaestro close"));
            }
            Ok("backend_acknowledged")
        } else {
            unsafe { (self.api.close)() };
            Ok("requested")
        }
    }
    pub fn send(&mut self, states: [State; 4]) -> Result<u8, String> {
        let mut sent = 0;
        for (i, s) in states.into_iter().take(self.count).enumerate() {
            if self.last[i] == Some(s) {
                continue;
            }
            let result = unsafe {
                (self.api.send)(
                    i as u32,
                    s.axes[0],
                    s.axes[1],
                    s.axes[2],
                    s.axes[3],
                    s.triggers[0],
                    s.triggers[1],
                    s.buttons,
                )
            };
            if result != 0 {
                return Err(self.api.failure(&format!("P{} submit", i + 1)));
            }
            self.last[i] = Some(s);
            sent += 1;
        }
        Ok(sent)
    }
}
impl Drop for Outputs {
    fn drop(&mut self) {
        if !self.closed {
            unsafe { (self.api.close)() };
        }
    }
}

fn bridge_path() -> Result<(PathBuf, Option<File>), String> {
    if EMBEDDED_BRIDGE.is_empty() {
        // Development builds may explicitly provide the sidecar beside the EXE.
        return Ok((
            std::env::current_exe()
                .map_err(|e| e.to_string())?
                .with_file_name("portable_joy_hidmaestro.dll"),
            None,
        ));
    }
    let dir = std::env::var_os("PJ_BRIDGE_DIR")
        .map(PathBuf::from)
        .ok_or("Missing private bridge extraction directory")?;
    if !dir.is_absolute() {
        return Err("Bridge extraction directory must be absolute".into());
    }
    let path = dir.join("portable_joy_hidmaestro.dll");
    // Never overwrite a file at this path. The parent creates a fresh random directory.
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&path)
        .map_err(|e| format!("Bridge extraction: {e}"))?;
    f.write_all(EMBEDDED_BRIDGE)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    // Compare the exact embedded bytes while holding a read handle denying writes/deletion.
    let mut lock = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .map_err(|e| e.to_string())?;
    if lock.metadata().map_err(|e| e.to_string())?.len() != EMBEDDED_BRIDGE.len() as u64 {
        return Err("Bridge size mismatch".into());
    }
    let mut bytes = Vec::with_capacity(EMBEDDED_BRIDGE.len());
    lock.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.as_slice() != EMBEDDED_BRIDGE {
        return Err("Extracted bridge does not match the executable".into());
    }
    Ok((path, Some(lock)))
}
