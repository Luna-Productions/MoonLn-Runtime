//! Documentation integrity check for the MoonLn repository.
//!
//! Fails on the mechanical defects a reviewer should not have to hunt for:
//!
//! 1. a relative link or heading anchor that does not resolve;
//! 2. a Markdown table whose rows disagree on column count;
//! 3. an unclosed code fence;
//! 4. a requirement identifier referenced but not defined in the register;
//! 5. a document under `docs/` unreachable from `docs/README.md`;
//! 6. an ADR file missing from `docs/03-decisions/ADR-index.md`;
//! 7. an ADR whose status disagrees with its row in that index;
//! 8. a path the repository map marks `exists` that is not on disk;
//! 9. a runtime crate with no row in the implementation status table.
//!
//! Standard library only: the check must run on a bare checkout, before any
//! dependency is fetched.
//!
//! Usage: `cargo run --quiet --manifest-path tools/doccheck/Cargo.toml`

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

const REQUIREMENTS_DOC: &str = "docs/00-audit/requirements-and-risks.md";
const INDEX_DOC: &str = "docs/README.md";
const ADR_DIR: &str = "docs/03-decisions";
const ADR_INDEX: &str = "docs/03-decisions/ADR-index.md";
const SKIP_DIRS: [&str; 4] = [".git", ".openhands", "node_modules", "target"];
const STRUCTURE_MAP: &str = "docs/01-architecture/repository-structure.md";
const STATUS_DOC: &str = "docs/00-audit/implementation-status.md";

mod map;

/// The four states an ADR may be in. Anything else is a typo or an invention.
const STATUS_KEYWORDS: [&str; 4] = ["proposed", "accepted", "rejected", "superseded"];

fn main() -> ExitCode {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(default_root);
    let root = normalize(&root);

    let docs = match read_docs(&root) {
        Ok(docs) => docs,
        Err(err) => {
            eprintln!("error: cannot read documentation: {err}");
            return ExitCode::FAILURE;
        }
    };

    let mut findings = Vec::new();
    findings.extend(check_links(&root, &docs));
    findings.extend(check_tables(&root, &docs));
    findings.extend(check_fences(&root, &docs));
    findings.extend(check_ids(&root, &docs));
    findings.extend(check_reachability(&root, &docs));
    findings.extend(check_adr_index(&root, &docs));
    findings.extend(check_adr_status(&root, &docs));
    findings.extend(check_repository_map(&root, &docs));
    findings.extend(check_status_coverage(&root, &docs));

    for finding in &findings {
        eprintln!("error: {finding}");
    }
    println!(
        "checked {} documents, {} problem(s)",
        docs.len(),
        findings.len()
    );

    if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The repository root: two levels above this crate, so the tool works from any
/// working directory, including a `cargo run` that starts inside `tools/doccheck`.
fn default_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    match manifest.parent().and_then(Path::parent) {
        Some(repo) if repo.join(INDEX_DOC).exists() => repo.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Lexically resolve `.` and `..` so paths can be compared without touching disk.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn read_docs(root: &Path) -> std::io::Result<HashMap<PathBuf, String>> {
    let mut docs = HashMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if path.is_dir() {
                if !SKIP_DIRS.contains(&name) {
                    stack.push(path);
                }
            } else if path.extension().and_then(|e| e.to_str()) == Some("md") {
                docs.insert(path.clone(), fs::read_to_string(&path)?);
            }
        }
    }
    Ok(docs)
}

/// A local link: its raw target, the path it resolves to, and any anchor.
struct Link {
    raw: String,
    target: PathBuf,
    anchor: String,
}

fn links(source: &Path, text: &str) -> Vec<Link> {
    let mut found = Vec::new();
    for line in prose(text).lines() {
        let mut i = 0;
        while let Some(open) = line[i..].find("](") {
            let start = i + open + 2;
            let Some(close) = line[start..].find(')') else {
                break;
            };
            let raw = line[start..start + close].trim();
            i = start + close;
            if raw.starts_with("http://")
                || raw.starts_with("https://")
                || raw.starts_with("mailto:")
            {
                continue;
            }
            if let Some(anchor) = raw.strip_prefix('#') {
                found.push(Link {
                    raw: raw.to_string(),
                    target: source.to_path_buf(),
                    anchor: anchor.to_string(),
                });
                continue;
            }
            let (file, anchor) = match raw.split_once('#') {
                Some((file, anchor)) => (file, anchor),
                None => (raw, ""),
            };
            found.push(Link {
                raw: raw.to_string(),
                target: normalize(&source.parent().unwrap_or(Path::new("")).join(file)),
                anchor: anchor.to_string(),
            });
        }
    }
    found
}

/// Remove fenced code blocks: links, tables and identifiers inside them are
/// examples, not claims about this repository.
fn prose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// GitHub-style heading anchor. Accepts the heading with or without its `#`s.
fn anchor_of(heading: &str) -> String {
    let mut out = String::new();
    let text = heading.trim().trim_start_matches('#').trim().to_lowercase();
    for ch in text.chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('-');
        }
    }
    out
}

fn anchors(text: &str) -> HashSet<String> {
    prose(text)
        .lines()
        .filter(|line| line.starts_with('#'))
        .map(anchor_of)
        .collect()
}

fn check_links(root: &Path, docs: &HashMap<PathBuf, String>) -> Vec<String> {
    let mut findings = Vec::new();
    for (path, text) in docs {
        for link in links(path, text) {
            if !link.target.exists() {
                findings.push(format!(
                    "{}: missing file {}",
                    display(root, path),
                    link.raw
                ));
                continue;
            }
            if link.anchor.is_empty()
                || link.target.extension().and_then(|e| e.to_str()) != Some("md")
            {
                continue;
            }
            match docs.get(&link.target) {
                Some(target_text) if !anchors(target_text).contains(&link.anchor) => {
                    findings.push(format!(
                        "{}: missing anchor {}",
                        display(root, path),
                        link.raw
                    ));
                }
                None => {}
                _ => {}
            }
        }
    }
    findings
}

fn check_tables(root: &Path, docs: &HashMap<PathBuf, String>) -> Vec<String> {
    let mut findings = Vec::new();
    for (path, text) in docs {
        let mut block: Vec<&str> = Vec::new();
        let mut flush = |block: &mut Vec<&str>| {
            if block.len() < 2 {
                block.clear();
                return;
            }
            let counts: HashSet<usize> = block
                .iter()
                .map(|row| row.replace("\\|", "").matches('|').count())
                .collect();
            if counts.len() > 1 {
                let mut sorted: Vec<_> = counts.into_iter().collect();
                sorted.sort_unstable();
                findings.push(format!(
                    "{}: table starting {:?} has {sorted:?} columns",
                    display(root, path),
                    block[0].trim()
                ));
            }
            block.clear();
        };
        let prose_text = prose(text);
        for line in prose_text.lines() {
            if line.trim_start().starts_with('|') {
                block.push(line);
            } else {
                flush(&mut block);
            }
        }
        flush(&mut block);
    }
    findings
}

fn check_fences(root: &Path, docs: &HashMap<PathBuf, String>) -> Vec<String> {
    docs.iter()
        .filter(|(_, text)| {
            text.lines()
                .filter(|l| l.trim_start().starts_with("```"))
                .count()
                % 2
                != 0
        })
        .map(|(path, _)| format!("{}: unbalanced code fences", display(root, path)))
        .collect()
}

fn check_ids(root: &Path, docs: &HashMap<PathBuf, String>) -> Vec<String> {
    let register = root.join(REQUIREMENTS_DOC);
    let Ok(register_text) = fs::read_to_string(&register) else {
        return vec![format!(
            "{REQUIREMENTS_DOC}: not found, cannot verify requirement ids"
        )];
    };
    let defined = identifiers(&register_text);

    let mut findings = Vec::new();
    for (path, text) in docs {
        for id in identifiers(&prose(text)) {
            if !defined.contains(&id) {
                findings.push(format!(
                    "{}: undefined requirement id {id}",
                    display(root, path)
                ));
            }
        }
    }
    findings.sort();
    findings.dedup();
    findings
}

/// Requirement identifiers written as `C-01`-style code spans.
fn identifiers(text: &str) -> HashSet<String> {
    let mut found = HashSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        let span = &after[..close];
        if is_identifier(span) {
            found.insert(span.to_string());
        }
        rest = &after[close + 1..];
    }
    found
}

fn is_identifier(candidate: &str) -> bool {
    let bytes = candidate.as_bytes();
    bytes.len() == 4
        && matches!(bytes[0], b'C' | b'D' | b'P' | b'O' | b'A' | b'R')
        && bytes[1] == b'-'
        && bytes[2].is_ascii_digit()
        && bytes[3].is_ascii_digit()
}

fn check_reachability(root: &Path, docs: &HashMap<PathBuf, String>) -> Vec<String> {
    let start = root.join(INDEX_DOC);
    let mut seen: HashSet<PathBuf> = HashSet::from([start.clone()]);
    let mut queue = VecDeque::from([start]);

    while let Some(current) = queue.pop_front() {
        let Some(text) = docs.get(&current) else {
            continue;
        };
        for link in links(&current, text) {
            if link.target.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            if docs.contains_key(&link.target) && seen.insert(link.target.clone()) {
                queue.push_back(link.target);
            }
        }
    }

    let docs_root = root.join("docs");
    let mut findings: Vec<String> = docs
        .keys()
        .filter(|path| path.starts_with(&docs_root) && !seen.contains(*path))
        .map(|path| format!("{}: not reachable from {INDEX_DOC}", display(root, path)))
        .collect();
    findings.sort();
    findings
}

fn check_adr_index(root: &Path, docs: &HashMap<PathBuf, String>) -> Vec<String> {
    let index = root.join(ADR_INDEX);
    let Some(index_text) = docs.get(&index) else {
        return vec![format!("{ADR_INDEX}: not found")];
    };
    let listed: HashSet<PathBuf> = links(&index, index_text)
        .into_iter()
        .filter(|link| link.target.extension().and_then(|e| e.to_str()) == Some("md"))
        .map(|link| link.target)
        .collect();

    let adr_dir = root.join(ADR_DIR);
    let mut findings: Vec<String> = docs
        .keys()
        .filter(|path| path.parent() == Some(adr_dir.as_path()))
        .filter(|path| path != &&index)
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| name.starts_with("ADR-"))
        })
        .filter(|path| !listed.contains(*path))
        .map(|path| format!("{}: ADR is not listed in {ADR_INDEX}", display(root, path)))
        .collect();
    findings.sort();
    findings
}

/// Every ADR must state the same status in its own header and in its index row.
/// The date may differ; the state may not. `docs/README.md` deliberately carries
/// no per-ADR status, so there is no third copy to drift.
fn check_adr_status(root: &Path, docs: &HashMap<PathBuf, String>) -> Vec<String> {
    let index = root.join(ADR_INDEX);
    let Some(index_text) = docs.get(&index) else {
        return Vec::new();
    };

    let mut indexed: HashMap<PathBuf, String> = HashMap::new();
    for line in prose(index_text).lines() {
        let line = line.trim();
        if !line.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        if cells.len() < 3 {
            continue;
        }
        let Some(adr) = links(&index, line)
            .into_iter()
            .find(|link| is_adr_path(&link.target))
        else {
            continue;
        };
        // The index section precedes the review sheet, so the first row wins.
        if indexed.contains_key(&adr.target) {
            continue;
        }
        if let Some(keyword) = status_keyword(cells[2]) {
            indexed.insert(adr.target.clone(), keyword);
        }
    }

    let adr_dir = root.join(ADR_DIR);
    let mut findings: Vec<String> = docs
        .iter()
        .filter(|(path, _)| {
            **path != index && path.parent() == Some(adr_dir.as_path()) && is_adr_path(path)
        })
        .flat_map(|(path, text)| {
            let name = display(root, path);
            let Some(own) = adr_status(text) else {
                return vec![format!("{name}: no `| Status |` row in the header table")];
            };
            if !STATUS_KEYWORDS.contains(&own.as_str()) {
                return vec![format!(
                    "{name}: status \"{own}\" is not one of Proposed, Accepted, Rejected, Superseded"
                )];
            }
            match indexed.get(path) {
                Some(listed) if *listed == own => Vec::new(),
                Some(listed) => vec![format!(
                    "{name}: says \"{own}\" but {ADR_INDEX} says \"{listed}\""
                )],
                None => vec![format!(
                    "{name}: no status row in {ADR_INDEX}, so the two cannot be compared"
                )],
            }
        })
        .collect();
    findings.sort();
    findings
}

/// Every path the repository map marks `exists` must be on disk.
///
/// The map is the document a newcomer uses to learn what is real. A path marked
/// `exists` that is not there is either a deleted component the map still sells or
/// a component the map moved — both send someone to the wrong place.
fn check_repository_map(root: &Path, docs: &HashMap<PathBuf, String>) -> Vec<String> {
    let path = root.join(STRUCTURE_MAP);
    let Some(text) = docs.get(&path) else {
        return vec![format!("{STRUCTURE_MAP}: not found")];
    };

    map::entries(text)
        .into_iter()
        .filter(|entry| entry.claims_exists)
        .filter(|entry| !root.join(&entry.path).exists())
        .map(|entry| {
            format!(
                "{STRUCTURE_MAP}: `{}` is marked exists but is not in the repository",
                entry.path
            )
        })
        .collect()
}

/// Every crate under `crates/` must appear in the implementation status table.
///
/// The status table is where "what exists and how well is it tested" is answered.
/// A crate that is missing from it is a component nobody can assess, which is how
/// a half-finished subsystem becomes invisible.
fn check_status_coverage(root: &Path, docs: &HashMap<PathBuf, String>) -> Vec<String> {
    let status_path = root.join(STATUS_DOC);
    let Some(status) = docs.get(&status_path) else {
        return vec![format!("{STATUS_DOC}: not found")];
    };

    let manifest_path = root.join("Cargo.toml");
    let Ok(manifest) = fs::read_to_string(&manifest_path) else {
        return vec![format!("{}: not readable", manifest_path.display())];
    };

    let mut findings = Vec::new();
    for member in workspace_members(&manifest) {
        let Some(name) = member.strip_prefix("crates/") else {
            continue;
        };
        if !status.contains(name) {
            findings.push(format!(
                "{STATUS_DOC}: crate `{name}` has no row in the status table"
            ));
        }
    }
    findings
}

/// The quoted members of the workspace `members` array, from the root manifest.
fn workspace_members(manifest: &str) -> Vec<String> {
    let mut members = Vec::new();
    let mut in_members = false;
    for line in manifest.lines() {
        let line = line.trim();
        if in_members {
            let item = line.trim_start_matches(',').trim();
            if let Some(rest) = item.strip_prefix('"') {
                if let Some(name) = rest.split('"').next() {
                    members.push(name.to_string());
                    continue;
                }
            }
            if line.contains(']') {
                in_members = false;
            }
            continue;
        }
        if line.starts_with("members") && line.contains('[') {
            in_members = true;
            if line.contains(']') {
                in_members = false;
            }
        }
    }
    members
}

fn is_adr_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("ADR-"))
}

/// The status keyword from an ADR's own `| Status | ... |` header row.
fn adr_status(text: &str) -> Option<String> {
    prose(text).lines().find_map(|line| {
        let rest = line.trim().strip_prefix("| Status |")?;
        status_keyword(rest.trim().trim_end_matches('|'))
    })
}

/// First word of a status cell, without emphasis markers: `**Proposed** (awaiting
/// review)` and `Proposed` both yield `proposed`.
fn status_keyword(cell: &str) -> Option<String> {
    let plain: String = cell.chars().filter(|c| *c != '*').collect();
    let first = plain.split_whitespace().next()?;
    let word: String = first
        .trim_matches(|c: char| !c.is_ascii_alphabetic())
        .to_lowercase();
    (!word.is_empty()).then_some(word)
}

fn display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_members_are_read_from_the_root_manifest() {
        let manifest = "\n[workspace]\nmembers = [\n  \"crates/a\",\n  \"tools/b\",\n]\nexclude = [\"spikes\"]\n";
        assert_eq!(workspace_members(manifest), ["crates/a", "tools/b"]);
    }

    #[test]
    fn anchors_drop_punctuation_and_lowercase() {
        assert_eq!(anchor_of("## 3. Open decisions"), "3-open-decisions");
        assert_eq!(anchor_of("### 2.1 In scope"), "21-in-scope");
        assert_eq!(anchor_of("# ADR-0014 — Errors"), "adr-0014--errors");
    }

    #[test]
    fn identifiers_require_backticks() {
        let found = identifiers("see `C-01` and C-02 and `X-99` and `D-07`");
        assert!(found.contains("C-01"));
        assert!(found.contains("D-07"));
        assert!(!found.contains("C-02"));
        assert!(!found.contains("X-99"));
    }

    #[test]
    fn prose_drops_fenced_blocks() {
        let text = "before\n```\n[fake](missing.md)\n```\nafter\n";
        assert!(!prose(text).contains("fake"));
        assert!(prose(text).contains("before"));
        assert!(prose(text).contains("after"));
    }

    #[test]
    fn links_ignore_external_targets() {
        let found = links(
            Path::new("docs/README.md"),
            "[a](https://example.com) [b](sub/page.md#x) [c](#local)",
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].target, Path::new("docs/sub/page.md"));
        assert_eq!(found[0].anchor, "x");
        assert_eq!(found[1].anchor, "local");
    }

    #[test]
    fn status_keyword_ignores_emphasis_and_annotations() {
        assert_eq!(status_keyword("**Proposed**").as_deref(), Some("proposed"));
        assert_eq!(
            status_keyword("**Proposed** (awaiting review by the project owner)").as_deref(),
            Some("proposed")
        );
        assert_eq!(
            status_keyword("Proposed (spikes S1-S5)").as_deref(),
            Some("proposed")
        );
        assert_eq!(
            status_keyword("**Accepted** 2026-11-29, Gustavo").as_deref(),
            Some("accepted")
        );
        assert_eq!(
            status_keyword("**Superseded by ADR-0007**").as_deref(),
            Some("superseded")
        );
        assert_eq!(status_keyword("  ").as_deref(), None);
    }

    #[test]
    fn adr_status_reads_only_the_header_row() {
        let text = "| Field | Value |\n| --- | --- |\n| Status | **Proposed** |\n\n\
                    Status unchanged: **Accepted**, because of reasons.\n";
        assert_eq!(adr_status(text).as_deref(), Some("proposed"));
        assert_eq!(
            adr_status("| Status | **Accepted** 2026-11-29 |\n").as_deref(),
            Some("accepted")
        );
        assert_eq!(adr_status("no header table here\n"), None);
    }

    #[test]
    fn normalize_resolves_dot_segments() {
        assert_eq!(
            normalize(Path::new("/a/b/../c/./d")),
            PathBuf::from("/a/c/d")
        );
    }
}
