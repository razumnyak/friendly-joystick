//! HidHide diagnostics and explicitly requested process-lifetime isolation. No persistent writes.
use windows_sys::Win32::{
    Foundation::{ERROR_SERVICE_DOES_NOT_EXIST, GetLastError},
    System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT,
        SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS, SERVICE_STOPPED,
    },
};

fn service_status() -> String {
    // The service manager and service handles are closed on every path.
    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if manager.is_null() {
            return format!(
                "HidHide status unavailable (Windows error {})",
                GetLastError()
            );
        }
        let name: Vec<u16> = "HidHide".encode_utf16().chain(Some(0)).collect();
        let service = OpenServiceW(manager, name.as_ptr(), SERVICE_QUERY_STATUS);
        if service.is_null() {
            let error = GetLastError();
            CloseServiceHandle(manager);
            return if error == ERROR_SERVICE_DOES_NOT_EXIST {
                "HidHide service not installed".into()
            } else {
                format!("HidHide status unavailable (Windows error {error})")
            };
        }
        let mut state: SERVICE_STATUS = std::mem::zeroed();
        let result = if QueryServiceStatus(service, &mut state) == 0 {
            format!(
                "HidHide status unavailable (Windows error {})",
                GetLastError()
            )
        } else {
            match state.dwCurrentState {
                SERVICE_RUNNING => "HidHide service running".into(),
                SERVICE_STOPPED => "HidHide service stopped".into(),
                other => format!("HidHide service state: {other}"),
            }
        };
        CloseServiceHandle(service);
        CloseServiceHandle(manager);
        result
    }
}

use windows_sys::Win32::{
    Foundation::{CloseHandle, GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    },
    System::{
        IO::DeviceIoControl, ProcessStatus::GetProcessImageFileNameW, Threading::GetCurrentProcess,
    },
};

// Public HidHide IOCTL contract. The session functions are not present in all releases.
const fn ioctl(function: u32) -> u32 {
    (32769 << 16) | (1 << 14) | (function << 2)
}
const GET_ALLOW: u32 = ioctl(2048);
const GET_BLOCK: u32 = ioctl(2050);
const GET_ACTIVE: u32 = ioctl(2052);
const GET_INVERSE: u32 = ioctl(2054);
const ADD_SESSION: u32 = ioctl(2056);
const CLEAR_SESSION: u32 = ioctl(2057);
const MAX_LIST: usize = 1024 * 1024;

struct Control(HANDLE);
impl Control {
    fn open() -> Result<Self, String> {
        let path: Vec<u16> = r"\\.\HidHide".encode_utf16().chain(Some(0)).collect();
        let h = unsafe {
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(format!(
                "HidHide control device: Windows error {}",
                unsafe { GetLastError() }
            ));
        }
        Ok(Self(h))
    }
    fn call(&self, code: u32, input: &[u8], output: &mut [u8]) -> Result<usize, String> {
        let mut returned = 0;
        let ok = unsafe {
            DeviceIoControl(
                self.0,
                code,
                if input.is_empty() {
                    std::ptr::null()
                } else {
                    input.as_ptr().cast()
                },
                input.len() as u32,
                if output.is_empty() {
                    std::ptr::null_mut()
                } else {
                    output.as_mut_ptr().cast()
                },
                output.len() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(format!(
                "HidHide request 0x{code:08x}: Windows error {}",
                unsafe { GetLastError() }
            ));
        }
        if returned as usize > output.len() {
            return Err("Invalid HidHide response length".into());
        }
        Ok(returned as usize)
    }
    fn flag(&self, code: u32) -> Result<bool, String> {
        let mut data = [0u8; 1];
        if self.call(code, &[], &mut data)? != 1 || data[0] > 1 {
            return Err("Invalid HidHide flag".into());
        }
        Ok(data[0] != 0)
    }
    fn list(&self, code: u32) -> Result<Vec<String>, String> {
        // A bounded output buffer avoids an unreliable size-only probe and unbounded allocation.
        let mut data = vec![0u8; MAX_LIST];
        let size = self.call(code, &[], &mut data)?;
        decode_multi_sz(&data[..size])
    }
}
impl Drop for Control {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn decode_multi_sz(data: &[u8]) -> Result<Vec<String>, String> {
    if data.len() % 2 != 0 || data.len() < 2 {
        return Err("Invalid HidHide MULTI_SZ length".into());
    }
    let words: Vec<u16> = data
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    if words == [0] || words == [0, 0] {
        return Ok(vec![]);
    }
    if !words.ends_with(&[0, 0]) {
        return Err("Unterminated HidHide list".into());
    }
    let mut result = Vec::new();
    for part in words[..words.len() - 2].split(|v| *v == 0) {
        if part.is_empty() {
            return Err("Invalid empty HidHide list entry".into());
        }
        result.push(String::from_utf16(part).map_err(|_| "Invalid HidHide UTF-16")?);
    }
    Ok(result)
}
fn encode_multi_sz(ids: &[String]) -> Result<Vec<u8>, String> {
    if ids.is_empty() {
        return Err("No selected interfaces".into());
    }
    let mut data = Vec::new();
    for id in ids {
        if id.is_empty() || id.contains('\0') {
            return Err("Invalid interface ID".into());
        }
        for ch in id.encode_utf16().chain(Some(0)) {
            data.extend(ch.to_le_bytes());
        }
    }
    data.extend([0, 0]);
    Ok(data)
}
fn image_name() -> Result<String, String> {
    let mut buf = vec![0u16; 32768];
    let count = unsafe {
        GetProcessImageFileNameW(GetCurrentProcess(), buf.as_mut_ptr(), buf.len() as u32)
    } as usize;
    if count == 0 || count >= buf.len() {
        return Err("Cannot identify the current executable for HidHide".into());
    }
    String::from_utf16(&buf[..count]).map_err(|_| "Invalid executable path".into())
}
struct Settings {
    active: bool,
    inverse: bool,
    allowed: bool,
    blocked: Vec<String>,
}
impl Settings {
    fn read(control: &Control) -> Result<Self, String> {
        let active = control.flag(GET_ACTIVE)?;
        let inverse = control.flag(GET_INVERSE)?;
        let image = image_name()?;
        let allow = control.list(GET_ALLOW)?;
        let listed = allow.iter().any(|path| path.eq_ignore_ascii_case(&image));
        Ok(Self {
            active,
            inverse,
            allowed: if inverse { !listed } else { listed },
            blocked: control.list(GET_BLOCK)?,
        })
    }
}
pub fn status() -> String {
    let service = service_status();
    match Control::open().and_then(|c| Settings::read(&c)) {
        Ok(s) => format!(
            "{service}\nHiding: {} | Allow-list: {} | This executable: {} | Persistent hidden interfaces: {}",
            if s.active { "On" } else { "Off" },
            if s.inverse { "Inverse" } else { "Normal" },
            if s.allowed { "Allowed" } else { "Blocked" },
            s.blocked.len()
        ),
        Err(e) => format!("{service}\nConfiguration unavailable: {e}"),
    }
}

/// Check the persistent list without writing any driver settings.
pub fn persistent_coverage(ids: &[String]) -> Result<(usize, usize), String> {
    let settings = Settings::read(&Control::open()?)?;
    if !settings.active {
        return Err("HidHide hiding is off".into());
    }
    if !settings.allowed {
        return Err("Portable Joy is not allowed to read hidden devices".into());
    }
    let covered = ids
        .iter()
        .filter(|id| {
            settings
                .blocked
                .iter()
                .any(|entry| entry.eq_ignore_ascii_case(id))
        })
        .count();
    Ok((covered, ids.len()))
}

/// Owned by the worker. The driver removes session entries at process exit.
/// No automatic activation or fallback to persistent settings.
pub struct Session {
    control: Control,
    ids: Vec<String>,
}
#[derive(Debug)]
pub enum StartError {
    Rejected(String),
    Cleanup(String),
}
impl From<String> for StartError {
    fn from(error: String) -> Self {
        Self::Rejected(error)
    }
}
impl Session {
    pub fn start(ids: Vec<String>) -> Result<Self, StartError> {
        let control = Control::open()?;
        let settings = Settings::read(&control)?;
        if !settings.active {
            return Err(StartError::Rejected(
                "Enable hiding in the HidHide configuration client first".into(),
            ));
        }
        if settings.inverse || !settings.allowed {
            return Err(StartError::Rejected(
                "Session hiding requires a normal allow-list containing this executable".into(),
            ));
        }
        // Preflight the optional API before adding entries. An unsupported driver returns an error.
        control.call(CLEAR_SESSION, &[], &mut [])?;
        let payload = encode_multi_sz(&ids)?;
        let mut session = Self { control, ids };
        if let Err(error) = session.control.call(ADD_SESSION, &payload, &mut []) {
            // A failed add must not leave a partial list. Process exit is the final safeguard.
            session
                .clear()
                .map_err(|e| StartError::Cleanup(format!("{error}; cleanup: {e}")))?;
            return Err(StartError::Rejected(error));
        }
        Ok(session)
    }
    pub fn ids(&self) -> &[String] {
        &self.ids
    }
    pub fn still_valid(&self) -> Result<(), String> {
        let settings = Settings::read(&self.control)?;
        if !settings.active || settings.inverse || !settings.allowed {
            return Err("HidHide configuration changed during this session".into());
        }
        Ok(())
    }
    pub fn clear(&mut self) -> Result<(), String> {
        if !self.ids.is_empty() {
            self.control.call(CLEAR_SESSION, &[], &mut [])?;
            self.ids.clear();
        }
        Ok(())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multi_sz_roundtrip() {
        let ids = vec![
            r"HID\VID_054C&PID_0CE6\1".into(),
            r"HID\VID_045E&PID_02FD\2".into(),
        ];
        assert_eq!(
            decode_multi_sz(&encode_multi_sz(&ids).unwrap()).unwrap(),
            ids
        );
    }
    #[test]
    fn rejects_malformed_lists() {
        assert!(decode_multi_sz(&[1]).is_err());
        assert!(decode_multi_sz(&[65, 0, 0, 0]).is_err());
        assert!(decode_multi_sz(&[0, 0, 65, 0, 0, 0, 0, 0]).is_err());
        assert!(decode_multi_sz(&[0, 0]).unwrap().is_empty());
    }
    #[test]
    fn rejects_empty_or_nul_id() {
        assert!(encode_multi_sz(&[]).is_err());
        assert!(encode_multi_sz(&["a\0b".into()]).is_err());
    }
}
