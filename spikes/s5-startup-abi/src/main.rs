//! Spike S5 — process start-up cost.
//!
//! Question: how much does the runtime's own start-up cost, and how expensive is
//! a call across the C boundary? The second half of the answer comes from
//! `abi_bench.c`, which measures the real exported functions; this binary
//! measures the process side, which is what a CLI invocation pays before any
//! runtime code runs.
//!
//! Run: `./run.sh` (writes spikes/results/s5.txt).

use std::process::Command;
use std::time::Instant;

const RUNS: usize = 200;

fn measure(path: &str) -> (f64, f64) {
    let mut samples = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let start = Instant::now();
        let status = Command::new(path).status().expect("spawn");
        samples.push(start.elapsed().as_secs_f64() * 1e3);
        assert!(status.success(), "{path} failed");
    }
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    (samples[0], samples[samples.len() / 2])
}

fn main() {
    let mut args = std::env::args().skip(1);
    let rust = args.next().expect("usage: s5 <startup_rust> <startup_c>");
    let c = args.next().expect("usage: s5 <startup_rust> <startup_c>");

    let (rust_min, rust_median) = measure(&rust);
    let (c_min, c_median) = measure(&c);

    println!("S5 exec rust runs={RUNS} min_ms={rust_min:.3} median_ms={rust_median:.3}");
    println!("S5 exec c runs={RUNS} min_ms={c_min:.3} median_ms={c_median:.3}");
    println!(
        "S5 exec overhead_ms median={:.3}",
        rust_median - c_median
    );
}
