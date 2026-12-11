//! File-based CLI works with the Windows GUI subsystem executable.
use joy_core::config_tools;
use std::{ffi::OsString, path::Path};

pub fn dispatch() -> bool {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(command) = args.first().and_then(|s| s.to_str()) else {
        return false;
    };
    if command == "--version-report" {
        if args.len() != 2 {
            eprintln!("Expected a new report path");
            std::process::exit(2);
        }
        let report = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,"arch":std::env::consts::ARCH});
        let result = serde_json::to_vec_pretty(&report)
            .map_err(|e| e.to_string())
            .and_then(|bytes| config_tools::write_new(Path::new(&args[1]), &bytes));
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return true;
    }
    if !matches!(
        command,
        "--validate-config" | "--migrate-config" | "--recover-config"
    ) {
        return false;
    }
    if args.len() != 3 {
        eprintln!("Expected source path and new destination path");
        std::process::exit(2);
    }
    let source = Path::new(&args[1]);
    let destination = Path::new(&args[2]);
    let result = if command == "--migrate-config" {
        config_tools::migrate(source, destination)
    } else if command == "--recover-config" {
        config_tools::recover(source, destination)
    } else {
        let report = match config_tools::read(source).and_then(|bytes| config_tools::parse(&bytes))
        {
            Ok(migration) => {
                serde_json::json!({"valid":true,"source_format":migration.source_format,"schema_version":migration.config.version,"legacy":migration.legacy})
            }
            Err(error) => serde_json::json!({"valid":false,"error":error}),
        };
        let valid = report["valid"].as_bool() == Some(true);
        serde_json::to_vec_pretty(&report)
            .map_err(|e| e.to_string())
            .and_then(|bytes| config_tools::write_new(destination, &bytes))
            .and_then(|_| {
                if valid {
                    Ok(())
                } else {
                    Err("Invalid configuration; see report".into())
                }
            })
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
    true
}
