use std::{
    fs::{self, File, OpenOptions},
    os::fd::AsRawFd,
    os::unix::fs::OpenOptionsExt,
};
pub struct Instance {
    _file: File,
}
impl Instance {
    pub fn acquire() -> Result<Self, String> {
        let dir = crate::desktop::config_dir()?;
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(dir.join("desktop.lock"))
            .map_err(|e| e.to_string())?;
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(format!(
                "Cannot acquire desktop lock: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(Self { _file: file })
    }
}
