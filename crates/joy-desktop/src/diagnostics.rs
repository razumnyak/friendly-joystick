//! Read-only diagnostics and a separate opt-in neutral output probe.
use joy_core::config_tools;
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn result_status(result: Result<(), String>) -> Value {
    match result {
        Ok(()) => json!({"status":"ok"}),
        Err(error) => json!({"status":"error","error":error}),
    }
}

fn native_report() -> Value {
    let bridge = result_status(crate::output::Outputs::check());
    #[cfg(windows)]
    let platform = json!({
        "driver": match crate::output::Outputs::driver_status() {
            Ok(Some(true)) => json!({"status":"reported_installed"}),
            Ok(Some(false)) => json!({"status":"reported_missing"}),
            Ok(None) => json!({"status":"unavailable"}),
            Err(error) => json!({"status":"error","error":error}),
        },
        "hidhide":crate::isolation_windows::status(),
    });
    #[cfg(target_os = "macos")]
    let platform = json!({"permissions":crate::macos_identity::permission_status(),"backend":crate::output::backend_name()});
    // Count devices only. Do not export names, serials, paths or input samples.
    let inventory = match crate::devices::Inventory::new(false).and_then(|mut inv| inv.scan()) {
        Ok(devices) => json!({"status":"ok","count":devices.len()}),
        Err(_) => json!({"status":"error"}),
    };
    json!({"bridge":bridge,"platform":platform,"inventory":inventory})
}

// All native calls run in a child. The parent owns the deadline and extraction directory.
fn bounded_probe(command: &str, args: &[&str], timeout: Duration) -> Result<Value, String> {
    let dir = tempfile::Builder::new()
        .prefix("portable-joy-diagnostic-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let result_path = dir.path().join("native.json");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .arg(command)
        .arg(&result_path)
        .args(args)
        .env("PJ_BRIDGE_DIR", dir.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(status)) => return Err(format!("Native diagnostic exited: {status}")),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Native diagnostic timed out".into());
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.to_string());
            }
        }
    }
    serde_json::from_slice(&config_tools::read(&result_path)?).map_err(|e| e.to_string())
}

fn probe() -> Result<Value, String> {
    bounded_probe("--diagnostic-probe", &[], Duration::from_secs(15))
}

pub fn check_bridge() -> Result<(), String> {
    let result = bounded_probe("--bridge-probe", &[], Duration::from_secs(15))?;
    if result["status"] == "ok" {
        Ok(())
    } else {
        Err(result["error"]
            .as_str()
            .unwrap_or("Invalid bridge probe report")
            .to_owned())
    }
}

#[cfg(target_os = "macos")]
fn observe() -> Value {
    match bounded_probe("--output-observe", &[], Duration::from_secs(4)) {
        Ok(value) => value,
        Err(error) => json!({"status":"error","error":error}),
    }
}

// Explicit hardware probe. No physical input, routing, rumble, or hiding.
#[cfg(target_os = "macos")]
fn feedback_probe(outputs: &crate::output::Outputs, count: u8) -> Value {
    use joy_core::device_engine::Rumble;
    if !outputs.feedback_supported() {
        return json!({"status":"error","error":"CoreHID feedback unavailable"});
    }
    unsafe extern "C" {
        fn pj_mac_feedback_probe(slot: u32, low: u16, high: u16) -> i32;
    }
    let expected = Rumble {
        low: 0x1234,
        high: 0x5678,
    };
    let mut verified = 0u8;
    for slot in 1..=count {
        outputs.clear_feedback();
        let code = unsafe { pj_mac_feedback_probe(u32::from(slot), expected.low, expected.high) };
        if code != 0 {
            return json!({"status":"error","verified_mask":verified,"client_code":code});
        }
        let sample = outputs.feedback();
        if sample[usize::from(slot - 1)] != expected
            || sample
                .iter()
                .enumerate()
                .any(|(i, value)| i != usize::from(slot - 1) && !value.silent())
        {
            return json!({"status":"error","verified_mask":verified,"error":"Feedback value or slot isolation mismatch"});
        }
        verified |= 1 << (slot - 1);
    }
    thread::sleep(Duration::from_millis(1100));
    if outputs.feedback().iter().any(|value| !value.silent()) {
        return json!({"status":"error","verified_mask":verified,"error":"Feedback did not expire"});
    }
    json!({"status":"ok","verified_mask":verified,"expiry_verified":true,"limits":"Custom output report only. No physical controllers or standard game rumble tested."})
}

fn output_probe(count: u8, test_feedback: bool) -> Value {
    let _instance = match crate::instance::Instance::acquire() {
        Ok(instance) => instance,
        Err(error) => return json!({"status":"error","stage":"instance","error":error}),
    };
    #[cfg(target_os = "macos")]
    let before = observe();
    // If our markers are already visible, refuse to attribute them to this run.
    #[cfg(target_os = "macos")]
    if before["iokit_mask"].as_u64().unwrap_or(0) != 0
        || before["sdl_mask"].as_u64().unwrap_or(0) != 0
    {
        return json!({"status":"error","stage":"baseline","before":before,"error":"Portable Joy virtual markers already observed"});
    }
    #[cfg(windows)]
    if test_feedback {
        return json!({"status":"error","error":"Custom feedback probe requires macOS CoreHID"});
    }
    #[cfg(target_os = "macos")]
    if test_feedback
        && (crate::output::backend_name() != "CoreHID" || before["iokit_mask"].as_u64() != Some(0))
    {
        return json!({"status":"error","stage":"baseline","before":before,"error":"Feedback probe requires CoreHID and a verified empty IOKit baseline"});
    }
    let mut outputs = match crate::output::Outputs::create(count) {
        Ok(outputs) => outputs,
        Err(error) => return json!({"status":"error","stage":"create","error":error}),
    };
    let sent = match outputs.force_neutral() {
        Ok(sent) if sent == count => sent,
        Ok(_) => {
            return json!({"status":"error","stage":"neutral","error":"Unexpected neutral report count"});
        }
        Err(error) => return json!({"status":"error","stage":"neutral","error":error}),
    };
    #[cfg(target_os = "macos")]
    let during = {
        thread::sleep(Duration::from_millis(400));
        observe()
    };
    #[cfg(target_os = "macos")]
    let feedback = if test_feedback {
        Some(feedback_probe(&outputs, count))
    } else {
        None
    };
    let close = match outputs.close_checked() {
        Ok(status) => status,
        Err(error) => return json!({"status":"error","stage":"close","error":error}),
    };
    #[allow(unused_mut)]
    let mut result = json!({"status":"ok","created":count,"neutral_reports":sent,"close":close,
        "limits":"No gameplay input submitted. A successful call does not establish external input delivery, device removal, isolation or vibration."});
    #[cfg(target_os = "macos")]
    {
        thread::sleep(Duration::from_millis(400));
        result["visibility"] = json!({"before":before,"during":during,"after":observe()});
        if let Some(feedback) = feedback {
            if feedback["status"] != "ok" {
                result["status"] = "error".into();
                result["stage"] = "feedback".into();
            }
            result["feedback"] = feedback;
        }
    }
    result
}

fn report() -> Value {
    let config = match crate::desktop::config_dir() {
        Ok(dir) => {
            let path = dir.join("config.json");
            match path.try_exists() {
                Ok(false) => json!({"status":"defaults"}),
                Ok(true) => {
                    match config_tools::read(&path).and_then(|bytes| config_tools::parse(&bytes)) {
                        Ok(m) if m.source_format == "rust" => {
                            json!({"status":"ok","schema_version":m.config.version,"output_count":m.config.universal.output_count})
                        }
                        Ok(_) => json!({"status":"legacy_requires_import"}),
                        Err(_) => json!({"status":"invalid"}),
                    }
                }
                Err(_) => json!({"status":"unavailable"}),
            }
        }
        Err(_) => json!({"status":"unavailable"}),
    };
    json!({"version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "config":config,"preferences_valid":crate::desktop::check_preferences().is_ok(),
        "native":match probe(){Ok(value)=>value,Err(error)=>json!({"status":"error","error":error})},
        "limits":"No virtual controllers created. Driver detection and bridge loading do not establish output compatibility. Review errors for local paths before sharing."})
}

fn write_report(path: &Path, value: &Value) -> Result<(), String> {
    serde_json::to_vec_pretty(value)
        .map_err(|e| e.to_string())
        .and_then(|bytes| config_tools::write_new(path, &bytes))
}

fn fail(error: &str, code: i32) -> ! {
    eprintln!("{error}");
    std::process::exit(code);
}

pub fn dispatch() -> bool {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(command) = args.first().and_then(|s| s.to_str()) else {
        return false;
    };
    if matches!(command, "--check-output" | "--check-bridge") {
        if args.len() != 1 {
            fail("Unexpected bridge check arguments", 2);
        }
        if let Err(error) = check_bridge() {
            fail(&error, 1);
        }
        return true;
    }
    if matches!(command, "--probe-output" | "--probe-feedback") {
        let test_feedback = command == "--probe-feedback";
        if test_feedback && !cfg!(target_os = "macos") {
            fail("Custom feedback probe requires macOS CoreHID", 2);
        }
        if args.len() != 3 {
            fail("Expected output count (2–4) and a new report path", 2);
        }
        let count = args[1]
            .to_str()
            .filter(|s| matches!(*s, "2" | "3" | "4"))
            .unwrap_or_else(|| fail("Expected output count (2–4)", 2));
        let path = Path::new(&args[2]);
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        if !parent.is_dir() {
            fail("Report parent directory is unavailable", 1);
        }
        // Reject existing files before any virtual devices are created.
        match std::fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            _ => fail("Report destination already exists or is unavailable", 1),
        }
        let child_command = if test_feedback {
            "--feedback-probe-child"
        } else {
            "--output-probe-child"
        };
        let timeout = if test_feedback { 40 } else { 25 };
        let probe = match bounded_probe(child_command, &[count], Duration::from_secs(timeout)) {
            Ok(value) => value,
            Err(error) => json!({"status":"error","stage":"child","error":error}),
        };
        let report = json!({"version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,
            "arch":std::env::consts::ARCH,"requested":count.parse::<u8>().unwrap(),"probe":probe});
        if let Err(error) = write_report(path, &report) {
            fail(&error, 1);
        }
        if report["probe"]["status"] != "ok" {
            fail("Output probe failed; see report", 1);
        }
        return true;
    }
    if !matches!(
        command,
        "--diagnostics"
            | "--diagnostic-probe"
            | "--bridge-probe"
            | "--output-probe-child"
            | "--feedback-probe-child"
            | "--output-observe"
    ) {
        return false;
    }
    let expected = if matches!(command, "--output-probe-child" | "--feedback-probe-child") {
        3
    } else {
        2
    };
    if args.len() != expected {
        fail("Invalid diagnostic arguments", 2);
    }
    let value = match command {
        "--diagnostic-probe" => native_report(),
        "--bridge-probe" => result_status(crate::output::Outputs::check()),
        "--output-probe-child" | "--feedback-probe-child" => {
            let count = args[2]
                .to_str()
                .and_then(|v| v.parse::<u8>().ok())
                .filter(|v| (2..=4).contains(v))
                .unwrap_or_else(|| fail("Invalid output count", 2));
            output_probe(count, command == "--feedback-probe-child")
        }
        "--output-observe" => {
            #[cfg(target_os = "macos")]
            {
                match crate::macos_identity::visibility_report() {
                    Ok(value) => value,
                    Err(error) => json!({"status":"error","error":error}),
                }
            }
            #[cfg(windows)]
            {
                json!({"status":"unavailable"})
            }
        }
        _ => report(),
    };
    if let Err(error) = write_report(Path::new(&args[1]), &value) {
        fail(&error, 1);
    }
    true
}
