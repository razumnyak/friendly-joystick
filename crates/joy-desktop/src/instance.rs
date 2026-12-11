#[cfg(windows)]
#[path = "instance_windows.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "instance_macos.rs"]
mod platform;
pub use platform::*;
