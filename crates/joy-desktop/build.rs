use std::{env, fs, path::PathBuf};
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let source = "../../native/macos/bridge.m";
        println!("cargo:rerun-if-changed={source}");
        cc::Build::new()
            .file(source)
            .flag("-fobjc-arc")
            .compile("pj_macos");
        for framework in [
            "AppKit",
            "Foundation",
            "CoreFoundation",
            "CoreGraphics",
            "IOKit",
            "Security",
            "GameController",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        return;
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let source = "../../native/windows/raw_mouse.c";
        println!("cargo:rerun-if-changed={source}");
        cc::Build::new().file(source).compile("pj_raw_mouse");
        println!("cargo:rustc-link-lib=user32");
    }
    println!("cargo:rerun-if-env-changed=PJ_EMBED_BRIDGE");
    let dest = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("bridge.dll");
    if let Some(source) = env::var_os("PJ_EMBED_BRIDGE") {
        let source = PathBuf::from(source);
        println!("cargo:rerun-if-changed={}", source.display());
        fs::copy(source, &dest).expect("Copy NativeAOT bridge into executable resources");
    } else {
        fs::write(dest, []).expect("Create empty development bridge placeholder");
    }
}
