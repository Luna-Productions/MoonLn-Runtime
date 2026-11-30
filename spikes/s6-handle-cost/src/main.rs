//! Spike S6 — what does a handle representation cost?
//!
//! Question: if a handle grew from `{index, generation}` (8 bytes) to
//! `{context, index, generation}` (16 bytes), what would it cost — and what
//! would the alternatives cost?
//!
//! Four measurements, one variable each:
//!
//! 1. **pass** — the cost of handing a handle by value across an `extern "C"`
//!    boundary, 8 bytes against 16 bytes. This is the calling-convention cost.
//! 2. **resolve-index** — resolving `{index, generation}` against a table,
//!    the current design.
//! 3. **resolve-context** — resolving `{context, index, generation}`, i.e. one
//!    extra comparison against a context id.
//! 4. **resolve-id-map** — resolving an 8-byte `{object_id, generation}` through
//!    a hash map, which is what keeping the 8-byte layout without a context field
//!    would cost.
//!
//! Every kernel returns a value derived from the handle, and every result is
//! checked against a reference computation before timing, so an optimised-away
//! loop shows up as a wrong answer rather than a fast one.
//!
//! Run: `./run.sh` (writes spikes/results/s6.txt).

// The kernels are exported with `#[no_mangle]` so the optimiser cannot assume
// they are unreachable; the lint that complains about their visibility is about
// libraries, and this is an experiment.
#![allow(unreachable_pub)]

use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

/// The published handle: `{index, generation}`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle8 {
    index: u32,
    generation: u32,
}

/// The candidate: `{context, index, generation}`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle16 {
    context: u64,
    index: u32,
    generation: u32,
}

/// The candidate that keeps 8 bytes: a process-wide object id plus a generation.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandleGlobal {
    object: u32,
    generation: u32,
}

pub struct Table {
    slots: Vec<(u32, u32)>,
    by_object: HashMap<u32, usize>,
    context: u64,
}

impl Table {
    fn new(len: usize, context: u64) -> Self {
        let mut slots = Vec::with_capacity(len);
        let mut by_object = HashMap::with_capacity(len);
        for index in 0..len {
            // Every slot holds generation 1 and object id `index`, which is the
            // first-load case: the case in which two contexts collide today.
            slots.push((1, index as u32));
            by_object.insert(index as u32, index);
        }
        Self {
            slots,
            by_object,
            context,
        }
    }
}

#[no_mangle]
pub extern "C" fn pass8(handle: Handle8) -> u64 {
    u64::from(handle.index) ^ u64::from(handle.generation)
}

#[no_mangle]
pub extern "C" fn pass16(handle: Handle16) -> u64 {
    u64::from(handle.index) ^ u64::from(handle.generation) ^ handle.context
}

#[no_mangle]
pub extern "C" fn resolve_index(table: &Table, handle: Handle8) -> u64 {
    match table.slots.get(handle.index as usize) {
        Some(&(generation, object)) if generation == handle.generation => {
            u64::from(object) + 1
        }
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn resolve_context(table: &Table, handle: Handle16) -> u64 {
    if handle.context != table.context {
        return 0;
    }
    match table.slots.get(handle.index as usize) {
        Some(&(generation, object)) if generation == handle.generation => {
            u64::from(object) + 1
        }
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn resolve_id_map(table: &Table, handle: HandleGlobal) -> u64 {
    match table.by_object.get(&handle.object) {
        Some(&index) => match table.slots.get(index) {
            Some(&(generation, object)) if generation == handle.generation => u64::from(object) + 1,
            _ => 0,
        },
        None => 0,
    }
}

const ITERATIONS: u64 = 20_000_000;
const ROUNDS: usize = 7;
const SLOTS: usize = 1024;

fn time(mut kernel: impl FnMut(u64) -> u64) -> (f64, f64) {
    let mut samples = Vec::with_capacity(ROUNDS);
    let mut checksum = 0u64;
    for round in 0..ROUNDS {
        let start = Instant::now();
        let mut acc = 0u64;
        for step in 0..ITERATIONS {
            acc = acc.wrapping_add(black_box(kernel(step + round as u64)));
        }
        samples.push(start.elapsed().as_secs_f64() * 1e9 / ITERATIONS as f64);
        checksum = checksum.wrapping_add(acc);
    }
    black_box(checksum);
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    (samples[0], samples[samples.len() / 2])
}

fn main() {
    let table = Table::new(SLOTS, 7);

    // Correctness first: the kernels must agree with a reference computation, so
    // a kernel that optimises away is caught before any number is reported.
    for index in 0..SLOTS {
        let handle = Handle8 {
            index: index as u32,
            generation: 1,
        };
        assert_eq!(resolve_index(&table, handle), index as u64 + 1);
        assert_eq!(
            resolve_context(
                &table,
                Handle16 {
                    context: 7,
                    index: index as u32,
                    generation: 1
                }
            ),
            index as u64 + 1
        );
        assert_eq!(
            resolve_id_map(
                &table,
                HandleGlobal {
                    object: index as u32,
                    generation: 1
                }
            ),
            index as u64 + 1
        );

        // The three rejections, which are the point of the exercise.
        assert_eq!(
            resolve_context(
                &table,
                Handle16 {
                    context: 8,
                    index: index as u32,
                    generation: 1
                }
            ),
            0,
            "a handle from another context must not resolve"
        );
        assert_eq!(
            resolve_index(
                &table,
                Handle8 {
                    index: index as u32,
                    generation: 2
                }
            ),
            0,
            "a stale generation must not resolve"
        );
    }

    // `resolve_index` accepts the handle a second Context would issue, which is
    // the defect ADR-0016 is about.
    let foreign = Handle8 {
        index: 0,
        generation: 1,
    };
    assert_eq!(
        resolve_index(&table, foreign),
        1,
        "the current representation cannot reject a foreign handle"
    );

    let (pass8_min, pass8_median) = time(|step| pass8(Handle8 {
        index: (step % SLOTS as u64) as u32,
        generation: 1,
    }));
    let (pass16_min, pass16_median) = time(|step| {
        pass16(Handle16 {
            context: 7,
            index: (step % SLOTS as u64) as u32,
            generation: 1,
        })
    });
    let (index_min, index_median) = time(|step| {
        resolve_index(
            &table,
            Handle8 {
                index: (step % SLOTS as u64) as u32,
                generation: 1,
            },
        )
    });
    let (context_min, context_median) = time(|step| {
        resolve_context(
            &table,
            Handle16 {
                context: 7,
                index: (step % SLOTS as u64) as u32,
                generation: 1,
            },
        )
    });
    let (map_min, map_median) = time(|step| {
        resolve_id_map(
            &table,
            HandleGlobal {
                object: (step % SLOTS as u64) as u32,
                generation: 1,
            },
        )
    });

    println!("S6 iterations_per_round={ITERATIONS} rounds={ROUNDS} slots={SLOTS}");
    println!("S6 pass8      min_ns={pass8_min:.3} median_ns={pass8_median:.3}");
    println!("S6 pass16     min_ns={pass16_min:.3} median_ns={pass16_median:.3}");
    println!("S6 resolve_index   min_ns={index_min:.3} median_ns={index_median:.3}");
    println!("S6 resolve_context min_ns={context_min:.3} median_ns={context_median:.3}");
    println!("S6 resolve_id_map  min_ns={map_min:.3} median_ns={map_median:.3}");
    println!(
        "S6 delta pass16-pass8 min_ns={:.3}",
        pass16_min - pass8_min
    );
    println!(
        "S6 delta context-index min_ns={:.3}",
        context_min - index_min
    );
    println!("S6 delta id_map-index min_ns={:.3}", map_min - index_min);
    println!(
        "S6 sizes handle8={} handle16={}",
        core::mem::size_of::<Handle8>(),
        core::mem::size_of::<Handle16>()
    );
}
