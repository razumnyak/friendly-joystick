//! Read-only IOKit provenance and explicit input permission request.
unsafe extern "C" {
    fn pj_mac_physical_origin(vid: u16, pid: u16, serial: *const u8, length: usize) -> i32;
    fn pj_mac_input_access() -> i32;
    fn pj_mac_request_input_access() -> i32;
    fn pj_mac_virtual_entitlement() -> i32;
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Unknown,
    Physical,
    Virtual,
}
pub fn origin(vid: u16, pid: u16, serial: Option<&str>) -> Origin {
    let Some(serial) = serial else {
        return Origin::Unknown;
    };
    match unsafe { pj_mac_physical_origin(vid, pid, serial.as_ptr(), serial.len()) } {
        1 => Origin::Physical,
        -1 => Origin::Virtual,
        _ => Origin::Unknown,
    }
}
pub fn permission_status() -> String {
    let access = match unsafe { pj_mac_input_access() } {
        0 => "Granted",
        1 => "Denied",
        2 => "Unknown",
        _ => "Unavailable",
    };
    let entitlement = match unsafe { pj_mac_virtual_entitlement() } {
        1 => "Present",
        0 => "Absent",
        _ => "Unknown",
    };
    format!(
        "Input Monitoring: {access}\nVirtual HID entitlement: {entitlement}\nOutput backend: {}",
        crate::output::backend_name()
    )
}
pub fn request_input() -> bool {
    unsafe { pj_mac_request_input_access() != 0 }
}

/// Run in a separate process so SDL's inventory is independent of the worker.
pub fn visibility_report() -> Result<serde_json::Value, String> {
    unsafe extern "C" {
        fn pj_mac_virtual_visibility() -> i32;
        fn pj_mac_gc_visibility(
            total: *mut u32,
            name_mask: *mut u32,
            manufacturer_count: *mut u32,
        ) -> i32;
    }
    let hid = unsafe { pj_mac_virtual_visibility() };
    let (mut total, mut names, mut makers) = (0u32, 0u32, 0u32);
    let gc = unsafe { pj_mac_gc_visibility(&mut total, &mut names, &mut makers) };
    let game_controller = if gc == 0 {
        serde_json::json!({"status":"observed","total":total,"exact_name_candidate_mask":names,"manufacturer_name_candidates":makers})
    } else {
        serde_json::json!({"status":"unavailable"})
    };
    let sdl_result = (|| -> Result<(u8, u32), String> {
        let sdl = sdl3::init().map_err(|e| e.to_string())?;
        let gamepads = sdl.gamepad().map_err(|e| e.to_string())?;
        let mut mask = 0u8;
        let mut open_failures = 0u32;
        for id in gamepads.gamepads().map_err(|e| e.to_string())? {
            if let Ok(pad) = gamepads.open(id) {
                let serial = pad.serial_number().unwrap_or_default();
                let name = pad.name().unwrap_or_default();
                for i in 1..=4 {
                    if serial == format!("PJ-VIRTUAL-{i}")
                        && name == format!("Portable Joy Virtual P{i}")
                    {
                        mask |= 1 << (i - 1);
                    }
                }
            } else {
                open_failures += 1;
            }
        }
        Ok((mask, open_failures))
    })();
    let mut result = serde_json::json!({"status":"observed","iokit_mask":if hid<0{None}else{Some(hid as u8)},
        "sdl_mask":null,"sdl_open_failures":null,"game_controller":game_controller,
        "limits":"IOKit and SDL require exact markers. GameController reports only names and counts, not verified identities. No input delivery test."});
    match sdl_result {
        Ok((mask, failures)) => {
            result["sdl_mask"] = mask.into();
            result["sdl_open_failures"] = failures.into();
        }
        Err(error) => {
            result["sdl_error"] = error.into();
        }
    }
    Ok(result)
}

pub fn probe_outputs() -> Result<String, String> {
    let value = visibility_report()?;
    let status = |key: &str, bit: u64| match value[key].as_u64() {
        None => "Unavailable",
        Some(mask) if mask & bit != 0 => "Visible",
        Some(_) => "Not observed",
    };
    let report = (0..4)
        .map(|i| {
            format!(
                "P{}: IOKit {} · SDL3 {}",
                i + 1,
                status("iokit_mask", 1 << i),
                status("sdl_mask", 1 << i)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    Ok(format!(
        "{report}\nSDL open failures: {}\nGameController total: {} · exact name candidates mask: {} · manufacturer name candidates: {}\nGameController names do not establish identity or input compatibility.",
        value["sdl_open_failures"],
        value["game_controller"]["total"],
        value["game_controller"]["exact_name_candidate_mask"],
        value["game_controller"]["manufacturer_name_candidates"]
    ))
}
