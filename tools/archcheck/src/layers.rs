//! Dependency-direction rules.
//!
//! The architecture is a strict layering (component boundaries §2): a crate may
//! depend on a lower layer and never on an equal or higher one. Encoding the
//! layers here, in one table, is what makes "no cycles" and "no upward
//! dependency" a single check instead of a review habit.

use crate::manifest::Dependency;

/// Layer of every runtime crate the architecture defines, including crates that
/// do not exist yet: a new crate must be registered here before it can be used.
///
/// L0 abi types, L1 core, L2 code and loading, L3 execution, L4 services,
/// L5 host and bindings.
pub(crate) const LAYERS: &[(&str, u8)] = &[
    ("moonln-abi-types", 0),
    ("moonln-core", 1),
    ("moonln-code", 2),
    ("moonln-loader", 2),
    ("moonln-vm", 3),
    ("moonln-aot", 3),
    ("moonln-jit", 3),
    ("moonln-services", 4),
    ("moonln-host", 5),
    ("moonln-abi", 5),
    ("moonln-debug", 5),
    ("moonln-cli", 5),
    ("moonln-netmoon", 5),
];

/// Crates that exist to be run, not to be linked. Nothing may depend on them.
pub(crate) const TOOLS: &[&str] = &["archcheck", "doccheck", "bench"];

/// Crates allowed to contain `unsafe` (architecture spec §12).
pub(crate) const UNSAFE_ALLOWED: &[&str] = &["moonln-abi"];

/// A workspace member and what it depends on.
#[derive(Debug)]
pub(crate) struct Member {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) is_runtime_crate: bool,
    pub(crate) dependencies: Vec<Dependency>,
}

pub(crate) fn layer_of(name: &str) -> Option<u8> {
    LAYERS
        .iter()
        .find(|(crate_name, _)| *crate_name == name)
        .map(|(_, layer)| *layer)
}

fn is_internal(name: &str) -> bool {
    name.starts_with("moonln-")
}

/// Checks dependency direction, cycles, external dependencies and .NET
/// optionality.
pub(crate) fn check(members: &[Member]) -> Vec<String> {
    let mut findings = Vec::new();
    findings.extend(check_direction(members));
    findings.extend(check_cycles(members));
    findings.extend(check_external(members));
    findings.extend(check_dotnet_optional(members));
    findings
}

fn check_direction(members: &[Member]) -> Vec<String> {
    let mut findings = Vec::new();
    for member in members {
        let Some(own_layer) = layer_of(&member.name) else {
            // Tools have no layer; they are consumers, checked separately below.
            continue;
        };
        for dependency in &member.dependencies {
            if TOOLS.contains(&dependency.name.as_str()) {
                findings.push(format!(
                    "{}: depends on tool crate `{}`; tools are run, never linked",
                    member.name, dependency.name
                ));
                continue;
            }
            if !is_internal(&dependency.name) {
                continue;
            }
            match layer_of(&dependency.name) {
                None => findings.push(format!(
                    "{}: dependency `{}` has no registered layer; add it to LAYERS in tools/archcheck",
                    member.name, dependency.name
                )),
                Some(dep_layer) if dep_layer >= own_layer => findings.push(format!(
                    "{} (L{own_layer}): depends on {} (L{dep_layer}); a crate may only depend on a lower layer",
                    member.name, dependency.name
                )),
                Some(_) => {}
            }
        }
    }
    findings
}

fn check_cycles(members: &[Member]) -> Vec<String> {
    fn visit(
        name: &str,
        members: &[Member],
        stack: &mut Vec<String>,
        done: &mut Vec<String>,
        findings: &mut Vec<String>,
    ) {
        if done.iter().any(|d| d == name) {
            return;
        }
        if let Some(position) = stack.iter().position(|s| s == name) {
            let mut cycle = stack[position..].to_vec();
            cycle.push(name.to_string());
            findings.push(format!("dependency cycle: {}", cycle.join(" -> ")));
            return;
        }
        stack.push(name.to_string());
        if let Some(member) = members.iter().find(|m| m.name == name) {
            for dependency in &member.dependencies {
                if is_internal(&dependency.name) {
                    visit(&dependency.name, members, stack, done, findings);
                }
            }
        }
        stack.pop();
        done.push(name.to_string());
    }

    let mut findings = Vec::new();
    let mut done = Vec::new();
    for member in members {
        visit(
            &member.name,
            members,
            &mut Vec::new(),
            &mut done,
            &mut findings,
        );
    }
    findings.sort();
    findings.dedup();
    findings
}

fn check_external(members: &[Member]) -> Vec<String> {
    let mut findings = Vec::new();
    for member in members.iter().filter(|m| m.is_runtime_crate) {
        for dependency in &member.dependencies {
            if !is_internal(&dependency.name) {
                findings.push(format!(
                    "{}: external dependency `{}` in a runtime crate; adding one needs a recorded decision (deny.toml, R-12)",
                    member.name, dependency.name
                ));
            }
        }
    }
    findings
}

fn check_dotnet_optional(members: &[Member]) -> Vec<String> {
    let mut findings = Vec::new();
    for member in members {
        for dependency in &member.dependencies {
            if dependency.name == "moonln-netmoon" && !dependency.optional {
                findings.push(format!(
                    "{}: `moonln-netmoon` must be an optional dependency (D-01: .NET is never mandatory)",
                    member.name
                ));
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::{check, layer_of, Member};
    use crate::manifest::{DepKind, Dependency};

    fn dep(name: &str) -> Dependency {
        Dependency {
            name: name.to_string(),
            kind: DepKind::Normal,
            optional: false,
        }
    }

    fn member(name: &str, deps: &[&str]) -> Member {
        Member {
            name: name.to_string(),
            path: format!("crates/{name}"),
            is_runtime_crate: true,
            dependencies: deps.iter().map(|d| dep(d)).collect(),
        }
    }

    #[test]
    fn layers_are_registered() {
        assert_eq!(layer_of("moonln-abi-types"), Some(0));
        assert_eq!(layer_of("moonln-abi"), Some(5));
        assert_eq!(layer_of("moonln-nope"), None);
    }

    #[test]
    fn downward_dependency_is_allowed() {
        let findings = check(&[member("moonln-core", &["moonln-abi-types"])]);
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn upward_dependency_is_rejected() {
        let findings = check(&[member("moonln-abi-types", &["moonln-core"])]);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("may only depend on a lower layer"));
    }

    #[test]
    fn same_layer_dependency_is_rejected() {
        let findings = check(&[member("moonln-code", &["moonln-loader"])]);
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn unregistered_internal_dependency_is_rejected() {
        let findings = check(&[member("moonln-core", &["moonln-mystery"])]);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("no registered layer"));
    }

    #[test]
    fn cycles_are_reported() {
        let findings = check(&[
            member("moonln-code", &["moonln-loader"]),
            member("moonln-loader", &["moonln-code"]),
        ]);
        assert!(
            findings.iter().any(|f| f.contains("cycle")),
            "expected a cycle finding, got {findings:?}"
        );
    }

    #[test]
    fn external_dependency_in_runtime_crate_is_rejected() {
        let findings = check(&[member("moonln-core", &["serde"])]);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("external dependency"));
    }

    #[test]
    fn netmoon_must_be_optional() {
        let findings = check(&[member("moonln-host", &["moonln-netmoon"])]);
        assert!(
            findings.iter().any(|f| f.contains("optional dependency")),
            "expected an optionality finding, got {findings:?}"
        );
    }
}
