use std::{fs, process::Command};

#[test]
fn context_is_bounded_selected_and_rejects_stale_snapshot() {
    let repo = tempfile::tempdir().unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(repo.path())
        .status()
        .unwrap()
        .success());
    let module = repo.path().join("feature/ui");
    fs::create_dir_all(&module).unwrap();
    fs::write(module.join("build.gradle.kts"), "plugins {}\n").unwrap();
    fs::write(
        module.join("A.kt"),
        "package example\n\nclass SameName {\n    fun one() = 1\n}\n",
    )
    .unwrap();
    fs::write(
        module.join("B.kt"),
        "package example\n\nclass SameName {\n    fun two() = 2\n}\n",
    )
    .unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .arg("--repo")
            .arg(repo.path())
            .args(args)
            .output()
            .unwrap()
    };
    let audit = run(&["audit", "--module", "feature/ui", "--limit", "1"]);
    assert!(
        audit.status.success(),
        "{}",
        String::from_utf8_lossy(&audit.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&audit.stdout).unwrap();
    let snapshot = report["snapshot_sha256"].as_str().unwrap();
    let args = [
        "candidate-context",
        "--module",
        "feature/ui",
        "--kind",
        "same-name",
        "--index",
        "0",
        "--snapshot",
        snapshot,
    ];
    let result = run(&args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let context: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(
        context["candidate"],
        report["units"][0]["same_name_candidates"][0]
    );
    assert_eq!(context["locations"].as_array().unwrap().len(), 2);
    assert_eq!(context["locations"][0]["declaration"]["name"], "SameName");
    assert!(context["locations"][0]["file_sha256"].as_str().is_some());
    assert!(context["locations"][0]["excerpt"].as_array().unwrap().len() <= 20);
    let cache_dir = tempfile::tempdir().unwrap();
    let cache_path = cache_dir.path().to_str().unwrap();
    assert!(
        run(&["audit", "--module", "feature/ui", "--cache-dir", cache_path])
            .status
            .success()
    );
    let custom = run(&[
        "candidate-context",
        "--module",
        "feature/ui",
        "--kind",
        "same-name",
        "--index",
        "0",
        "--snapshot",
        snapshot,
        "--cache-dir",
        cache_path,
    ]);
    assert!(
        custom.status.success(),
        "{}",
        String::from_utf8_lossy(&custom.stderr)
    );
    let missing = run(&[
        "candidate-context",
        "--module",
        "feature/ui",
        "--kind",
        "same-name",
        "--index",
        "999",
        "--snapshot",
        snapshot,
    ]);
    assert!(!missing.status.success());
    fs::write(module.join("A.kt"), "class Different\n").unwrap();
    let stale = run(&args);
    assert!(!stale.status.success());
    assert!(stale.stdout.is_empty());
}
