//! Enforces the rules in docs/architecture/dependency-rules.md against the real crate graph.
//! Cargo already rejects circular dependencies.

use std::{collections::BTreeMap, process::Command};

fn packages() -> Vec<serde_json::Value> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version=1", "--no-deps", "--offline"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    metadata["packages"].as_array().unwrap().clone()
}

/// Direct, non-dev dependencies of every workspace crate, by package name.
fn workspace_dependencies() -> BTreeMap<String, Vec<String>> {
    packages()
        .iter()
        .map(|package| {
            let dependencies = package["dependencies"].as_array().unwrap().iter();
            let names = dependencies
                .filter(|dependency| dependency["kind"] != "dev")
                .map(|dependency| dependency["name"].as_str().unwrap().to_owned())
                .collect();
            (package["name"].as_str().unwrap().to_owned(), names)
        })
        .collect()
}

#[test]
fn only_the_desktop_shell_depends_on_tauri() {
    for (name, dependencies) in workspace_dependencies() {
        let uses_tauri = dependencies.iter().any(|d| d.starts_with("tauri"));
        assert_eq!(uses_tauri, name == "velora-desktop-shell", "{name}: {dependencies:?}");
    }
}

#[test]
fn domain_and_settings_depend_on_no_other_velora_crate() {
    let graph = workspace_dependencies();
    for name in ["velora-domain", "velora-settings"] {
        let internal: Vec<_> = graph[name].iter().filter(|d| d.starts_with("velora-")).collect();
        assert!(internal.is_empty(), "{name} depends on {internal:?}");
    }
}

#[test]
fn application_services_know_no_protocol_and_no_sql() {
    let dependencies = &workspace_dependencies()["velora-application-services"];
    for dependency in dependencies {
        let adapter =
            dependency.starts_with("velora-protocol-") && dependency != "velora-protocol-core";
        assert!(
            !adapter && dependency != "sqlx" && dependency != "velora-platform",
            "{dependency}"
        );
    }
}

#[test]
fn test_support_is_never_part_of_the_application() {
    for (name, dependencies) in workspace_dependencies() {
        assert!(!dependencies.iter().any(|d| d == "velora-test-servers"), "{name}");
    }
    let packages = packages();
    let shell = packages.iter().find(|package| package["name"] == "velora-desktop-shell").unwrap();
    let features = shell["features"].as_object().unwrap();
    assert!(features.contains_key("test-support"));
    for (feature, enables) in features {
        let enables = enables.as_array().unwrap();
        assert!(
            !enables.iter().any(|other| other == "test-support"),
            "{feature} enables test-support"
        );
    }
}

#[test]
fn protocol_adapters_are_independent_of_each_other() {
    let is_adapter = |n: &str| n.starts_with("velora-protocol-") && n != "velora-protocol-core";
    for (name, dependencies) in workspace_dependencies().iter().filter(|(n, _)| is_adapter(n)) {
        assert!(!dependencies.iter().any(|d| is_adapter(d)), "{name}: {dependencies:?}");
    }
}
