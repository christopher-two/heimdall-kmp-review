use std::{collections::BTreeMap, fs, path::Path, process::Command};

#[test]
fn reference_files_and_evaluation_template_are_consistent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/corpus");
    let reference: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read(root.join("reference.json")).unwrap()).unwrap();
    let template: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read(root.join("evaluation.json")).unwrap()).unwrap();
    assert!(!reference.is_empty());
    let mut labels = BTreeMap::new();
    for case in reference {
        let id = case["id"].as_str().unwrap();
        assert!(labels
            .insert(id.to_owned(), case["expected"].as_bool().unwrap())
            .is_none());
        assert!(!case["question"].as_str().unwrap().is_empty());
        assert!(!case["rationale"].as_str().unwrap().is_empty());
        let paths = case["paths"].as_array().unwrap();
        assert!(!paths.is_empty());
        for path in paths {
            let path = path.as_str().unwrap();
            assert!(!path.contains(".."));
            assert!(root.join(path).is_file(), "{path}");
        }
    }
    assert_eq!(labels.len(), template.len());
    for case in template {
        let id = case["id"].as_str().unwrap();
        assert_eq!(labels.remove(id), case["expected"].as_bool());
        assert!(case["baseline"].is_null());
        assert!(case["heimdall"].is_null());
    }
    assert!(labels.is_empty());
    let result = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
        .args(["evaluate", "--input"])
        .arg(root.join("evaluation.json"))
        .output()
        .unwrap();
    assert!(result.status.success());
    let metrics: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(metrics["paired_cases"], 0);
    assert_eq!(metrics["baseline"]["pending"], 4);
    assert_eq!(metrics["heimdall"]["pending"], 4);
}
