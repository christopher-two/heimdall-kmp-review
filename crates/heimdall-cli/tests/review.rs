use std::{fs, process::Command};
fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_kmp-review"))
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn package_requires_detailed_stable_module() {
    let temp = tempfile::tempdir().unwrap();
    let audit = temp.path().join("audit.json");
    fs::write(&audit, r#"{"snapshot_status":"estable_no_atomico","snapshot_sha256":"123","units":[{"module":"feature/a","files":["feature/a/A.kt"]}],"limitations":[]}"#).unwrap();
    let out = run(&[
        "review-package",
        "--audit",
        audit.to_str().unwrap(),
        "--module",
        "feature/a",
    ]);
    assert!(out.status.success());
    let package: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(package["snapshot"], "123");
    fs::write(
        &audit,
        r#"{"snapshot_status":"inestable","snapshot_sha256":"123","units":[]}"#,
    )
    .unwrap();
    assert!(!run(&[
        "review-package",
        "--audit",
        audit.to_str().unwrap(),
        "--module",
        "feature/a"
    ])
    .status
    .success());
}
#[test]
fn merge_rejects_results_from_different_snapshots() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a.json");
    let b = temp.path().join("b.json");
    let item = |snap| {
        format!(
            r#"{{"version":1,"snapshot":"{snap}","module":"m","reviewer":"r","reviewed_files":[],"findings":[],"limitations":[]}}"#
        )
    };
    fs::write(&a, item("one")).unwrap();
    fs::write(&b, item("two")).unwrap();
    assert!(!run(&[
        "review-merge",
        "--result",
        a.to_str().unwrap(),
        "--result",
        b.to_str().unwrap()
    ])
    .status
    .success());
}

#[test]
fn decisions_require_matching_preview_before_any_request() {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("decision.json");
    fs::write(
        &input,
        serde_json::json!({
            "version":1,"project":temp.path().to_str().unwrap(),"snapshot":"synthetic",
            "candidates":[{"id":"a","category":"duplicate","context":"Example A and Example B"}]
        })
        .to_string(),
    )
    .unwrap();
    let preview = run(&[
        "--repo",
        temp.path().to_str().unwrap(),
        "decisions-preview",
        "--input",
        input.to_str().unwrap(),
    ]);
    assert!(preview.status.success());
    let result: serde_json::Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(result["payload"]["model"], "gemini-decision-1");
    let rejected = run(&[
        "--repo",
        temp.path().to_str().unwrap(),
        "decisions-run",
        "--input",
        input.to_str().unwrap(),
        "--confirm",
        "incorrect",
    ]);
    assert!(!rejected.status.success());
}
