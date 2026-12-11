# Performance

The input engine runs in a separate process. Changing the GUI refresh rate does not change the configured active input rate.

## Polling

`poll_hz` accepts 60, 125, 250, 500 or 1000 Hz. The default is 250 Hz. `adaptive_polling` defaults to false and is omitted from JSON when false. Existing configurations retain fixed polling during active emulation.

If adaptive polling is on, two seconds of idle input and neutral output limit polling to 125 Hz. Activity restores the configured rate on the next sampled input. The worker does not reduce the active rate while desktop input is armed or a release gate is pending. Short inputs between polls can be missed. Use fixed polling if that matters. A prepared or suspended worker uses at most 125 Hz. Device discovery keeps its 150 ms interval in both cases.

The pacer uses monotonic time and resets its deadline when the rate changes. After a missed deadline, it drops the missed interval. It does not run a series of catch-up iterations. OS timer precision can limit the measured rate.

## Telemetry

The pipe writer sends an immutable `Configuration` frame before the first snapshot for each applied revision. It sends subsequent snapshots without the configuration. The reader attaches the correct shared configuration before exposing a snapshot to the GUI. A one-element queue limits pending telemetry. The GUI retains the latest complete snapshot. Commands still carry their request IDs. `Telemetry` is a separate monitor command and does not overwrite a command acknowledgement.

Foreground snapshots use a 33 ms interval. Background snapshots use a 100 ms interval. Opening the window requests foreground snapshots again. The worker collects standard and raw diagnostic samples for a visible, prepared or suspended editor. The hidden GUI skips controller preview and widget construction. The overlay and tray continue to receive state. The renderer remains allocated. GPU use depends on the window system and requires measurement.

Raw mappings reuse per-device axis and button buffers. Armed keyboard/mouse polling caches its list of mapped controls and reuses the current-state map. It stores no input sequence. The worker does not call the feedback bridge when rumble is disabled. Native adapters continue to send complete reports only when state changes.

## Measurements

The main window shows one-second aggregates. Each percentile uses up to the last 256 samples in that interval. Counters cover the full interval. The profiler keeps numeric timing samples only.

| Metric | Definition |
|---|---|
| Measured Hz | Completed loop iterations per second |
| Target Hz | Current pacer rate |
| Loop p95/p99 | Worker processing time, before sleep and percentile calculation |
| Routing p95 | Core routing and universal merge time |
| Output p95 | Native adapter submission and enabled feedback-read time |
| Interval p95 | Time between loop starts, including sleep |
| Overruns | Deadlines reached or missed in the last measurement window |
| Reports/s | Successful changed report submissions during measured loop iterations |

These are worker measurements. They exclude hardware polling before SDL, transport latency, game processing and display latency. They also exclude bridge creation and shutdown reports.

## Build size and benchmark

`release` uses thin LTO and strips symbols. `release-small` uses `opt-level = "z"` and fat LTO. Windows also sets NativeAOT `OptimizationPreference=Size` for the small profile. macOS compiles the Swift bridge with `-Osize`. Both scripts write `dist/build-size.json`. Compare the reports from separate builds. The embedded Windows bridge contributes to the EXE size.

```sh
cargo run --release -p joy-core --example profile_router
```

The example measures 100,000 synthetic routing calls per mode. It reports p50, p95 and p99. It includes the timing call overhead. It does not create a virtual controller or measure system input.

For platform measurements, compare 0.7.0 and 0.8.0 on the same machine, driver, profile, renderer and rate. Record idle, active input, hidden window and editor sessions. Compare CPU, resident memory, GPU and the timing counters. Do not infer improved latency from binary size or language choice.

References: [NativeAOT optimization](https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/optimizing), [egui viewport information](https://docs.rs/egui/latest/egui/struct.ViewportInfo.html).
