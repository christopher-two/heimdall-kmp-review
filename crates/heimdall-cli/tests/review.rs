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

#[test]
fn merge_checks_package_inventory_and_summarizes_declared_coverage() {
    let temp = tempfile::tempdir().unwrap();
    let package = temp.path().join("package.json");
    let first = temp.path().join("first.json");
    let second = temp.path().join("second.json");
    fs::write(&package, serde_json::json!({"version":1,"snapshot":"abc","module":"feature/a","unit":{"module":"feature/a","files":["feature/a/A.kt","feature/a/B.kt","feature/a/C.kt"],"file_count":3}}).to_string()).unwrap();
    let review = |files: Vec<&str>| {
        serde_json::json!({"version":1,"snapshot":"abc","module":"feature/a","reviewer":"r","reviewed_files":files,"findings":[],"limitations":[]}).to_string()
    };
    fs::write(&first, review(vec!["feature/a/A.kt"])).unwrap();
    fs::write(&second, review(vec!["feature/a/A.kt", "feature/a/B.kt"])).unwrap();
    let args = [
        "review-merge",
        "--result",
        first.to_str().unwrap(),
        "--result",
        second.to_str().unwrap(),
        "--package",
        package.to_str().unwrap(),
    ];
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["coverage"][0]["reviewed_files_declared"], 2);
    assert_eq!(
        result["coverage"][0]["remaining_files"],
        serde_json::json!(["feature/a/C.kt"])
    );
    assert_eq!(result["coverage"][0]["status"], "parcial_declarado");
    fs::write(&second, review(vec!["otro/ajeno.kt"])).unwrap();
    assert!(!run(&args).status.success());
    let mut bad_finding: serde_json::Value = serde_json::from_str(&review(vec![])).unwrap();
    bad_finding["findings"] = serde_json::json!([{"id":"1","title":"x","path":"otro/A.kt","line":1,"evidence":"x","severity":"high"}]);
    fs::write(&second, bad_finding.to_string()).unwrap();
    assert!(!run(&args).status.success());
    fs::write(&second, review(vec!["feature/a/B.kt"])).unwrap();
    let mut wrong: serde_json::Value =
        serde_json::from_slice(&fs::read(&package).unwrap()).unwrap();
    wrong["snapshot"] = "different".into();
    fs::write(&package, wrong.to_string()).unwrap();
    assert!(!run(&args).status.success());
}
