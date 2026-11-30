//! Architecture enforcement for the MoonLn repository.
//!
//! Every rule the architecture documents state is checked here, because a rule
//! that is only written down is a rule that will be broken by the first person
//! in a hurry. The checks are:
//!
//! 1. every crate directory is a workspace member, and every member exists;
//! 2. dependencies point strictly downwards through the layers;
//! 3. no dependency cycles;
//! 4. runtime crates have no external dependencies;
//! 5. `moonln-netmoon` is never a mandatory dependency;
//! 6. `unsafe` appears only in allow-listed crates, and always with a `SAFETY:`
//!    comment;
//! 7. the header's declared functions, the library's exported `moonln_` symbols
//!    and the reviewed baseline in `ffi/abi-symbols.txt` are the same set (needs
//!    `--lib`);
//! 8. the .NET binding calls only header-declared symbols, names every entry
//!    point explicitly, and takes no package reference.
//!
//! Usage: `archcheck [--root DIR] [--lib PATH]`

#![deny(missing_docs)]

mod csharp;
mod layers;
mod manifest;
mod symbols;
mod unsafe_scan;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut root = None;
    let mut library = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" => root = args.next().map(PathBuf::from),
            "--lib" => library = args.next().map(PathBuf::from),
            other => {
                eprintln!("error: unknown argument {other:?}");
                return ExitCode::FAILURE;
            }
        }
    }

    let root = root.unwrap_or_else(default_root);
    let mut findings = Vec::new();

    let members = match load_members(&root) {
        Ok(members) => members,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };

    findings.extend(check_member_coverage(&root, &members));
    findings.extend(layers::check(&members));
    findings.extend(check_unsafe(&members));
    findings.extend(check_csharp(&root));

    match library {
        Some(path) => findings.extend(check_symbols(&root, &path)),
        None => eprintln!("note: no --lib given, symbol-surface check skipped"),
    }

    for finding in &findings {
        eprintln!("error: {finding}");
    }
    println!(
        "archcheck: {} member(s), {} problem(s)",
        members.len(),
        findings.len()
    );

    if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Checks the .NET binding against the same header the C ABI is built from.
fn check_csharp(root: &Path) -> Vec<String> {
    let header_path = root.join("ffi").join("include").join("moonln.h");
    match fs::read_to_string(&header_path) {
        Ok(header) => csharp::check(root, &header),
        Err(err) => vec![format!("{}: {err}", header_path.display())],
    }
}

/// Two levels above this crate, so the tool works from any working directory.
fn default_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    match manifest.parent().and_then(Path::parent) {
        Some(root) if root.join("Cargo.toml").exists() => root.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn load_members(root: &Path) -> Result<Vec<layers::Member>, String> {
    let workspace = manifest::load(&root.join("Cargo.toml"))?;
    if workspace.workspace_members.is_empty() {
        return Err("workspace has no members".to_string());
    }

    let mut members = Vec::new();
    for path in &workspace.workspace_members {
        let dir = root.join(path);
        let parsed = manifest::load(&dir.join("Cargo.toml"))
            .map_err(|err| format!("member {path}: {err}"))?;
        let name = parsed
            .package_name
            .clone()
            .ok_or_else(|| format!("member {path}: missing [package] name"))?;
        members.push(layers::Member {
            name,
            path: path.clone(),
            is_runtime_crate: path.starts_with("crates/"),
            dependencies: parsed.dependencies.clone(),
        });
    }
    Ok(members)
}

/// Every crate directory on disk must be a member, so a crate cannot be silently
/// excluded from the build, the tests and the checks.
fn check_member_coverage(root: &Path, members: &[layers::Member]) -> Vec<String> {
    let declared: BTreeSet<&str> = members.iter().map(|m| m.path.as_str()).collect();
    let mut findings = Vec::new();

    for parent in ["crates", "tools"] {
        let dir = root.join(parent);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() || !path.join("Cargo.toml").exists() {
                continue;
            }
            let relative = format!(
                "{parent}/{}",
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
            );
            if !declared.contains(relative.as_str()) {
                findings.push(format!(
                    "{relative}: crate is not a workspace member; add it to Cargo.toml or delete it"
                ));
            }
        }
    }
    findings
}

fn check_unsafe(members: &[layers::Member]) -> Vec<String> {
    let mut findings = Vec::new();
    for member in members {
        let allowed = layers::UNSAFE_ALLOWED.contains(&member.name.as_str());
        let dir = Path::new(&member.path).join("src");
        findings.extend(unsafe_scan::check_crate(&dir, &member.name, allowed));
    }
    findings
}

fn check_symbols(root: &Path, library: &Path) -> Vec<String> {
    let mut findings = Vec::new();
    let header_path = root.join("ffi/include/moonln.h");
    let Ok(header) = fs::read_to_string(&header_path) else {
        return vec![format!("{}: not found", header_path.display())];
    };
    if !library.exists() {
        return vec![format!(
            "{}: library not found; build it before running the symbol check",
            library.display()
        )];
    }

    let nm = std::process::Command::new("nm")
        .args(["-g", "--defined-only"])
        .arg(library)
        .output();
    let nm = match nm {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).into_owned()
        }
        Ok(output) => {
            return vec![format!(
                "nm failed on {}: {}",
                library.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            )]
        }
        Err(err) => return vec![format!("cannot run nm: {err}")],
    };

    let declared: BTreeSet<String> = symbols::header_functions(&header).into_iter().collect();
    let exported: BTreeSet<String> = symbols::library_symbols(&nm).into_iter().collect();

    for missing in declared.difference(&exported) {
        findings.push(format!(
            "{missing}: declared in ffi/include/moonln.h but not exported by {}",
            library.display()
        ));
    }
    for extra in exported.difference(&declared) {
        findings.push(format!(
            "{extra}: exported by {} but not declared in ffi/include/moonln.h",
            library.display()
        ));
    }

    findings.extend(check_baseline(root, &exported));
    findings
}

/// Compares the exported symbols with the reviewed baseline, so a public surface
/// change is a diff in `ffi/abi-symbols.txt` rather than an invisible one.
fn check_baseline(root: &Path, exported: &BTreeSet<String>) -> Vec<String> {
    let path = root.join("ffi").join("abi-symbols.txt");
    let Ok(text) = fs::read_to_string(&path) else {
        return vec![format!("{}: not found", path.display())];
    };
    let baseline: BTreeSet<String> = symbols::baseline_symbols(&text).into_iter().collect();
    let mut findings = Vec::new();

    for added in exported.difference(&baseline) {
        findings.push(format!(
            "{added}: exported but not recorded in ffi/abi-symbols.txt; adding a symbol is a minor ABI change, so record it in the same commit"
        ));
    }
    for removed in baseline.difference(exported) {
        findings.push(format!(
            "{removed}: recorded in ffi/abi-symbols.txt but not exported; removing a symbol is a breaking change and needs an ADR"
        ));
    }
    findings
}
