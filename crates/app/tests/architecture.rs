use std::{collections::HashMap, process::Command};
#[test]
fn workspace_graph() {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--locked", "--no-deps", "--format-version", "1"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let edges = HashMap::from([
        ("core", ""),
        ("formats", "core"),
        ("environment", "core"),
        ("assets", "core formats environment"),
        ("editor", "core"),
        ("tools", "core editor"),
        ("search", "core environment"),
        ("validation", "core environment assets"),
        ("diff", "core"),
        ("renderer", "core assets"),
        ("localization", ""),
        ("persistence", "core formats"),
        ("ui", "core editor tools localization"),
        ("app", "*"),
    ]);
    for pkg in metadata["packages"].as_array().unwrap() {
        let name = pkg["name"]
            .as_str()
            .unwrap()
            .strip_prefix("howling-")
            .unwrap();
        let allowed = edges[name];
        for dep in pkg["dependencies"].as_array().unwrap() {
            if dep["kind"] == "dev" {
                continue;
            }
            let target = dep["name"].as_str().unwrap();
            if let Some(inner) = target.strip_prefix("howling-") {
                assert!(
                    allowed == "*" || allowed.split_whitespace().any(|d| d == inner),
                    "{name} -> {inner}"
                );
            } else {
                assert!(dep["path"].is_null(), "unregistered library {target}");
                if matches!(target, "eframe" | "egui" | "egui-wgpu") {
                    assert!(matches!(name, "app" | "ui"), "{name} -> {target}")
                }
                if target == "wgpu" {
                    assert!(matches!(name, "app" | "renderer"), "{name} -> {target}")
                }
            }
        }
    }
}
