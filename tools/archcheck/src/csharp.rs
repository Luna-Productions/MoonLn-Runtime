//! .NET binding checks.
//!
//! The C# binding is allowed to be thin, and thinness is enforceable. Two rules:
//!
//! 1. every native entry point the binding names is declared by the header, so
//!    the binding cannot call a symbol the contract does not have;
//! 2. every `DllImport`/`LibraryImport` names its entry point explicitly, so a
//!    rename in C# cannot silently change which C function is called;
//! 3. the binding projects take no package reference, so the .NET layer cannot
//!    grow a dependency tree of its own.
//!
//! What this does not check: whether the marshalling is correct. That is what
//! `bindings/csharp/MoonLn.Runtime.Tests` is for, and it runs against the real
//! library.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::symbols;

/// Runs every .NET binding rule against `bindings/csharp`.
pub(crate) fn check(root: &Path, header: &str) -> Vec<String> {
    let directory = root.join("bindings").join("csharp");
    if !directory.is_dir() {
        return Vec::new();
    }

    let declared: BTreeSet<String> = symbols::header_functions(header).into_iter().collect();
    let mut files = Vec::new();
    collect_sources(&directory, &mut files);

    let mut findings = Vec::new();
    for path in files {
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let Ok(text) = fs::read_to_string(&path) else {
            findings.push(format!("{relative}: cannot be read"));
            continue;
        };

        match path.extension().and_then(|value| value.to_str()) {
            Some("cs") => findings.extend(check_source(&relative, &text, &declared)),
            Some("csproj") => findings.extend(check_project(&relative, &text)),
            _ => {}
        }
    }

    findings
}

fn check_source(relative: &str, text: &str, declared: &BTreeSet<String>) -> Vec<String> {
    let mut findings = Vec::new();

    for (number, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with("///") {
            continue;
        }

        // The attribute may be written fully qualified
        // (`[System.Runtime.InteropServices.DllImport(...)]`), so the check keys on
        // the attribute name rather than on the bracket form.
        let is_import = trimmed.contains("DllImport(") || trimmed.contains("LibraryImport(");
        if !is_import {
            continue;
        }

        if !trimmed.contains("EntryPoint") {
            findings.push(format!(
                "{relative}:{}: import must name EntryPoint explicitly, so a C# rename cannot change the C symbol",
                number + 1
            ));
            continue;
        }

        match entry_point(line) {
            Some(name) => {
                if !declared.contains(&name) {
                    findings.push(format!(
                        "{relative}:{}: `{name}` is not declared in ffi/include/moonln.h",
                        number + 1
                    ));
                }
            }
            None => findings.push(format!(
                "{relative}:{}: EntryPoint is present but its value could not be read",
                number + 1
            )),
        }
    }

    findings
}

fn check_project(relative: &str, text: &str) -> Vec<String> {
    let mut findings = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("<!--") {
            continue;
        }
        if trimmed.starts_with("<PackageReference") {
            findings.push(format!(
                "{relative}: the binding must not take a package reference ({trimmed}); \
                 the .NET layer stays dependency-free"
            ));
        }
    }
    findings
}

/// Extracts the value of `EntryPoint = "..."` from one attribute line.
fn entry_point(line: &str) -> Option<String> {
    let marker = "EntryPoint";
    let start = line.find(marker)? + marker.len();
    let rest = &line[start..];
    let quote = rest.find('"')? + 1;
    let tail = &rest[quote..];
    let end = tail.find('"')?;
    Some(tail[..end].to_string())
}

fn collect_sources(directory: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if name != "bin" && name != "obj" && !name.starts_with('.') {
                collect_sources(&path, out);
            }
        } else {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared() -> BTreeSet<String> {
        ["moonln_abi_version", "moonln_status_name"]
            .iter()
            .map(|name| name.to_string())
            .collect()
    }

    #[test]
    fn accepts_a_declared_entry_point() {
        let text = r#"
        [DllImport(LibraryName, EntryPoint = "moonln_abi_version", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int AbiVersion(ref AbiVersion version);
        "#;
        assert!(check_source("a.cs", text, &declared()).is_empty());
    }

    #[test]
    fn rejects_an_entry_point_the_header_does_not_declare() {
        let text = r#"
        [DllImport(LibraryName, EntryPoint = "moonln_context_create", CallingConvention = CallingConvention.Cdecl)]
        internal static extern int Create(out IntPtr context);
        "#;
        let findings = check_source("a.cs", text, &declared());
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("moonln_context_create"));
        assert!(findings[0].contains("not declared"));
    }

    #[test]
    fn rejects_an_import_without_an_explicit_entry_point() {
        let text = r#"
        [DllImport("moonln_abi")]
        internal static extern int MoonlnAbiVersion(ref AbiVersion version);
        "#;
        let findings = check_source("a.cs", text, &declared());
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("EntryPoint explicitly"));
    }

    #[test]
    fn catches_a_fully_qualified_import() {
        let text = r#"
        [System.Runtime.InteropServices.DllImport("x", EntryPoint = "moonln_context_create")]
        internal static extern int Create(IntPtr context);
        "#;
        let findings = check_source("a.cs", text, &declared());
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("moonln_context_create"));
    }

    #[test]
    fn ignores_commented_out_imports() {
        let text = r#"
        // [DllImport(LibraryName, EntryPoint = "moonln_context_create")]
        "#;
        assert!(check_source("a.cs", text, &declared()).is_empty());
    }

    #[test]
    fn rejects_a_package_reference() {
        let text = r#"
        <Project Sdk="Microsoft.NET.Sdk">
          <ItemGroup>
            <PackageReference Include="Newtonsoft.Json" Version="13.0.1" />
          </ItemGroup>
        </Project>
        "#;
        let findings = check_project("a.csproj", text);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("must not take a package reference"));
    }

    #[test]
    fn reads_the_entry_point_value() {
        assert_eq!(
            entry_point(r#"[DllImport(L, EntryPoint = "moonln_status_name")]"#),
            Some("moonln_status_name".to_string())
        );
        assert_eq!(entry_point("[DllImport(L)]"), None);
    }
}
