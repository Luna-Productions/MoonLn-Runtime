//! Benchmark harness for the MoonLn runtime (roadmap 1.11).
//!
//! Why this exists: every performance claim in this repository is either measured
//! or it is an opinion. The spikes measured the interpreter against C once; this
//! harness keeps measuring, so a change that makes the runtime slower is visible in
//! the same commit that caused it instead of in a review six months later.
//!
//! No dependency, on purpose. `criterion` is a good tool, but the runtime's
//! dependency policy (deny.toml) treats every crate as a liability, and a benchmark
//! does not need statistical machinery to answer "did this get slower?".
//!
//! Usage:
//!
//! ```text
//! cargo run --release -p bench              # measure and compare with the baseline
//! cargo run --release -p bench -- --record  # measure and rewrite the baseline
//! cargo run --release -p bench -- --report  # measure only, never fail
//! ```
//!
//! The baseline is `benches/baseline.txt`, a two-column text file. It is deliberately
//! not JSON: parsing JSON without a dependency is more code and more failure modes
//! than the format is worth, and no tool reads this file but this program.
//!
//! The gate is a 10% slowdown per benchmark, with a floor of 5 ns per operation so
//! that noise on sub-nanosecond measurements cannot fail a build. That floor matters:
//! a shared CI runner is not a quiet machine, so CI runs in `--report` mode and the
//! gate is for a developer's own machine.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use moonln_core::{encode, Context, Op};

/// Slowdown that fails the gate, as a fraction of the baseline.
const REGRESSION_LIMIT: f64 = 0.10;
/// Absolute floor: a difference smaller than this is noise, whatever the ratio says.
const NOISE_FLOOR_NS: f64 = 5.0;
/// Samples per benchmark; the median is reported.
const SAMPLES: usize = 21;
/// Iterations per sample, chosen so each sample takes a measurable time.
const ITERATIONS: u32 = 20_000;

fn main() -> ExitCode {
    let mode = Mode::parse(std::env::args().skip(1));
    let baseline_path = PathBuf::from("benches/baseline.txt");

    let measurements = measure_all();
    print_table(&measurements);

    match mode {
        Mode::Record => {
            write_baseline(&baseline_path, &measurements);
            println!("\nbaseline written to {}", baseline_path.display());
            ExitCode::SUCCESS
        }
        Mode::Report => {
            println!("\nreport mode: the baseline gate is not applied");
            ExitCode::SUCCESS
        }
        Mode::Check => match read_baseline(&baseline_path) {
            Ok(baseline) => gate(&baseline, &measurements),
            Err(message) => {
                eprintln!("error: {message}");
                eprintln!("hint: run with --record to create the baseline");
                ExitCode::FAILURE
            }
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Check,
    Record,
    Report,
}

impl Mode {
    fn parse(args: impl Iterator<Item = String>) -> Self {
        let mut mode = Self::Check;
        for arg in args {
            match arg.as_str() {
                "--record" => mode = Self::Record,
                "--report" => mode = Self::Report,
                "--check" => mode = Self::Check,
                other => eprintln!("warning: ignoring unknown argument `{other}`"),
            }
        }
        mode
    }
}

/// A module with enough instructions to be worth measuring: 40 constants, folded.
fn workload() -> Vec<u8> {
    let mut ops = vec![Op::Const(1)];
    for value in 0..39 {
        ops.push(Op::Const(value));
        ops.push(Op::Add);
    }
    ops.push(Op::Ret);
    encode(&ops)
}

fn measure_all() -> BTreeMap<String, f64> {
    let image = workload();
    let mut results = BTreeMap::new();

    results.insert(
        "context_create_destroy".to_string(),
        median_ns(|| {
            for _ in 0..ITERATIONS {
                let context = Context::new();
                black_box(&context);
            }
        }),
    );

    results.insert(
        "module_load".to_string(),
        median_ns(|| {
            let mut context = Context::new();
            for _ in 0..ITERATIONS {
                let handle = context.load(black_box(&image)).expect("verified");
                context.unload(handle).expect("live");
            }
        }),
    );

    let mut context = Context::new();
    let module = context.load(&image).expect("verified");
    results.insert(
        "module_run".to_string(),
        median_ns(|| {
            for _ in 0..ITERATIONS {
                black_box(context.run(module).expect("runs"));
            }
        }),
    );

    results
}

/// Runs `body` `SAMPLES` times and returns the median cost of one iteration.
fn median_ns(mut body: impl FnMut()) -> f64 {
    let mut samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let start = Instant::now();
        body();
        let elapsed = start.elapsed().as_secs_f64();
        samples.push(elapsed * 1e9 / f64::from(ITERATIONS));
    }
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    samples[samples.len() / 2]
}

fn print_table(measurements: &BTreeMap<String, f64>) {
    println!("{:<24} {:>12}", "benchmark", "ns/op");
    println!("{}", "-".repeat(38));
    for (name, ns) in measurements {
        println!("{name:<24} {ns:>12.2}");
    }
}

fn write_baseline(path: &Path, measurements: &BTreeMap<String, f64>) {
    let mut text = String::from(
        "# MoonLn benchmark baseline (roadmap 1.11).\n\
         # Format: <benchmark> <nanoseconds per operation>. Regenerate with\n\
         #   cargo run --release -p bench -- --record\n\
         # on a quiet machine, and commit the result with the change that caused it.\n",
    );
    for (name, ns) in measurements {
        let _ = writeln!(text, "{name} {ns:.2}");
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(error) = fs::write(path, text) {
        eprintln!("error: cannot write {}: {error}", path.display());
    }
}

fn read_baseline(path: &Path) -> Result<BTreeMap<String, f64>, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut baseline = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split_whitespace();
        let name = fields
            .next()
            .ok_or_else(|| format!("{}:{}: missing name", path.display(), number + 1))?;
        let value = fields
            .next()
            .ok_or_else(|| format!("{}:{}: missing value", path.display(), number + 1))?;
        let ns: f64 = value.parse().map_err(|_| {
            format!(
                "{}:{}: `{value}` is not a number",
                path.display(),
                number + 1
            )
        })?;
        baseline.insert(name.to_string(), ns);
    }
    if baseline.is_empty() {
        return Err(format!("{}: no measurements", path.display()));
    }
    Ok(baseline)
}

fn gate(baseline: &BTreeMap<String, f64>, measurements: &BTreeMap<String, f64>) -> ExitCode {
    let mut failures = 0;
    println!(
        "\n{:<24} {:>12} {:>12} {:>10}",
        "benchmark", "baseline", "now", "change"
    );
    for (name, current) in measurements {
        let Some(previous) = baseline.get(name) else {
            println!("{name:<24} {:>12} {:>12.2} {:>10}", "new", current, "n/a");
            continue;
        };
        let change = (current - previous) / previous;
        let verdict = if change > REGRESSION_LIMIT && (current - previous) > NOISE_FLOOR_NS {
            failures += 1;
            "REGRESSION"
        } else if change < -REGRESSION_LIMIT {
            "faster"
        } else {
            "ok"
        };
        println!("{name:<24} {previous:>12.2} {current:>12.2} {change:>9.1}% {verdict}");
    }

    for name in baseline.keys() {
        if !measurements.contains_key(name) {
            println!("{name:<24} baseline entry has no matching benchmark (renamed?)");
        }
    }

    if failures == 0 {
        println!("\nno regression beyond {:.0}%", REGRESSION_LIMIT * 100.0);
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "\n{failures} regression(s) beyond {:.0}%; if the change is intended, \
             re-record with --record and say why in the commit message",
            REGRESSION_LIMIT * 100.0
        );
        ExitCode::FAILURE
    }
}
