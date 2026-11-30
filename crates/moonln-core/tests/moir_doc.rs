//! The MoIR v0 specification must agree with the implementation.
//!
//! `docs/02-interop/moir-v0.md` is what a compiler author reads before writing a
//! single line: it states the byte layout, the opcode numbers, the mnemonics, the
//! limits and one worked example. Every one of those is a copy of a fact that lives
//! in `moir.rs`, and a copy drifts. This test makes the copy checked: the document
//! is the input, the code is the authority, and a disagreement fails `cargo test`
//! in the commit that causes it.
//!
//! `include_str!` is used so the test does not depend on the working directory.

use moonln_core::{
    encode, program, Context, Op, Program, DEFAULT_STEP_BUDGET, HEADER_BYTES, MAX_MODULE_BYTES,
    MAX_STACK,
};

const MOIR_DOC: &str = include_str!("../../../docs/02-interop/moir-v0.md");

/// The table rows of the section whose heading starts with `heading`.
fn section_rows(heading: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut inside = false;
    let mut past_separator = false;
    for line in MOIR_DOC.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            inside = line.starts_with(heading);
            past_separator = false;
            continue;
        }
        if !inside || !line.starts_with('|') {
            continue;
        }
        let cells: Vec<String> = line
            .trim_matches('|')
            .split('|')
            .map(|cell| cell.trim().to_string())
            .collect();
        if cells
            .iter()
            .all(|cell| cell.chars().all(|c| c == '-' || c == ':'))
        {
            past_separator = true;
            continue;
        }
        // The first row is the table's own header, not data.
        if past_separator {
            rows.push(cells);
        }
    }
    rows
}

fn code_span(cell: &str) -> String {
    cell.trim_matches('`').to_string()
}

/// `1 MiB`, `1 048 576` and `256 values` all have to be readable as one number.
fn number(text: &str) -> u64 {
    let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    let value: u64 = digits.parse().expect("a number in the table");
    if text.contains("MiB") {
        value * 1024 * 1024
    } else {
        value
    }
}

#[test]
fn the_header_layout_matches_the_decoder() {
    let rows = section_rows("## 2. Image layout");
    assert!(!rows.is_empty(), "section 2 must have a layout table");

    let mut fields = Vec::new();
    for row in &rows {
        assert_eq!(row.len(), 4, "layout row has four columns: {row:?}");
        let size = if row[1].chars().any(|c| c.is_ascii_digit()) {
            number(&row[1])
        } else {
            0
        };
        fields.push((number(&row[0]), size, code_span(&row[2])));
    }

    let expected = [
        (0_u64, 4_u64, "magic"),
        (4, 2, "version"),
        (6, 2, "flags"),
        (8, 4, "count"),
        (HEADER_BYTES as u64, 0, "instrs"),
    ];
    assert_eq!(
        fields.len(),
        expected.len(),
        "one row per header field: {fields:?}"
    );
    for (documented, known) in fields.iter().zip(expected.iter()) {
        assert_eq!(
            (documented.0, documented.2.as_str()),
            (known.0, known.2),
            "the document and the decoder disagree about where a field starts"
        );
        if known.1 != 0 {
            assert_eq!(
                documented.1, known.1,
                "field {} has the wrong size",
                known.2
            );
        }
    }
    // The four fields before the instruction stream must add up to the header.
    let described: u64 = expected[..4].iter().map(|(_, size, _)| size).sum();
    assert_eq!(
        described, HEADER_BYTES as u64,
        "the described fields must cover exactly the header"
    );
}

#[test]
fn the_opcode_table_matches_the_instruction_set() {
    let rows = section_rows("## 3. Instruction set");
    assert_eq!(rows.len(), 8, "v0 has eight opcodes: {rows:?}");

    let all = [
        Op::Const(0),
        Op::Add,
        Op::Sub,
        Op::Mul,
        Op::Div,
        Op::Dup,
        Op::Drop,
        Op::Ret,
    ];
    for (row, op) in rows.iter().zip(all.iter()) {
        assert_eq!(row.len(), 5, "opcode row has five columns: {row:?}");
        let documented_opcode =
            u8::from_str_radix(&code_span(&row[0])[2..], 16).expect("an opcode written as 0xNN");
        assert_eq!(
            documented_opcode,
            op.opcode(),
            "the document and `Op::opcode` disagree about {}",
            row[1]
        );
        assert_eq!(
            code_span(&row[1]),
            op.mnemonic(),
            "the document names opcode {documented_opcode:#04x} differently from the runtime"
        );

        // The encoding column states the width, either as a byte count or as
        // "opcode" for the one-byte case.
        let encoding = &row[2];
        if let Some(start) = encoding.find('(') {
            let bytes: usize = encoding[start + 1..]
                .split_whitespace()
                .next()
                .and_then(|word| word.parse().ok())
                .expect("a byte count in the encoding column");
            assert_eq!(
                bytes,
                op.encoded_len(),
                "the document and `Op::encoded_len` disagree about {}",
                row[1]
            );
        } else {
            assert_eq!(
                op.encoded_len(),
                1,
                "{} is documented as one byte but is not",
                row[1]
            );
        }
    }
}

#[test]
fn the_limits_table_matches_the_constants() {
    let rows = section_rows("## 5. Execution");
    assert_eq!(rows.len(), 3, "three limits are documented: {rows:?}");

    let expected = [
        (MAX_MODULE_BYTES as u64, "MAX_MODULE_BYTES"),
        (MAX_STACK as u64, "MAX_STACK"),
        (DEFAULT_STEP_BUDGET, "DEFAULT_STEP_BUDGET"),
    ];
    for (row, (value, name)) in rows.iter().zip(expected.iter()) {
        assert_eq!(row.len(), 3, "limit row has three columns: {row:?}");
        assert_eq!(code_span(&row[2]), *name, "the row must name the constant");
        assert_eq!(
            number(&row[1]),
            *value,
            "{name} is documented as {} but is {value}",
            row[1]
        );
    }
}

/// The bytes of the fenced block in section 6, in order.
fn worked_example_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut inside = false;
    for line in MOIR_DOC.lines() {
        if line.trim_start().starts_with("```") {
            inside = !inside;
            continue;
        }
        if !inside {
            continue;
        }
        // Each line is `4d 4c 49 52   magic "MLIR"`: hex words, then a comment.
        for word in line.split_whitespace() {
            if word.len() != 2 || !word.chars().all(|c| c.is_ascii_hexdigit()) {
                break;
            }
            bytes.push(u8::from_str_radix(word, 16).expect("two hex digits"));
        }
    }
    bytes
}

#[test]
fn the_worked_example_is_the_image_the_encoder_produces() {
    let documented = worked_example_bytes();
    let ops = [
        Op::Const(2),
        Op::Const(3),
        Op::Add,
        Op::Const(4),
        Op::Mul,
        Op::Ret,
    ];
    assert_eq!(
        documented,
        encode(&ops),
        "the worked example must be the bytes the runtime accepts"
    );
    assert!(
        MOIR_DOC.contains(&format!("The image is {} bytes", documented.len())),
        "the document must state the length of its own example"
    );
    assert!(
        MOIR_DOC.contains("`2 3 add 4 mul ret` computes `(2 + 3) * 4 = 20`"),
        "the document must state the result its example produces"
    );

    // And the example must do what the document says it does.
    let decoded = Program::decode(&documented).expect("the example decodes");
    assert_eq!(
        decoded,
        program(&ops),
        "the example is the program it claims"
    );
    let mut context = Context::new();
    let module = context.load(&documented).expect("the example verifies");
    assert_eq!(context.run(module), Ok(20), "the example returns 20");
}
