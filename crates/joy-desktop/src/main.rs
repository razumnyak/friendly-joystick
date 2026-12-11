#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, target_os = "macos"))]
mod advanced_ui;
mod config_cli;
#[cfg(any(windows, target_os = "macos"))]
mod desktop;
#[cfg(any(windows, target_os = "macos"))]
mod desktop_input;
#[cfg(any(windows, target_os = "macos"))]
mod devices;
#[cfg(any(windows, target_os = "macos"))]
mod diagnostics;
#[cfg(any(windows, target_os = "macos"))]
mod input;
#[cfg(any(windows, target_os = "macos"))]
mod instance;
#[cfg(any(windows, target_os = "macos"))]
mod instrument;
#[cfg(windows)]
mod isolation_windows;
#[cfg(any(test, windows, target_os = "macos"))]
mod locale;
#[cfg(target_os = "macos")]
mod macos_identity;
#[cfg(any(test, windows, target_os = "macos"))]
mod navigation;
#[cfg(any(windows, target_os = "macos"))]
mod output;
#[cfg(any(windows, target_os = "macos"))]
mod overlay;
#[cfg(any(test, windows, target_os = "macos"))]
mod protocol;
#[cfg(any(test, windows, target_os = "macos"))]
mod settings_io;
#[cfg(any(windows, target_os = "macos"))]
mod tray;
#[cfg(any(windows, target_os = "macos"))]
mod universal_ui;
#[cfg(windows)]
mod windows_identity;
#[cfg(any(windows, target_os = "macos"))]
mod worker;

#[cfg(any(windows, target_os = "macos"))]
fn main() {
    if config_cli::dispatch() {
        return;
    }
    if diagnostics::dispatch() {
        return;
    }
    #[cfg(target_os = "macos")]
    if std::env::args().any(|arg| arg == "--inspect-virtual") {
        match macos_identity::probe_outputs() {
            Ok(report) => println!("{report}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    #[cfg(target_os = "macos")]
    if std::env::args().any(|arg| arg == "--mac-permissions") {
        println!("{}", macos_identity::permission_status());
        return;
    }
    if std::env::args().any(|arg| arg == "--list-devices") {
        match devices::Inventory::new(false).and_then(|mut i| i.scan()) {
            Ok(list) => {
                let _ = protocol::write_message(std::io::stdout().lock(), &list);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if std::env::args().any(|arg| arg == "--worker") {
        if let Err(error) = worker::run() {
            let _ =
                protocol::write_message(std::io::stdout().lock(), &protocol::Event::Fatal(error));
            std::process::exit(1);
        }
    } else {
        let _guard = match instance::Instance::acquire() {
            Ok(g) => g,
            Err(e) => {
                show_error(&e);
                return;
            }
        };
        if let Err(error) = desktop::run() {
            // Release is a GUI subsystem binary; keep startup errors discoverable.
            if let Ok(dir) = desktop::config_dir() {
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(dir.join("startup-error.txt"), error.to_string());
            }
            show_error(&error.to_string());
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

#[cfg(windows)]
fn show_error(error: &str) {
    let msg: Vec<u16> = error.encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = "Portable Joy".encode_utf16().chain(Some(0)).collect();
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
            std::ptr::null_mut(),
            msg.as_ptr(),
            title.as_ptr(),
            windows_sys::Win32::UI::WindowsAndMessaging::MB_OK
                | windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
        );
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    if !config_cli::dispatch() {
        eprintln!(
            "Portable Joy targets Windows and experimental macOS. Run cargo test -p joy-core on other systems."
        );
    }
}

#[cfg(target_os = "macos")]
fn show_error(error: &str) {
    unsafe extern "C" {
        fn pj_mac_alert(message: *const u8, length: usize);
    }
    unsafe {
        pj_mac_alert(error.as_ptr(), error.len());
    }
}
