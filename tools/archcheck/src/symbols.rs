//! C ABI symbol-surface checks.
//!
//! The header is the contract, so the set of functions it declares and the set of
//! `moonln_` symbols the library actually exports must be the same set. A symbol
//! in the library but not the header is an undocumented commitment; a symbol in
//! the header but not the library is a link error waiting for a customer.
//!
//! `ffi/abi-symbols.txt` is the reviewed baseline of that set. Comparing the
//! library with the baseline as well turns every public surface change into a
//! visible diff in a file a reviewer reads, which is the part the header and
//! library comparison cannot provide: both sides can change together and still be
//! wrong.

/// Removes C comments so declarations inside them are not mistaken for code.
pub(crate) fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            out.push(' ');
        } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

/// Every `moonln_*` function declared by the header, in declaration order.
pub(crate) fn header_functions(header: &str) -> Vec<String> {
    let text = strip_comments(header);
    let bytes = text.as_bytes();
    let mut names = Vec::new();
    let mut i = 0;

    while i + 7 <= bytes.len() {
        if &bytes[i..i + 7] == b"moonln_" {
            let start = i;
            let mut end = i + 7;
            while end < bytes.len()
                && (bytes[end].is_ascii_lowercase()
                    || bytes[end].is_ascii_digit()
                    || bytes[end] == b'_')
            {
                end += 1;
            }
            let mut next = end;
            while next < bytes.len() && bytes[next].is_ascii_whitespace() {
                next += 1;
            }
            let is_call = next < bytes.len() && bytes[next] == b'(';
            let line_start = text[..start].rfind('\n').map_or(0, |p| p + 1);
            let is_macro = text[line_start..start].trim_start().starts_with("#define");
            if is_call && !is_macro {
                names.push(text[start..end].to_string());
            }
            i = end;
        } else {
            i += 1;
        }
    }

    names.sort();
    names.dedup();
    names
}

/// The reviewed baseline from `ffi/abi-symbols.txt`: `#` comments and blank lines
/// are ignored, everything else is one symbol name.
pub(crate) fn baseline_symbols(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Every `moonln_*` symbol defined by the library, from `nm -g --defined-only`.
pub(crate) fn library_symbols(nm_output: &str) -> Vec<String> {
    let mut names: Vec<String> = nm_output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let _address = fields.next()?;
            let kind = fields.next()?;
            let name = fields.next()?;
            let defined = matches!(
                kind,
                "T" | "t" | "W" | "w" | "D" | "d" | "B" | "b" | "R" | "r"
            );
            (defined && name.starts_with("moonln_")).then(|| name.to_string())
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::{baseline_symbols, header_functions, library_symbols, strip_comments};

    #[test]
    fn finds_declared_functions_and_ignores_types_and_macros() {
        let header = r#"
            /* moonln_ignored_in_comment(); */
            typedef struct moonln_runtime moonln_runtime_t;
            #define MOONLN_STATIC_ASSERT(c, m) _Static_assert(c, m)
            moonln_status_t moonln_abi_version(moonln_abi_version_t *out);
            const char *moonln_status_name(moonln_status_t code);
            MOONLN_STATIC_ASSERT(sizeof(moonln_status_t) == 4, "x");
        "#;
        assert_eq!(
            header_functions(header),
            ["moonln_abi_version", "moonln_status_name"]
        );
    }

    #[test]
    fn strips_line_and_block_comments() {
        let text = "a /* b\nc */ d // e\nf";
        let stripped = strip_comments(text);
        assert!(!stripped.contains('b'));
        assert!(!stripped.contains('e'));
        assert!(stripped.contains('a'));
        assert!(stripped.contains('f'));
    }

    #[test]
    fn reads_the_baseline_without_comments() {
        let text = "# a comment\n\nmoonln_status_name\nmoonln_abi_version\nmoonln_status_name\n";
        assert_eq!(
            baseline_symbols(text),
            ["moonln_abi_version", "moonln_status_name"]
        );
    }

    #[test]
    fn reads_defined_symbols_only() {
        let nm = "\
0000000000001234 T moonln_abi_version
0000000000001250 T moonln_status_name
                 U malloc
0000000000000000 t internal_helper
0000000000000000 D moonln_data
";
        assert_eq!(
            library_symbols(nm),
            ["moonln_abi_version", "moonln_data", "moonln_status_name"]
        );
    }
}
