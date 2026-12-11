//! Usage: cargo run -p joy-core --example migrate_legacy -- binds.json migrated-config.json
//! The destination must not exist. Prints the staged overlay and warnings to stderr.
use joy_core::{Config, LegacyConfig};
use std::{fs, io::Write};
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("Usage: migrate_legacy <legacy binds.json> <new config.json>".into());
    }
    let text = fs::read_to_string(&args[0]).map_err(|e| e.to_string())?;
    let mut c = Config::default();
    let report = LegacyConfig::parse(&text)?.apply(&mut c)?;
    let bytes = serde_json::to_vec_pretty(&c).map_err(|e| e.to_string())?;
    let mut out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&args[1])
        .map_err(|e| e.to_string())?;
    out.write_all(&bytes)
        .and_then(|_| out.sync_all())
        .map_err(|e| e.to_string())?;
    eprintln!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
