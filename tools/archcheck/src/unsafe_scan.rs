//! Unsafe-code policy.
//!
//! The architecture spec allows `unsafe` only in designated crates, and requires
//! every block to name the invariant it relies on. Both rules are mechanical
//! enough to check, so they are checked rather than trusted.

use std::fs;
use std::path::Path;

/// Scans every Rust source file under `dir`.
///
/// `allowed` selects between the two rules: a crate that is not on the allow-list
/// may contain no `unsafe` at all; an allow-listed crate may, but each occurrence
/// must be preceded by a `SAFETY:` comment within three lines.
pub(crate) fn check_crate(dir: &Path, crate_name: &str, allowed: bool) -> Vec<String> {
    let mut findings = Vec::new();
    for file in rust_sources(dir) {
        let Ok(text) = fs::read_to_string(&file) else {
            findings.push(format!("{}: unreadable", file.display()));
            continue;
        };
        findings.extend(check_source(&file, &text, crate_name, allowed));
    }
    findings
}

fn rust_sources(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn check_source(path: &Path, text: &str, crate_name: &str, allowed: bool) -> Vec<String> {
    // Test code is not compiled into the library and legitimately reaches into
    // internals, so it is outside the policy.
    let lines: Vec<&str> = text
        .lines()
        .take_while(|line| !line.trim_start().starts_with("#[cfg(test)]"))
        .collect();
    let mut findings = Vec::new();

    for (index, line) in lines.iter().enumerate() {
        if !contains_unsafe_token(line) {
            continue;
        }
        let number = index + 1;
        if !allowed {
            findings.push(format!(
                "{}:{number}: `unsafe` in `{crate_name}`, which is not on the allow-list (architecture spec §12)",
                path.display()
            ));
            continue;
        }
        if !has_safety_comment(&lines, index) {
            findings.push(format!(
                "{}:{number}: `unsafe` without a `// SAFETY:` comment in the three preceding lines",
                path.display()
            ));
        }
    }
    findings
}

/// True when the line contains the `unsafe` keyword as a token.
///
/// Comments and attributes are skipped first: a doc comment that says "Safety"
/// is documentation, not code, and `#![deny(unsafe_op_in_unsafe_fn)]` is a lint.
fn contains_unsafe_token(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with("#[") || trimmed.starts_with("#![") {
        return false;
    }
    let stripped = strip_string_literals(line);
    let bytes = stripped.as_bytes();
    let needle = b"unsafe";
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let before_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let after_ok =
                i + needle.len() == bytes.len() || !is_ident_byte(bytes[i + needle.len()]);
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Blanks out string literal contents so that a message mentioning `unsafe` is
/// not mistaken for the keyword.
fn strip_string_literals(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    let mut in_string = false;
    while let Some(ch) = chars.next() {
        if in_string {
            match ch {
                '\\' => {
                    chars.next();
                    out.push(' ');
                }
                '"' => {
                    in_string = false;
                    out.push('"');
                }
                _ => out.push(' '),
            }
        } else if ch == '"' {
            in_string = true;
            out.push('"');
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn has_safety_comment(lines: &[&str], index: usize) -> bool {
    let start = index.saturating_sub(3);
    lines[start..index]
        .iter()
        .any(|line| line.contains("SAFETY:"))
}

#[cfg(test)]
mod tests {
    use super::contains_unsafe_token;

    #[test]
    fn detects_unsafe_blocks_and_functions() {
        assert!(contains_unsafe_token("    let out = unsafe { &mut *out };"));
        assert!(contains_unsafe_token("pub unsafe fn f() {}"));
        assert!(contains_unsafe_token("unsafe impl Send for T {}"));
    }

    #[test]
    fn ignores_comments_attributes_and_identifiers() {
        assert!(!contains_unsafe_token("// SAFETY: unsafe is fine here"));
        assert!(!contains_unsafe_token("/// # Safety"));
        assert!(!contains_unsafe_token("#![deny(unsafe_op_in_unsafe_fn)]"));
        assert!(!contains_unsafe_token("#[allow(unsafe_code)]"));
        assert!(!contains_unsafe_token("let unsafe_code = 1;"));
        assert!(!contains_unsafe_token("unsafe_code = \"deny\""));
        assert!(!contains_unsafe_token("let msg = \"unsafe in a string\";"));
    }
}
