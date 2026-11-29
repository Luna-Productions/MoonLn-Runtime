//! Spike S2 — register-interpreter dispatch throughput.
//!
//! Question: how much does a register-based bytecode interpreter cost against
//! native code, and does the dispatch strategy matter?
//!
//! One instruction set, three kernels, two dispatch loops:
//!
//! * `match` — `match` on an enum, the shape a Rust interpreter naturally takes;
//! * `table` — an array of handler function pointers, the shape a C interpreter
//!   with computed goto approximates.
//!
//! The native baseline is the same three kernels written in C and compiled with
//! `cc -O2` (`bench.c`), so the ratio is against real code, not against a guess.
//!
//! Run: `./run.sh` (writes spikes/results/s2.txt).

use std::hint::black_box;
use std::time::Instant;

const REGS: usize = 16;
const REPS: usize = 5;

#[derive(Clone, Copy, Debug)]
enum Instr {
    Load { dst: u8, imm: i64 },
    Add { dst: u8, a: u8, b: u8 },
    AddImm { dst: u8, a: u8, imm: i64 },
    LtImm { dst: u8, a: u8, imm: i64 },
    JmpIfFalse { cond: u8, target: u32 },
    Jmp { target: u32 },
    Mov { dst: u8, src: u8 },
    Ret { src: u8 },
}

/// Opcode of an instruction, resolved once when the program is loaded rather
/// than on every dispatch. Real interpreters decode an opcode byte; this is the
/// same information in a form the table can index directly.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Op {
    Load,
    Add,
    AddImm,
    LtImm,
    JmpIfFalse,
    Jmp,
    Mov,
    Ret,
}

#[derive(Clone, Copy)]
struct Decoded {
    op: Op,
    instr: Instr,
}

impl Instr {
    fn opcode(self) -> Op {
        match self {
            Instr::Load { .. } => Op::Load,
            Instr::Add { .. } => Op::Add,
            Instr::AddImm { .. } => Op::AddImm,
            Instr::LtImm { .. } => Op::LtImm,
            Instr::JmpIfFalse { .. } => Op::JmpIfFalse,
            Instr::Jmp { .. } => Op::Jmp,
            Instr::Mov { .. } => Op::Mov,
            Instr::Ret { .. } => Op::Ret,
        }
    }
}

struct Vm {
    regs: [i64; REGS],
    pc: usize,
    program: Vec<Decoded>,
}

impl Vm {
    fn new(program: Vec<Instr>) -> Self {
        Self {
            regs: [0; REGS],
            pc: 0,
            program: program
                .into_iter()
                .map(|instr| Decoded {
                    op: instr.opcode(),
                    instr,
                })
                .collect(),
        }
    }

    /// Dispatch through `match`.
    fn run_match(&mut self) -> i64 {
        loop {
            let instr = self.program[self.pc].instr;
            self.pc += 1;
            match instr {
                Instr::Load { dst, imm } => self.regs[dst as usize] = imm,
                Instr::Add { dst, a, b } => {
                    self.regs[dst as usize] =
                        self.regs[a as usize].wrapping_add(self.regs[b as usize]);
                }
                Instr::AddImm { dst, a, imm } => {
                    self.regs[dst as usize] = self.regs[a as usize].wrapping_add(imm);
                }
                Instr::LtImm { dst, a, imm } => {
                    self.regs[dst as usize] = i64::from(self.regs[a as usize] < imm);
                }
                Instr::JmpIfFalse { cond, target } => {
                    if self.regs[cond as usize] == 0 {
                        self.pc = target as usize;
                    }
                }
                Instr::Jmp { target } => self.pc = target as usize,
                Instr::Mov { dst, src } => self.regs[dst as usize] = self.regs[src as usize],
                Instr::Ret { src } => return self.regs[src as usize],
            }
        }
    }

    /// Dispatch through a table of handler function pointers.
    fn run_table(&mut self) -> i64 {
        let table = dispatch_table();
        loop {
            let decoded = self.program[self.pc];
            self.pc += 1;
            let handler = table[decoded.op as usize];
            match handler(self, decoded.instr) {
                Step::Continue => {}
                Step::Return(value) => return value,
            }
        }
    }
}

enum Step {
    Continue,
    Return(i64),
}

type Handler = fn(&mut Vm, Instr) -> Step;

/// The table is indexed by the enum discriminant, so the order must match.
fn dispatch_table() -> [Handler; 8] {
    [
        |vm, instr| {
            if let Instr::Load { dst, imm } = instr {
                vm.regs[dst as usize] = imm;
            }
            Step::Continue
        },
        |vm, instr| {
            if let Instr::Add { dst, a, b } = instr {
                vm.regs[dst as usize] = vm.regs[a as usize].wrapping_add(vm.regs[b as usize]);
            }
            Step::Continue
        },
        |vm, instr| {
            if let Instr::AddImm { dst, a, imm } = instr {
                vm.regs[dst as usize] = vm.regs[a as usize].wrapping_add(imm);
            }
            Step::Continue
        },
        |vm, instr| {
            if let Instr::LtImm { dst, a, imm } = instr {
                vm.regs[dst as usize] = i64::from(vm.regs[a as usize] < imm);
            }
            Step::Continue
        },
        |vm, instr| {
            if let Instr::JmpIfFalse { cond, target } = instr {
                if vm.regs[cond as usize] == 0 {
                    vm.pc = target as usize;
                }
            }
            Step::Continue
        },
        |vm, instr| {
            if let Instr::Jmp { target } = instr {
                vm.pc = target as usize;
            }
            Step::Continue
        },
        |vm, instr| {
            if let Instr::Mov { dst, src } = instr {
                vm.regs[dst as usize] = vm.regs[src as usize];
            }
            Step::Continue
        },
        |vm, instr| {
            if let Instr::Ret { src } = instr {
                return Step::Return(vm.regs[src as usize]);
            }
            Step::Return(0)
        },
    ]
}

// ------------------------------------------------------------- programs -----

/// r0 = sum(1..=n)
fn program_sum(n: i64) -> Vec<Instr> {
    vec![
        Instr::Load { dst: 0, imm: 0 },
        Instr::Load { dst: 1, imm: 1 },
        Instr::LtImm {
            dst: 3,
            a: 1,
            imm: n + 1,
        },
        Instr::JmpIfFalse { cond: 3, target: 7 },
        Instr::Add { dst: 0, a: 0, b: 1 },
        Instr::AddImm { dst: 1, a: 1, imm: 1 },
        Instr::Jmp { target: 2 },
        Instr::Ret { src: 0 },
    ]
}

/// r0 = fib(n), iterative
fn program_fib(n: i64) -> Vec<Instr> {
    vec![
        Instr::Load { dst: 0, imm: 0 },
        Instr::Load { dst: 1, imm: 1 },
        Instr::Load { dst: 2, imm: 0 },
        Instr::LtImm { dst: 5, a: 2, imm: n },
        Instr::JmpIfFalse { cond: 5, target: 10 },
        Instr::Add { dst: 3, a: 0, b: 1 },
        Instr::Mov { dst: 0, src: 1 },
        Instr::Mov { dst: 1, src: 3 },
        Instr::AddImm { dst: 2, a: 2, imm: 1 },
        Instr::Jmp { target: 3 },
        Instr::Ret { src: 0 },
    ]
}

/// Nested loops: r0 += i * j
fn program_nested(outer: i64, inner: i64) -> Vec<Instr> {
    vec![
        Instr::Load { dst: 0, imm: 0 },
        Instr::Load { dst: 1, imm: 0 },
        Instr::LtImm {
            dst: 7,
            a: 1,
            imm: outer,
        },
        Instr::JmpIfFalse { cond: 7, target: 13 },
        Instr::Load { dst: 2, imm: 0 },
        Instr::LtImm {
            dst: 8,
            a: 2,
            imm: inner,
        },
        Instr::JmpIfFalse { cond: 8, target: 11 },
        Instr::Add { dst: 3, a: 1, b: 2 },
        Instr::Add { dst: 0, a: 0, b: 3 },
        Instr::AddImm { dst: 2, a: 2, imm: 1 },
        Instr::Jmp { target: 5 },
        Instr::AddImm { dst: 1, a: 1, imm: 1 },
        Instr::Jmp { target: 2 },
        Instr::Ret { src: 0 },
    ]
}

// ------------------------------------------------------------- harness ------

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    samples[samples.len() / 2]
}

fn bench(name: &str, program: Vec<Instr>, dispatch: &str, expected: i64) {
    let mut samples = Vec::with_capacity(REPS);
    for _ in 0..REPS {
        let mut vm = Vm::new(program.clone());
        let start = Instant::now();
        let result = match dispatch {
            "match" => vm.run_match(),
            _ => vm.run_table(),
        };
        let elapsed = start.elapsed().as_secs_f64() * 1e3;
        assert_eq!(black_box(result), expected, "{name}/{dispatch} wrong result");
        samples.push(elapsed);
    }
    println!(
        "S2 {name} {dispatch} median_ms={:.3} min_ms={:.3}",
        median(samples.clone()),
        samples.iter().copied().fold(f64::INFINITY, f64::min)
    );
}

fn main() {
    let sum_n = 20_000_000i64;
    let fib_n = 3_000_000i64;
    let (outer, inner) = (3_000i64, 3_000i64);

    let expected_sum = sum_n * (sum_n + 1) / 2;
    let expected_nested = (0..outer)
        .map(|i| (0..inner).map(|j| i + j).sum::<i64>())
        .sum::<i64>();
    let mut fib = (0i64, 1i64);
    for _ in 0..fib_n {
        let next = fib.0 + fib.1;
        fib = (fib.1, next);
    }

    bench("sum", program_sum(sum_n), "match", expected_sum);
    bench("sum", program_sum(sum_n), "table", expected_sum);
    bench("fib", program_fib(fib_n), "match", fib.0);
    bench("fib", program_fib(fib_n), "table", fib.0);
    bench("nested", program_nested(outer, inner), "match", expected_nested);
    bench("nested", program_nested(outer, inner), "table", expected_nested);
}
