use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
    System::Threading::CreateMutexW,
};
pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire() -> Result<Self, String> {
        let name: Vec<u16> = "Local\\PortableJoy.Desktop.v1"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            let error = GetLastError();
            if h.is_null() {
                return Err(format!("CreateMutex failed: {error}"));
            }
            if error == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                return Err(
                    "Portable Joy is already running. Open it from the system tray.".into(),
                );
            }
            Ok(Self(h))
        }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
