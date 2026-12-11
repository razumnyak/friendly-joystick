#[cfg(windows)]
#[path = "output_windows.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "output_macos.rs"]
mod platform;
pub use platform::*;
