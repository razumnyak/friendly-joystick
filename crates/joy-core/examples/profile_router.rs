//! Run with cargo run --release -p joy-core --example profile_router.
use joy_core::{Config, Control, Mode, State, advanced::Router, universal::combine};
use std::{collections::HashMap, hint::black_box, time::Instant};

fn main() {
    let count = 100_000u32;
    let config = Config::default();
    let desktop = HashMap::new();
    let mut router = Router::default();
    for mode in Mode::ALL {
        let mut samples = Vec::with_capacity(count as usize);
        for i in 0..count {
            let mut state = State::default();
            state.axes[0] = (i as i16).wrapping_mul(79);
            state.axes[2] = (i as i16).wrapping_mul(-113);
            state.set_button(Control::A, i % 7 == 0);
            let inputs = [Some(black_box(state)), None];
            let start = Instant::now();
            let base = router.route(black_box(&config), mode, inputs[0], inputs[1]);
            black_box(combine(&config, mode, base, inputs, &desktop));
            samples.push(start.elapsed().as_nanos());
        }
        samples.sort_unstable();
        let percentile = |p: usize| samples[(samples.len() * p).div_ceil(100) - 1];
        println!(
            "{}: n={} p50={} ns p95={} ns p99={} ns",
            mode.name(),
            count,
            percentile(50),
            percentile(95),
            percentile(99)
        );
        router.reset();
    }
}
