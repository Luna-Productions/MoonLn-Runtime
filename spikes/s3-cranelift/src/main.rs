//! Spike S3 — Cranelift as the initial AOT backend.
//!
//! Question: is Cranelift good enough to be the first backend, in generated-code
//! quality and in compilation speed?
//!
//! The function compiled here is the same sum kernel used in S2, so the three
//! numbers — interpreter, Cranelift JIT, native C — are comparable.
//!
//! Run: `./run.sh` (writes spikes/results/s3.txt).

use std::time::Instant;

use cranelift::prelude::*;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Linkage, Module};

/// Builds `fn sum(n: i64) -> i64` returning 1 + 2 + ... + n.
fn build_sum(module: &mut JITModule) -> *const u8 {
    let mut ctx = module.make_context();
    let mut sig = module.make_signature();
    sig.params.push(AbiParam::new(types::I64));
    sig.returns.push(AbiParam::new(types::I64));
    ctx.func.signature = sig;

    let mut builder_ctx = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut ctx.func, &mut builder_ctx);
    let block = builder.create_block();
    builder.append_block_params_for_function_params(block);
    builder.switch_to_block(block);
    builder.seal_block(block);

    let n = builder.block_params(block)[0];
    let acc = Variable::new(0);
    let i = Variable::new(1);
    builder.declare_var(acc, types::I64);
    builder.declare_var(i, types::I64);
    let zero = builder.ins().iconst(types::I64, 0);
    let one = builder.ins().iconst(types::I64, 1);
    builder.def_var(acc, zero);
    builder.def_var(i, one);

    let header = builder.create_block();
    let body = builder.create_block();
    let exit = builder.create_block();
    builder.ins().jump(header, &[]);

    builder.switch_to_block(header);
    let current = builder.use_var(i);
    let keep_going = builder.ins().icmp(IntCC::SignedLessThanOrEqual, current, n);
    builder.ins().brif(keep_going, body, &[], exit, &[]);

    builder.switch_to_block(body);
    let current = builder.use_var(i);
    let total = builder.use_var(acc);
    let sum = builder.ins().iadd(total, current);
    builder.def_var(acc, sum);
    let next = builder.ins().iadd_imm(current, 1);
    builder.def_var(i, next);
    builder.ins().jump(header, &[]);

    builder.switch_to_block(exit);
    let result = builder.use_var(acc);
    builder.ins().return_(&[result]);

    builder.seal_block(header);
    builder.seal_block(body);
    builder.seal_block(exit);
    builder.finalize();

    let id = module
        .declare_function("sum", Linkage::Export, &ctx.func.signature)
        .expect("declare");
    module.define_function(id, &mut ctx).expect("define");
    module.clear_context(&mut ctx);
    module.finalize_definitions().expect("finalize");
    module.get_finalized_function(id)
}

/// Compiles and runs the kernel once with the given `opt_level`.
fn run_with(opt_level: &str) {
    let mut flag_builder = settings::builder();
    flag_builder.set("opt_level", opt_level).expect("opt_level");
    let isa_builder = cranelift_native::builder().expect("host isa");
    let isa = isa_builder
        .finish(settings::Flags::new(flag_builder))
        .expect("isa");
    let mut module = JITModule::new(JITBuilder::with_isa(
        isa,
        cranelift_module::default_libcall_names(),
    ));

    let compile_start = Instant::now();
    let pointer = build_sum(&mut module);
    let compile_ns = compile_start.elapsed().as_nanos();
    println!("S3 compile opt_level={opt_level} compile_ns={compile_ns}");

    // SAFETY: `build_sum` returned a pointer to a function with the signature
    // `extern "C" fn(i64) -> i64`, which is what this type describes.
    let sum: extern "C" fn(i64) -> i64 = unsafe { std::mem::transmute(pointer) };

    let n = 20_000_000i64;
    let expected = n * (n + 1) / 2;

    let mut samples = Vec::new();
    for _ in 0..5 {
        let start = Instant::now();
        let result = sum(n);
        let elapsed = start.elapsed().as_secs_f64() * 1e3;
        assert_eq!(result, expected, "wrong result");
        samples.push(elapsed);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    println!(
        "S3 run opt_level={opt_level} n={n} median_ms={:.3} min_ms={:.3}",
        samples[samples.len() / 2],
        samples[0]
    );
}

fn main() {
    run_with("none");
    run_with("speed");
}
