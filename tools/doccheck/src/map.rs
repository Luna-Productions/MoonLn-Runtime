//! Reads the repository map in `docs/01-architecture/repository-structure.md`.
//!
//! The map is a hand-drawn tree annotated with `# exists` for the paths that are
//! in the repository today. It is the document a newcomer trusts to find out what
//! is real, so a stale `exists` is worse than no map at all: it sends someone
//! looking for a file that was never committed, or makes them believe a directory
//! was deleted when it was only renamed.
//!
//! Turning the tree back into paths is mechanical — four characters of indentation
//! per level — so it belongs in a check rather than in a reviewer's attention.

/// One annotated path from the map.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Path relative to the repository root.
    pub(crate) path: String,
    /// Whether the line carries the `# exists` marker.
    pub(crate) claims_exists: bool,
}

/// Extracts every tree entry from a fenced block, resolving indentation into a
/// repository-relative path.
///
/// Lines without a `├── ` or `└── ` branch are skipped: the map also carries blank
/// lines and prose inside its fence.
pub(crate) fn entries(map: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    // `stack[depth]` is the name of the ancestor at that depth.
    let mut stack: Vec<String> = Vec::new();

    for line in map.lines() {
        // Box-drawing characters are three bytes each, so the depth is counted in
        // characters and the name is sliced at a char boundary.
        let Some((branch, marker)) = line
            .find("├── ")
            .map(|index| (index, "├── "))
            .or_else(|| line.find("└── ").map(|index| (index, "└── ")))
        else {
            continue;
        };
        let depth = line[..branch].chars().count() / 4;
        let rest = &line[branch + marker.len()..];
        let (name, comment) = match rest.split_once('#') {
            Some((name, comment)) => (name.trim(), Some(comment)),
            None => (rest.trim(), None),
        };
        if name.is_empty() {
            continue;
        }
        let is_directory = name.ends_with('/');
        let name = name.trim_end_matches('/').to_string();

        stack.truncate(depth);
        if stack.len() < depth {
            // A missing level means the map is malformed; stop rather than invent
            // a path, because a wrong path would produce a wrong finding.
            return out;
        }
        let mut path = stack.join("/");
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(&name);
        out.push(Entry {
            path,
            claims_exists: comment.is_some_and(|c| c.trim_start().starts_with("exists")),
        });

        if is_directory {
            stack.push(name);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::entries;

    #[test]
    fn resolves_nesting_into_repository_paths() {
        let map = "\
├── Cargo.toml                     # exists: workspace
├── docs/
│   ├── README.md                  # exists
│   └── 01-architecture/
│       └── repository-structure.md # exists: this file
└── ffi/
    └── include/
        └── moonln.h               # exists: the header
";
        let found = entries(map);
        assert_eq!(
            found.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(),
            [
                "Cargo.toml",
                "docs",
                "docs/README.md",
                "docs/01-architecture",
                "docs/01-architecture/repository-structure.md",
                "ffi",
                "ffi/include",
                "ffi/include/moonln.h",
            ]
        );
        // Directories carry no marker in this sample; the files do.
        let claimed: Vec<&str> = found
            .iter()
            .filter(|e| e.claims_exists)
            .map(|e| e.path.as_str())
            .collect();
        assert_eq!(
            claimed,
            [
                "Cargo.toml",
                "docs/README.md",
                "docs/01-architecture/repository-structure.md",
                "ffi/include/moonln.h",
            ]
        );
    }

    #[test]
    fn only_the_exists_marker_counts_as_a_claim() {
        let map = "\
├── crates/
│   ├── moonln-core/               # exists (L1): the runtime core
│   ├── moonln-vm/                 # planned (L3)
│   └── moonln-jit/                # deferred: needs O-04
";
        let found = entries(map);
        assert!(found[1].claims_exists);
        assert!(!found[2].claims_exists);
        assert!(!found[3].claims_exists);
    }

    #[test]
    fn prose_and_blank_lines_are_ignored() {
        let map = "\
The map looks like this:

├── a.txt  # exists
";
        assert_eq!(entries(map).len(), 1);
    }
}
