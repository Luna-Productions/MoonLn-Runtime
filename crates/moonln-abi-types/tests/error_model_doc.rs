//! The error model's status table must agree with this crate.
//!
//! `docs/02-interop/error-model.md` restates every status code, its number and its
//! failure class. That restatement is useful — a host author reads the document,
//! not the enum — and it is exactly the kind of copy that drifts silently. This
//! test makes the copy checked: the document is the input, the enum is the
//! authority, and a disagreement fails `cargo test` in the commit that causes it.
//!
//! The document is read with `include_str!`, so the test does not depend on the
//! working directory.

use moonln_abi_types::Status;

const ERROR_MODEL: &str = include_str!("../../../docs/02-interop/error-model.md");

/// One `| \`MOONLN_X\` | 3 | CLASS | ... |` row of the document's table.
struct Row {
    name: String,
    code: u32,
    class: String,
}

fn rows() -> Vec<Row> {
    ERROR_MODEL
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("| `MOONLN_")?;
            let (suffix, columns) = rest.split_once('`')?;
            // `columns` starts with the closing `|` of the name cell, so the first
            // field is empty and must be skipped.
            let mut fields = columns
                .split('|')
                .map(str::trim)
                .filter(|field| !field.is_empty());
            let code = fields.next()?.parse().ok()?;
            let class = fields.next()?.to_string();
            Some(Row {
                name: format!("MOONLN_{suffix}"),
                code,
                class,
            })
        })
        .collect()
}

#[test]
fn the_document_lists_every_code_exactly_once() {
    let rows = rows();
    assert_eq!(
        rows.len(),
        Status::ALL.len(),
        "the error model must have one row per status code"
    );

    let documented: Vec<u32> = rows.iter().map(|row| row.code).collect();
    let known: Vec<u32> = Status::ALL
        .iter()
        .map(|status| status.raw() as u32)
        .collect();
    assert_eq!(documented, known, "the rows must be the codes, in order");
}

#[test]
fn every_row_names_the_status_the_runtime_names() {
    for row in rows() {
        let status = Status::from_raw(row.code as i32);
        assert_eq!(
            row.name,
            status.name().to_ascii_uppercase(),
            "the document's name for code {} disagrees with the runtime",
            row.code
        );
    }
}

#[test]
fn every_row_states_the_class_the_runtime_assigns() {
    for row in rows() {
        let status = Status::from_raw(row.code as i32);
        if row.class == "—" {
            assert_eq!(
                status,
                Status::OK,
                "only MOONLN_OK may have no failure class"
            );
            continue;
        }

        assert_eq!(
            row.class,
            status.failure_class().name().to_ascii_uppercase(),
            "the document classifies code {} differently from the runtime",
            row.code
        );
    }
}
