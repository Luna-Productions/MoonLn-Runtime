//! A minimal reader for the subset of TOML used by Cargo manifests in this
//! repository.
//!
//! A real TOML parser would be a dependency, and this tool exists to keep the
//! dependency graph empty. The subset is therefore small and strict: sections,
//! `key = value` pairs, inline tables and single-line or multi-line arrays. When
//! it meets something it does not understand it reports it, rather than guessing
//! — a silent misparse would weaken every check that consumes it.

use std::fs;
use std::path::Path;

/// Which dependency table a dependency came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DepKind {
    Normal,
    Dev,
    Build,
}

/// One dependency edge declared by a manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Dependency {
    pub(crate) name: String,
    pub(crate) kind: DepKind,
    pub(crate) optional: bool,
}

/// The parts of a manifest this tool cares about.
#[derive(Debug, Default)]
pub(crate) struct Manifest {
    pub(crate) package_name: Option<String>,
    pub(crate) workspace_members: Vec<String>,
    pub(crate) workspace_exclude: Vec<String>,
    pub(crate) dependencies: Vec<Dependency>,
    /// True when the manifest mentions .NET at all. Used by the optionality check.
    pub(crate) mentions_dotnet: bool,
}

/// Reads and parses a manifest, reporting the path on failure.
pub(crate) fn load(path: &Path) -> Result<Manifest, String> {
    let text = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    parse(&text).map_err(|err| format!("{}: {err}", path.display()))
}

/// Parses manifest text.
pub(crate) fn parse(text: &str) -> Result<Manifest, String> {
    let mut manifest = Manifest::default();
    let mut section = String::new();
    // Set while inside an array-of-tables section, whose keys are not read.
    let mut in_array_table = false;

    for line in logical_lines(text) {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if let Some(rest) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if let Some(name) = rest.strip_prefix('[') {
                in_array_table = true;
                section = name.trim().to_string();
                continue;
            }
            in_array_table = false;
            section = rest.trim().to_string();
            // `[dependencies.serde]` declares a dependency named `serde`.
            if let Some(name) = section
                .strip_prefix("dependencies.")
                .or_else(|| section.strip_prefix("dev-dependencies."))
                .or_else(|| section.strip_prefix("build-dependencies."))
            {
                manifest.dependencies.push(Dependency {
                    name: unquote(name),
                    kind: kind_of(&section),
                    optional: false,
                });
            }
            continue;
        }

        if in_array_table {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("expected `key = value`, found {line:?}"));
        };
        let key = unquote(key.trim());
        let value = value.trim();

        match (section.as_str(), key.as_str()) {
            ("workspace", "members") => manifest.workspace_members = array_of_strings(value)?,
            ("workspace", "exclude") => manifest.workspace_exclude = array_of_strings(value)?,
            ("package", "name") => manifest.package_name = Some(unquote(value)),
            _ if is_dependency_section(&section) => {
                if key.contains('.') {
                    // `serde.version = "1"` style: the crate name is the prefix.
                    let name = key.split('.').next().unwrap_or_default().to_string();
                    if !manifest.dependencies.iter().any(|d| d.name == name) {
                        manifest.dependencies.push(Dependency {
                            name,
                            kind: kind_of(&section),
                            optional: false,
                        });
                    }
                } else {
                    manifest.dependencies.push(Dependency {
                        name: key,
                        kind: kind_of(&section),
                        optional: value.contains("optional = true")
                            || value.contains("optional=true"),
                    });
                }
            }
            _ => {}
        }
    }

    let lowered = text.to_ascii_lowercase();
    manifest.mentions_dotnet = lowered.contains("dotnet")
        || lowered.contains("netstandard")
        || lowered.contains("microsoft.net");

    Ok(manifest)
}

fn is_dependency_section(section: &str) -> bool {
    section.ends_with("dependencies")
}

fn kind_of(section: &str) -> DepKind {
    if section.ends_with("dev-dependencies") {
        DepKind::Dev
    } else if section.ends_with("build-dependencies") {
        DepKind::Build
    } else {
        DepKind::Normal
    }
}

fn unquote(value: &str) -> String {
    value
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_string()
}

/// Joins lines until brackets and braces balance, so a multi-line array or inline
/// table is seen as one logical line.
fn logical_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth: i32 = 0;

    for raw in text.lines() {
        let stripped = strip_comment(raw);
        if current.is_empty() && stripped.trim().is_empty() {
            continue;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(stripped);

        for ch in stripped.chars() {
            match ch {
                '[' | '{' => depth += 1,
                ']' | '}' => depth -= 1,
                _ => {}
            }
        }

        if depth <= 0 {
            out.push(std::mem::take(&mut current));
            depth = 0;
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

/// Cuts a line at the first `#` that is not inside a quoted string, so a URL with
/// a fragment is not mistaken for a comment.
fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    for (index, ch) in line.char_indices() {
        match ch {
            '"' => in_string = !in_string,
            '#' if !in_string => return &line[..index],
            _ => {}
        }
    }
    line
}

/// Extracts the quoted strings from an array literal.
fn array_of_strings(value: &str) -> Result<Vec<String>, String> {
    let value = value.trim();
    if !value.starts_with('[') || !value.ends_with(']') {
        return Err(format!("expected an array, found {value:?}"));
    }
    let mut items = Vec::new();
    let mut rest = &value[1..value.len() - 1];
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('"') else {
            return Err(format!("unterminated string in {value:?}"));
        };
        items.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::{parse, DepKind};

    #[test]
    fn reads_package_and_workspace_members() {
        let manifest = parse(
            r#"
            [workspace]
            members = [
              "crates/a",
              "tools/b",
            ]
            exclude = ["spikes"]

            [package]
            name = "demo"
            "#,
        )
        .expect("valid");
        assert_eq!(manifest.package_name.as_deref(), Some("demo"));
        assert_eq!(manifest.workspace_members, ["crates/a", "tools/b"]);
        assert_eq!(manifest.workspace_exclude, ["spikes"]);
    }

    #[test]
    fn reads_inline_table_dependencies_and_optional_flag() {
        let manifest = parse(
            r#"
            [dependencies]
            serde = { version = "1", optional = true }
            local = { path = "../local" }

            [dev-dependencies]
            proptest = "1"
            "#,
        )
        .expect("valid");
        assert_eq!(manifest.dependencies.len(), 3);
        let serde = manifest
            .dependencies
            .iter()
            .find(|d| d.name == "serde")
            .expect("serde");
        assert!(serde.optional);
        assert_eq!(serde.kind, DepKind::Normal);
        let proptest = manifest
            .dependencies
            .iter()
            .find(|d| d.name == "proptest")
            .expect("proptest");
        assert_eq!(proptest.kind, DepKind::Dev);
    }

    #[test]
    fn reads_dotted_dependency_sections() {
        let manifest = parse("[dependencies.moonln-core]\npath = \"../core\"\n").expect("valid");
        assert_eq!(manifest.dependencies[0].name, "moonln-core");
    }

    #[test]
    fn flags_dotnet_mentions() {
        assert!(
            parse("name = \"x\"\n# see dotnet docs\n")
                .expect("valid")
                .mentions_dotnet
        );
        assert!(!parse("name = \"x\"\n").expect("valid").mentions_dotnet);
    }

    #[test]
    fn skips_array_of_tables_without_losing_what_follows() {
        let manifest = parse(
            r#"
            [package]
            name = "demo"

            [[bin]]
            name = "demo"
            path = "src/main.rs"

            [dependencies]
            moonln-core = { path = "../core" }
            "#,
        )
        .expect("valid");
        assert_eq!(manifest.package_name.as_deref(), Some("demo"));
        assert_eq!(manifest.dependencies.len(), 1);
        assert_eq!(manifest.dependencies[0].name, "moonln-core");
    }

    #[test]
    fn ignores_comments_and_blank_lines() {
        let manifest =
            parse("# a comment\n\n[package]\nname = \"demo\" # trailing\n").expect("valid");
        assert_eq!(manifest.package_name.as_deref(), Some("demo"));
    }
}
