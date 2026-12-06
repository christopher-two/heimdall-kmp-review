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
