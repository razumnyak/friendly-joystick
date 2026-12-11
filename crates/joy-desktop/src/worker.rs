use crate::{
    devices::{Inventory, same_physical, session_key, unique},
    output::Outputs,
    protocol::{Command, Event, Request, Snapshot, read_frame, write_message, write_snapshot},
};
use joy_core::{
    CycleLatch, State,
    advanced::Router,
    device_engine::{Link, LinkState, Rumble, feedback_for_all},
    released,
};
use std::{
    io::{BufReader, BufWriter},
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};
const STATUS: Duration = Duration::from_millis(33);
const BACKGROUND_STATUS: Duration = Duration::from_millis(100);
const DISCOVERY: Duration = Duration::from_millis(150);
const FEEDBACK: Duration = Duration::from_millis(50);

pub fn run() -> Result<(), String> {
    let mut inventory = Inventory::new(false)?;
    let (command_tx, command_rx) = mpsc::sync_channel::<Result<Request, String>>(32);
    thread::spawn(move || {
        let mut reader = BufReader::new(std::io::stdin());
        loop {
            let req = match read_frame(&mut reader) {
                Ok(Some(frame)) => {
                    serde_json::from_slice::<Request>(&frame).map_err(|e| e.to_string())
                }
                Ok(None) => break,
                Err(e) => Err(e.to_string()),
            };
            let invalid = req.is_err();
            if command_tx.send(req).is_err() || invalid {
                break;
            }
        }
    });
    let (status_tx, status_rx) = mpsc::sync_channel::<Event>(1);
    thread::spawn(move || {
        let stdout = std::io::stdout();
        let mut config = None;
        while let Ok(event) = status_rx.recv() {
            let mut out = BufWriter::new(stdout.lock());
            let result = match event {
                Event::Snapshot(s) => write_snapshot(&mut out, s, &mut config),
                other => write_message(&mut out, &other),
            };
            if result.is_err() {
                break;
            }
        }
    });
    let mut status = Snapshot::default();
    status.devices = inventory.scan()?;
    #[cfg(windows)]
    let mut isolation: Option<crate::isolation_windows::Session> = None;
    #[cfg(windows)]
    let mut isolation_check = Instant::now();
    let mut outputs: Option<Outputs> = None;
    let mut router = Router::default();
    let mut latch = CycleLatch::default();
    let mut suspended = false;
    let mut waiting_release = false;
    let mut links = [Link::default(), Link::default()];
    let mut timings = joy_core::performance::Window::new(Instant::now());
    let mut pacer = joy_core::performance::Pacer::default();
    let mut idle = joy_core::performance::IdleRate::default();
    let mut monitor_visible = true;
    let mut previous_links = [LinkState::Unselected; 2];
    let mut next_scan = Instant::now();
    let mut next_status = Instant::now();
    let mut next_feedback = Instant::now();
    let mut last_feedback = [Rumble::default(); 2];
    let mut desktop = crate::desktop_input::Capture::default();
    let mut sample = std::collections::HashMap::new();
    let mut result = (|| -> Result<(), String> {
        loop {
            let started = Instant::now();
            let mut reports = 0u8;
            inventory.pump();
            let now = Instant::now();
            let scan_due = now >= next_scan;
            if scan_due {
                match inventory.scan() {
                    Ok(devices) => status.devices = devices,
                    Err(_) => status.devices.clear(),
                };
                status.quarantined = inventory.quarantined();
                next_scan = now + DISCOVERY;
            }
            for _ in 0..32 {
                let req = match command_rx.try_recv() {
                    Ok(Ok(request)) => request,
                    Ok(Err(error)) => return Err(format!("Invalid worker command: {error}")),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                };
                if let Command::Telemetry { visible } = &req.command {
                    monitor_visible = *visible;
                    next_status = Instant::now();
                    continue;
                }
                idle.reset();
                next_status = Instant::now();
                status.error = None;
                if matches!(
                    &req.command,
                    Command::Select { .. }
                        | Command::Mode(_)
                        | Command::Apply(_)
                        | Command::Suspend(_)
                        | Command::Start { .. }
                        | Command::Prepare { .. }
                ) {
                    desktop.disarm();
                    status.desktop_error = None;
                    router.reset();
                    if let Some(out) = &outputs {
                        out.clear_feedback();
                    }
                    inventory.stop_rumble();
                    last_feedback = [Rumble::default(); 2];
                }
                match req.command {
                    Command::Telemetry { .. } => {
                        unreachable!("telemetry is handled before acknowledgement")
                    }
                    Command::Shutdown => return Ok(()),
                    Command::Prepare {
                        config,
                        mode,
                        primary,
                        secondary,
                    } => {
                        if outputs.is_some() {
                            status.error = Some("Already enabled".into());
                        } else if let Err(e) = config.validate() {
                            status.error = Some(e);
                        } else {
                            status.config = Arc::new(config);
                            status.mode = mode;
                            status.selected = primary
                                .filter(|k| !session_key(k) && unique(&status.devices, Some(k)));
                            status.secondary = secondary.filter(|k| {
                                !session_key(k)
                                    && unique(&status.devices, Some(k))
                                    && !same_physical(
                                        &status.devices,
                                        status.selected.as_deref(),
                                        Some(k),
                                    )
                            });
                            for link in &mut links {
                                link.select();
                            }
                            latch.reset();
                        }
                    }
                    Command::Start {
                        config,
                        mode,
                        primary,
                        secondary,
                    } => {
                        if outputs.is_some() {
                            status.error = Some("Already enabled".into());
                        } else if let Err(e) = config.validate() {
                            status.error = Some(e);
                        } else if (primary.is_none()
                            && secondary.is_none()
                            && !config.universal.has_desktop())
                            || !unique(&status.devices, primary.as_deref())
                            || !unique(&status.devices, secondary.as_deref())
                            || same_physical(
                                &status.devices,
                                primary.as_deref(),
                                secondary.as_deref(),
                            )
                        {
                            status.error =
                                Some("Select distinct, identifiable connected controllers".into());
                        } else {
                            inventory.freeze();
                            match Outputs::create(config.universal.output_count) {
                                Ok(out) => {
                                    status.feedback_supported = out.feedback_supported();
                                    outputs = Some(out);
                                    status.config = Arc::new(config);
                                    status.mode = mode;
                                    status.selected = primary;
                                    status.secondary = secondary;
                                    latch.reset();
                                    for link in &mut links {
                                        link.select();
                                    }
                                }
                                Err(e) => {
                                    inventory.thaw();
                                    if e.starts_with("FATAL_OUTPUT_TIMEOUT:") {
                                        return Err(e);
                                    }
                                    status.error = Some(e);
                                }
                            }
                        }
                    }
                    Command::DesktopInput(enabled) => {
                        status.desktop_error = None;
                        if !enabled {
                            desktop.disarm();
                        } else if outputs.is_none()
                            || suspended
                            || waiting_release
                            || status.links.contains(&LinkState::Release)
                            || status.config.universal.sources(status.mode).is_empty()
                        {
                            status.error=Some("Enable outputs, release held controls and configure keyboard or mouse bindings for this mode first".into());
                        } else if let Err(e) = desktop.arm(&status.config.universal, status.mode) {
                            status.error = Some(e);
                        }
                    }
                    Command::Isolation(enabled) => {
                        status.isolation_warning = None;
                        #[cfg(windows)]
                        {
                            if enabled {
                                if outputs.is_none() {
                                    status.error = Some("Enable virtual outputs first".into());
                                } else if isolation.is_none() {
                                    match crate::devices::isolation_targets(
                                        &status.devices,
                                        status.selected.as_deref(),
                                        status.secondary.as_deref(),
                                    )
                                    .map_err(crate::isolation_windows::StartError::Rejected)
                                    .and_then(crate::isolation_windows::Session::start)
                                    {
                                        Ok(session) => {
                                            status.isolation_ids = session.ids().to_vec();
                                            isolation = Some(session);
                                        }
                                        Err(crate::isolation_windows::StartError::Rejected(e)) => {
                                            status.error = Some(e)
                                        }
                                        Err(crate::isolation_windows::StartError::Cleanup(e)) => {
                                            return Err(e);
                                        }
                                    }
                                }
                            } else if let Some(mut session) = isolation.take() {
                                session.clear()?;
                                status.isolation_ids.clear();
                            }
                        }
                        #[cfg(not(windows))]
                        {
                            let _ = enabled;
                            status.error =
                                Some("Session hiding is not available on this platform".into());
                        }
                    }
                    Command::Select { primary, secondary } => {
                        if same_physical(&status.devices, primary.as_deref(), secondary.as_deref())
                            || (!unique(&status.devices, primary.as_deref())
                                && primary != status.selected)
                            || (!unique(&status.devices, secondary.as_deref())
                                && secondary != status.secondary)
                        {
                            status.error =
                                Some("Controller unavailable or already selected".into());
                        } else {
                            #[cfg(windows)]
                            if primary != status.selected || secondary != status.secondary {
                                if let Some(mut session) = isolation.take() {
                                    session.clear()?;
                                    status.isolation_ids.clear();
                                }
                            }
                            inventory.stop_rumble();
                            last_feedback = [Rumble::default(); 2];
                            if primary != status.selected || status.links[0] == LinkState::Reselect
                            {
                                links[0].select();
                                latch.reset();
                            }
                            if secondary != status.secondary
                                || status.links[1] == LinkState::Reselect
                            {
                                links[1].select();
                            }
                            status.selected = primary;
                            status.secondary = secondary;
                            if let Some(out) = &mut outputs {
                                reports = reports.saturating_add(out.send([State::default(); 4])?);
                            }
                        }
                    }
                    Command::Mode(mode) => {
                        status.mode = mode;
                        latch.reset();
                        for link in &mut links {
                            link.require_release();
                        }
                    }
                    Command::Apply(config)
                        if outputs.is_some()
                            && config.universal.output_count
                                != status.config.universal.output_count =>
                    {
                        status.error =
                            Some("Disable emulation before changing the number of outputs".into());
                    }
                    Command::Apply(config) => match config.validate() {
                        Ok(()) => {
                            inventory.stop_rumble();
                            last_feedback = [Rumble::default(); 2];
                            status.config = Arc::new(config);
                            latch.reset();
                            waiting_release = true;
                        }
                        Err(e) => status.error = Some(e),
                    },
                    Command::Suspend(value) => {
                        inventory.stop_rumble();
                        last_feedback = [Rumble::default(); 2];
                        suspended = value;
                        waiting_release = !value;
                        latch.reset();
                    }
                }
                status.applied_request = req.id;
            }
            let primary = inventory.read(status.selected.as_deref(), &status.config, false);
            let secondary = inventory.read(status.secondary.as_deref(), &status.config, true);
            status.input_errors = [
                primary.as_ref().err().cloned(),
                secondary.as_ref().err().cloned(),
            ];
            status.physical = primary.ok().flatten();
            status.secondary_state = secondary.ok().flatten();
            let keys = [status.selected.as_deref(), status.secondary.as_deref()];
            let samples = [status.physical, status.secondary_state];
            for i in 0..2 {
                let (count, candidate) = inventory.identity(keys[i]);
                status.links[i] = if inventory.identity_tainted(keys[i]) {
                    links[i].require_release();
                    LinkState::Reselect
                } else {
                    links[i].observe(keys[i].is_some(), count, candidate, samples[i])
                };
            }
            if same_physical(&status.devices, keys[0], keys[1]) {
                status.links = [LinkState::Ambiguous; 2];
                for link in &mut links {
                    link.require_release();
                }
            }
            #[cfg(windows)]
            if let Some(session) = isolation.as_ref() {
                let invalid = if now >= isolation_check {
                    isolation_check = now + Duration::from_secs(2);
                    session.still_valid().err()
                } else {
                    None
                };
                let changed = scan_due
                    && crate::devices::isolation_targets(&status.devices, keys[0], keys[1])
                        .as_deref()
                        != Ok(session.ids());
                if changed
                    || invalid.is_some()
                    || (keys[0].is_some() && samples[0].is_none())
                    || (keys[1].is_some() && samples[1].is_none())
                {
                    status.isolation_warning=Some(invalid.unwrap_or_else(||"Session hiding released after controller change or disconnect. Request it again if needed.".into()));
                    if let Some(mut session) = isolation.take() {
                        session.clear()?;
                        status.isolation_ids.clear();
                    }
                }
            }
            if previous_links[0] != status.links[0] {
                latch.reset();
            }
            for i in 0..2 {
                if previous_links[i] != status.links[i] {
                    router.reset_role(i);
                }
            }
            if previous_links != status.links {
                if let Some(out) = &outputs {
                    out.clear_feedback();
                }
                inventory.stop_rumble();
                last_feedback = [Rumble::default(); 2];
            }
            previous_links = status.links;
            if waiting_release && samples.into_iter().all(|s| s.is_none_or(released)) {
                waiting_release = false;
            }
            status.suspended = suspended;
            status.waiting_release = waiting_release || status.links.contains(&LinkState::Release);
            let inputs: [Option<State>; 2] = std::array::from_fn(|i| {
                if status.links[i] == LinkState::Ready {
                    samples[i]
                } else {
                    None
                }
            });
            if outputs.is_some()
                && !suspended
                && !waiting_release
                && latch.update(inputs[0], status.config.cycle_button)
            {
                status.mode = status.mode.next();
                desktop.disarm();
                if let Some(out) = &outputs {
                    out.clear_feedback();
                }
                inventory.stop_rumble();
                last_feedback = [Rumble::default(); 2];
            }
            sample.clear();
            if outputs.is_some()
                && !suspended
                && !waiting_release
                && let Err(e) = desktop.sample(&status.config.universal, &mut sample)
            {
                status.desktop_error = Some(e);
            }
            let route_start = Instant::now();
            let routed = if outputs.is_none() || suspended || waiting_release {
                router.reset();
                [State::default(); 4]
            } else {
                let base = router.route(&status.config, status.mode, inputs[0], inputs[1]);
                joy_core::universal::combine(&status.config, status.mode, base, inputs, &sample)
            };
            status.desktop_armed = desktop.armed();
            status.desktop_waiting = desktop.waiting();
            let route_elapsed = route_start.elapsed();
            status.route_us = joy_core::performance::micros(route_elapsed);
            status.muted = status.config.muted(status.mode, inputs[0]);
            status.outputs = [State::default(); 2];
            status.extra_outputs = [State::default(); 2];
            let mut feedback = [Rumble::default(); 4];
            let output_start = Instant::now();
            if let Some(out) = &mut outputs {
                reports = reports.saturating_add(out.send(routed)?);
                status.outputs = [routed[0], routed[1]];
                status.extra_outputs = [routed[2], routed[3]];
                if status.config.rumble_enabled
                    && status.feedback_supported
                    && !suspended
                    && !waiting_release
                {
                    feedback = out.feedback();
                } else if status.feedback_supported {
                    out.clear_feedback();
                }
            }
            let output_elapsed = output_start.elapsed();
            status.feedback = [feedback[0], feedback[1]];
            status.active = outputs.is_some();
            // Refresh finite-duration motor commands every 50 ms. A dead worker cannot leave motors latched.
            for i in 0..2 {
                let ready = status.active
                    && status.feedback_supported
                    && !suspended
                    && !waiting_release
                    && status.links[i] == LinkState::Ready;
                let motors = feedback_for_all(
                    &status.config,
                    status.mode,
                    i == 1,
                    if ready { inputs[i] } else { None },
                    status.muted,
                    feedback,
                );
                if motors != last_feedback[i] || (!motors.silent() && now >= next_feedback) {
                    status.feedback_errors[i] = inventory
                        .rumble(keys[i], motors, if motors.silent() { 0 } else { 150 })
                        .err();
                    last_feedback[i] = motors;
                }
                if !ready || !status.config.rumble_enabled {
                    status.feedback_errors[i] = None;
                }
            }
            if now >= next_feedback {
                next_feedback = now + FEEDBACK;
            }
            if Instant::now() >= next_status {
                if monitor_visible && (suspended || outputs.is_none()) {
                    status.standard = [
                        inventory.standard(status.selected.as_deref()),
                        inventory.standard(status.secondary.as_deref()),
                    ];
                    status.raw = [
                        inventory.raw_sample(status.selected.as_deref()),
                        inventory.raw_sample(status.secondary.as_deref()),
                    ];
                } else {
                    status.standard = [None, None];
                    status.raw = [None, None];
                }
                match status_tx.try_send(Event::Snapshot(status.clone())) {
                    Ok(()) | Err(mpsc::TrySendError::Full(_)) => {}
                    Err(mpsc::TrySendError::Disconnected(_)) => return Ok(()),
                }
                next_status = Instant::now()
                    + if monitor_visible {
                        STATUS
                    } else {
                        BACKGROUND_STATUS
                    };
            }
            let eligible = !desktop.armed()
                && !status.waiting_release
                && samples.into_iter().flatten().all(released)
                && routed == [State::default(); 4];
            let target = idle.target(
                Instant::now(),
                status.config.poll_hz,
                status.config.adaptive_polling,
                eligible,
                outputs.is_none() || suspended,
            );
            status.performance.target_hz = target;
            let finished = Instant::now();
            let (sleep, overrun) = pacer.finish(started, finished, target);
            if let Some((hz, metrics)) = timings.record(
                started,
                finished,
                route_elapsed,
                output_elapsed,
                reports,
                overrun,
                target,
            ) {
                status.poll_hz = hz;
                status.performance = metrics;
            }
            // Account for the occasional percentile calculation before sleeping.
            let remaining = sleep.saturating_sub(finished.elapsed());
            if !remaining.is_zero() {
                thread::sleep(remaining);
            }
        }
    })();

    inventory.stop_rumble();
    if let Some(mut out) = outputs.take() {
        record_cleanup(&mut result, "neutralize outputs", out.force_neutral());
        record_cleanup(&mut result, "close outputs", out.close_checked());
    }
    #[cfg(windows)]
    if let Some(mut session) = isolation.take() {
        record_cleanup(&mut result, "release session hiding", session.clear());
    }
    result
}

fn record_cleanup<T>(result: &mut Result<(), String>, operation: &str, step: Result<T, String>) {
    if let Err(error) = step {
        let message = format!("Failed to {operation}: {error}");
        match result {
            Ok(()) => *result = Err(message),
            Err(previous) => {
                previous.push('\n');
                previous.push_str(&message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn cleanup_preserves_original_and_later_errors() {
        let mut result = Err("invalid command".to_owned());
        super::record_cleanup(
            &mut result,
            "neutralize outputs",
            Err::<(), _>("submit failed".into()),
        );
        super::record_cleanup(
            &mut result,
            "close outputs",
            Err::<(), _>("close failed".into()),
        );
        assert_eq!(
            result.unwrap_err(),
            "invalid command\nFailed to neutralize outputs: submit failed\nFailed to close outputs: close failed"
        );
    }

    #[test]
    fn close_failure_changes_clean_shutdown_to_failure() {
        let mut result = Ok(());
        super::record_cleanup(&mut result, "neutralize outputs", Ok(0));
        super::record_cleanup(
            &mut result,
            "close outputs",
            Err::<(), _>("driver failed".into()),
        );
        assert_eq!(
            result.unwrap_err(),
            "Failed to close outputs: driver failed"
        );
    }
}
