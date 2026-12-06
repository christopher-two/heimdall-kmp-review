use std::{fs, process::Command};

#[test]
fn filters_before_pagination_without_changing_snapshot() {
    let repo = tempfile::tempdir().unwrap();
    assert!(Command::new("git")
        .arg("-C")
        .arg(repo.path())
        .args(["init", "-q"])
        .status()
        .unwrap()
        .success());
    fs::write(repo.path().join("build.gradle.kts"), "plugins {}\n").unwrap();
    let mut src = String::new();
    for n in 0..120 {
        src.push_str(&format!("@Composable\nfun Example{n}Screen() {{}}\n"));
    }
    src.push_str("@Composable\nfun TargetWidget() {}\n");
    fs::write(repo.path().join("Screens.kt"), src).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .arg("--repo")
            .arg(repo.path())
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    let all = run(&["audit", "--limit", "10"]);
    let filtered = run(&[
        "audit",
        "--limit",
        "10",
        "--offset",
        "10",
        "--component-kind",
        "screen",
    ]);
    let query = run(&["audit", "--component-query", "targetwidget"]);
    assert_eq!(all["snapshot_sha256"], filtered["snapshot_sha256"]);
    assert_eq!(filtered["components_total"], 120);
    assert_eq!(filtered["components"].as_array().unwrap().len(), 10);
    assert_eq!(query["components_total"], 1);
    assert_eq!(query["components"][0]["name"], "TargetWidget");
}
