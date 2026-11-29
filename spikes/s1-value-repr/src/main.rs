//! Spike S1 — value representation.
//!
//! Question: which in-memory representation should a MoonLn value use?
//!
//! Three candidates are compared on the same machine with the same compiler:
//!
//! * `nanbox`  — one 64-bit word, doubles stored directly, everything else in
//!   the quiet-NaN space;
//! * `tagged16` — a 16-byte `{ tag, payload }` pair, the shape used by many
//!   interpreters that want room for a payload pointer plus metadata;
//! * `taggedptr` — one word, low three bits as tag, integers shifted, doubles and
//!   everything else behind a pointer.
//!
//! Measured: encoded size, copy cost for a bulk write, decode cost for a tight
//! arithmetic loop, and the cost of passing a value through an `extern "C"`
//! call. Not measured: interaction with a real allocator or a real GC — that is
//! S4's job.
//!
//! Run: `./run.sh` (writes spikes/results/s1.txt).

use std::hint::black_box;
use std::time::Instant;

const N: usize = 4_000_000;
const REPS: usize = 7;

// ---------------------------------------------------------------- nanbox ----

#[derive(Clone, Copy)]
struct NanBox(u64);

impl NanBox {
    const TAG_MASK: u64 = 0xFFFF_0000_0000_0000;
    const INT: u64 = 0xFFF9_0000_0000_0000;
    const NIL: u64 = 0xFFFA_0000_0000_0000;
    const BOOL: u64 = 0xFFFC_0000_0000_0000;
    const PTR: u64 = 0xFFFB_0000_0000_0000;

    fn int(value: i32) -> Self {
        Self(Self::INT | u64::from(value as u32))
    }
    fn is_int(self) -> bool {
        self.0 & Self::TAG_MASK == Self::INT
    }
    fn as_int(self) -> i32 {
        self.0 as u32 as i32
    }
    fn double(value: f64) -> Self {
        Self(value.to_bits())
    }
    fn as_double(self) -> f64 {
        f64::from_bits(self.0)
    }
    fn nil() -> Self {
        Self(Self::NIL)
    }
    fn boolean(value: bool) -> Self {
        Self(Self::BOOL | u64::from(value))
    }
    fn pointer(value: usize) -> Self {
        Self(Self::PTR | (value as u64 & 0x0000_FFFF_FFFF_FFFF))
    }
}

// --------------------------------------------------------------- tagged16 ---

const TAG_INT: u64 = 0;
const TAG_DOUBLE: u64 = 1;
const TAG_BOOL: u64 = 2;
const TAG_NIL: u64 = 3;
const TAG_PTR: u64 = 4;

#[repr(C)]
#[derive(Clone, Copy)]
struct Tagged16 {
    tag: u64,
    payload: u64,
}

impl Tagged16 {
    fn int(value: i32) -> Self {
        Self {
            tag: TAG_INT,
            payload: u64::from(value as u32),
        }
    }
    fn is_int(self) -> bool {
        self.tag == TAG_INT
    }
    fn as_int(self) -> i32 {
        self.payload as u32 as i32
    }
    fn double(value: f64) -> Self {
        Self {
            tag: TAG_DOUBLE,
            payload: value.to_bits(),
        }
    }
    fn as_double(self) -> f64 {
        f64::from_bits(self.payload)
    }
    fn nil() -> Self {
        Self {
            tag: TAG_NIL,
            payload: 0,
        }
    }
    fn boolean(value: bool) -> Self {
        Self {
            tag: TAG_BOOL,
            payload: u64::from(value),
        }
    }
    fn pointer(value: usize) -> Self {
        Self {
            tag: TAG_PTR,
            payload: value as u64,
        }
    }
}

// -------------------------------------------------------------- taggedptr ---

#[derive(Clone, Copy)]
struct TaggedPtr(usize);

impl TaggedPtr {
    const TAG: usize = 0b111;
    const INT: usize = 0b001;
    const NIL: usize = 0b010;
    const BOOL: usize = 0b011;
    const PTR: usize = 0b100;

    fn int(value: i32) -> Self {
        Self(((value as usize) << 3) | Self::INT)
    }
    fn is_int(self) -> bool {
        self.0 & Self::TAG == Self::INT
    }
    fn as_int(self) -> i32 {
        (self.0 >> 3) as i32
    }
    fn nil() -> Self {
        Self(Self::NIL)
    }
    fn boolean(value: bool) -> Self {
        Self(Self::BOOL | (value as usize))
    }
    fn pointer(value: usize) -> Self {
        debug_assert_eq!(value & Self::TAG, 0, "pointers must be 8-byte aligned");
        Self(value | Self::PTR)
    }
}

// ------------------------------------------------------------------ harness --

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    samples[samples.len() / 2]
}

fn min(samples: &[f64]) -> f64 {
    samples.iter().copied().fold(f64::INFINITY, f64::min)
}

/// Runs `body` `REPS` times and reports nanoseconds per element.
fn bench(name: &str, elements: usize, mut body: impl FnMut() -> u64) -> f64 {
    let mut samples = Vec::with_capacity(REPS);
    let mut sink = 0u64;
    for _ in 0..REPS {
        let start = Instant::now();
        sink = sink.wrapping_add(black_box(body()));
        let elapsed = start.elapsed().as_secs_f64() * 1e9;
        samples.push(elapsed / elements as f64);
    }
    black_box(sink);
    let med = median(samples.clone());
    println!(
        "S1 bench {name} min_ns_per_op={:.4} median_ns_per_op={:.4}",
        min(&samples),
        med
    );
    med
}

// --------------------------------------------------------------- workloads ---

fn copy_nanbox() -> u64 {
    let mut out: Vec<NanBox> = Vec::with_capacity(N);
    let value = NanBox::int(7);
    for _ in 0..N {
        out.push(value);
    }
    out.len() as u64
}

fn copy_tagged16() -> u64 {
    let mut out: Vec<Tagged16> = Vec::with_capacity(N);
    let value = Tagged16::int(7);
    for _ in 0..N {
        out.push(value);
    }
    out.len() as u64
}

fn copy_taggedptr() -> u64 {
    let mut out: Vec<TaggedPtr> = Vec::with_capacity(N);
    let value = TaggedPtr::int(7);
    for _ in 0..N {
        out.push(value);
    }
    out.len() as u64
}

fn sum_nanbox(values: &[NanBox]) -> u64 {
    let mut total = 0i64;
    for value in values {
        if value.is_int() {
            total += i64::from(value.as_int());
        }
    }
    total as u64
}

fn sum_tagged16(values: &[Tagged16]) -> u64 {
    let mut total = 0i64;
    for value in values {
        if value.is_int() {
            total += i64::from(value.as_int());
        }
    }
    total as u64
}

fn sum_taggedptr(values: &[TaggedPtr]) -> u64 {
    let mut total = 0i64;
    for value in values {
        if value.is_int() {
            total += i64::from(value.as_int());
        }
    }
    total as u64
}

// The ABI cost of a value: a non-inlined extern "C" call that must pass the
// representation in registers.
#[inline(never)]
extern "C" fn echo_u64(value: u64) -> u64 {
    value ^ 1
}

#[inline(never)]
extern "C" fn echo_u128(value: u128) -> u128 {
    value ^ 1
}

fn ffi_nanbox(values: &[NanBox]) -> u64 {
    let mut acc = 0u64;
    for value in values {
        acc = acc.wrapping_add(echo_u64(value.0));
    }
    acc
}

fn ffi_tagged16(values: &[Tagged16]) -> u64 {
    let mut acc = 0u64;
    for value in values {
        let packed = (u128::from(value.payload) << 64) | u128::from(value.tag);
        acc = acc.wrapping_add(echo_u128(packed) as u64);
    }
    acc
}

fn ffi_taggedptr(values: &[TaggedPtr]) -> u64 {
    let mut acc = 0u64;
    for value in values {
        acc = acc.wrapping_add(echo_u64(value.0 as u64));
    }
    acc
}

fn main() {
    println!("S1 repr_size nanbox={} bytes", std::mem::size_of::<NanBox>());
    println!("S1 repr_size tagged16={} bytes", std::mem::size_of::<Tagged16>());
    println!("S1 repr_size taggedptr={} bytes", std::mem::size_of::<TaggedPtr>());
    println!("S1 array_bytes n={N} nanbox={}", N * std::mem::size_of::<NanBox>());
    println!("S1 array_bytes n={N} tagged16={}", N * std::mem::size_of::<Tagged16>());
    println!("S1 array_bytes n={N} taggedptr={}", N * std::mem::size_of::<TaggedPtr>());

    // Correctness first: a benchmark of a broken encoding is worthless.
    let nan = NanBox::int(-5);
    assert!(nan.is_int() && nan.as_int() == -5);
    let nan_d = NanBox::double(1.5);
    assert!(!nan_d.is_int() && nan_d.as_double() == 1.5);
    let tag = Tagged16::int(-5);
    assert!(tag.is_int() && tag.as_int() == -5);
    assert_eq!(Tagged16::double(1.5).as_double(), 1.5);
    let tptr = TaggedPtr::int(-5);
    assert!(tptr.is_int() && tptr.as_int() == -5);
    let boxed = Box::new(42u64);
    let pointer = TaggedPtr::pointer(&*boxed as *const u64 as usize);
    assert_eq!(pointer.0 & TaggedPtr::TAG, TaggedPtr::PTR);
    assert_eq!(NanBox::nil().0 & NanBox::TAG_MASK, NanBox::NIL);
    assert_eq!(Tagged16::nil().tag, TAG_NIL);
    assert_eq!(TaggedPtr::nil().0 & TaggedPtr::TAG, TaggedPtr::NIL);
    assert_eq!(NanBox::boolean(true).0 & NanBox::TAG_MASK, NanBox::BOOL);

    bench("copy", N, copy_nanbox);
    bench("copy", N, copy_tagged16);
    bench("copy", N, copy_taggedptr);

    let nan_values: Vec<NanBox> = (0..N).map(|i| NanBox::int(i as i32)).collect();
    let tag_values: Vec<Tagged16> = (0..N).map(|i| Tagged16::int(i as i32)).collect();
    let ptr_values: Vec<TaggedPtr> = (0..N).map(|i| TaggedPtr::int(i as i32)).collect();

    bench("sum", N, || sum_nanbox(&nan_values));
    bench("sum", N, || sum_tagged16(&tag_values));
    bench("sum", N, || sum_taggedptr(&ptr_values));

    bench("ffi", N, || ffi_nanbox(&nan_values));
    bench("ffi", N, || ffi_tagged16(&tag_values));
    bench("ffi", N, || ffi_taggedptr(&ptr_values));
}
