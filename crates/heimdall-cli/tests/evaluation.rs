use std::{fs, process::Command};
#[test]
fn reports_missing_predictions_without_counting_them_as_negatives() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("cases.json");
    fs::write(&data,r#"[{"id":"a","expected":true,"baseline":false,"heimdall":true},{"id":"b","expected":false,"baseline":true,"heimdall":false},{"id":"c","expected":true,"baseline":null,"heimdall":null}]"#).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
        .args(["evaluate", "--input"])
        .arg(&data)
        .output()
        .unwrap();
    assert!(out.status.success());
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["heimdall"]["pending"], 1);
    assert_eq!(report["heimdall"]["true_positive"], 1);
    assert_eq!(report["baseline"]["false_negative"], 1);
    assert_eq!(report["baseline"]["false_positive"], 1);
}
