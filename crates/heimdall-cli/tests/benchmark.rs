use std::{fs, process::Command};
#[test]
fn evaluation_preserves_pending_and_rejects_mismatched_references() {
    let dir = tempfile::tempdir().unwrap();
    let run = dir.path().join("run.json");
    let reference = dir.path().join("reference.json");
    fs::write(&run, r#"{"baseline":{"answers":[{"id":"a","answer":null}]},"heimdall":{"answers":[{"id":"a","answer":true}]}}"#).unwrap();
    fs::write(
        &reference,
        r#"[{"id":"a","expected":true,"validation":"pending_independent"}]"#,
    )
    .unwrap();
    let invoke = || {
        Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .args(["benchmark-prepare-evaluation", "--run"])
            .arg(&run)
            .arg("--reference")
            .arg(&reference)
            .output()
            .unwrap()
    };
    let output = invoke();
    assert!(output.status.success());
    let cases: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(cases[0]["baseline"].is_null());
    assert_eq!(cases[0]["heimdall"], true);
    fs::write(&reference, r#"[{"id":"other","expected":true}]"#).unwrap();
    assert!(!invoke().status.success());
}

#[test]
fn review_export_excludes_labels_and_preserves_staged_fixture() {
    let dir = tempfile::tempdir().unwrap();
    let dataset = dir.path().join("dataset");
    fs::create_dir_all(dataset.join("project")).unwrap();
    fs::write(dataset.join("project/Test.kt"), "class Test\n").unwrap();
    fs::write(
        dataset.join("tasks.json"),
        r#"[{"id":"case_001","question":"Is it present?"}]"#,
    )
    .unwrap();
    fs::write(
        dataset.join("reference.json"),
        r#"[{"id":"case_001","expected":true}]"#,
    )
    .unwrap();
    let output = dir.path().join("bundle");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .arg("benchmark-export-review")
            .arg("--dataset")
            .arg(&dataset)
            .arg("--output")
            .arg(&output)
            .output()
            .unwrap()
    };
    let result = run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!output.join("reference.json").exists());
    let template: serde_json::Value =
        serde_json::from_slice(&fs::read(output.join("review.json")).unwrap()).unwrap();
    assert!(template[0]["answer"].is_null());
    let diff = Command::new("git")
        .arg("-C")
        .arg(output.join("project"))
        .args(["diff", "--cached", "--name-only"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&diff.stdout).contains("Test.kt"));
    assert!(!run().status.success());
}

#[test]
fn independent_review_comparison_reports_disagreement_and_requires_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let reference = dir.path().join("reference.json");
    let review = dir.path().join("review.json");
    fs::write(
        &reference,
        r#"[{"id":"a","expected":true},{"id":"b","expected":false}]"#,
    )
    .unwrap();
    fs::write(&review, r#"[{"id":"a","answer":false,"evidence":"Test.kt:1"},{"id":"b","answer":null,"evidence":""}]"#).unwrap();
    let invoke = || {
        Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .arg("benchmark-compare-review")
            .arg("--reference")
            .arg(&reference)
            .arg("--review")
            .arg(&review)
            .output()
            .unwrap()
    };
    let out = invoke();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["cases"][0]["status"], "desacuerdo");
    assert_eq!(value["cases"][1]["status"], "pendiente");
    fs::write(
        &review,
        r#"[{"id":"a","answer":false,"evidence":""},{"id":"b","answer":null,"evidence":""}]"#,
    )
    .unwrap();
    assert!(!invoke().status.success());
}

#[test]
fn benchmark_memory_limit_rejects_values_outside_supported_range() {
    for amount in ["255", "65537"] {
        let output = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .args([
                "benchmark-run",
                "--dataset",
                ".",
                "--reviewer-dir",
                ".",
                "--heimdall",
                ".",
                "--memory-mib",
                amount,
            ])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("memory-mib"));
    }
}

#[test]
fn evaluation_rejects_corpus_drift_before_using_labels() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks");
    let source = root.join("controlled_extended");
    let temp = tempfile::tempdir().unwrap();
    for entry in walkdir::WalkDir::new(&source) {
        let entry = entry.unwrap();
        let dest = temp
            .path()
            .join(entry.path().strip_prefix(&source).unwrap());
        if entry.file_type().is_dir() {
            fs::create_dir_all(dest).unwrap();
        } else if entry.file_type().is_file() {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
    let run = root.join("results/2026-12-06-forced-context.json");
    let invoke = || {
        Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .arg("benchmark-prepare-evaluation")
            .arg("--run")
            .arg(&run)
            .arg("--reference")
            .arg(temp.path().join("reference.json"))
            .arg("--dataset")
            .arg(temp.path())
            .output()
            .unwrap()
    };
    let original = invoke();
    assert!(
        original.status.success(),
        "{}",
        String::from_utf8_lossy(&original.stderr)
    );
    let tasks = temp.path().join("tasks.json");
    let original_tasks = fs::read(&tasks).unwrap();
    fs::write(&tasks, b"[]\n").unwrap();
    assert!(!invoke().status.success());
    fs::write(&tasks, original_tasks).unwrap();
    fs::write(
        temp.path()
            .join("project/ui/src/commonMain/kotlin/example/ui/Alpha.kt"),
        "changed\n",
    )
    .unwrap();
    assert!(!invoke().status.success());
}
