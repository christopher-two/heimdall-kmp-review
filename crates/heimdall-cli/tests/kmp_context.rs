use std::{fs, process::Command};

#[test]
fn reports_source_sets_expect_actual_and_serialization_as_inferences() {
    let repo = tempfile::tempdir().unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(repo.path())
        .status()
        .unwrap()
        .success());
    let module = repo.path().join("shared/domain");
    for source_set in ["commonMain", "androidMain"] {
        fs::create_dir_all(module.join(format!("src/{source_set}/kotlin/sample/domain"))).unwrap();
    }
    fs::write(module.join("build.gradle.kts"), "plugins {}\n").unwrap();
    fs::write(
        module.join("src/commonMain/kotlin/sample/domain/Clock.kt"),
        "package sample.domain\nexpect class Clock() { fun now(): Long }\n",
    )
    .unwrap();
    fs::write(module.join("src/androidMain/kotlin/sample/domain/Clock.kt"), "package sample.domain\nactual class Clock actual constructor() { actual fun now(): Long = 0 }\n").unwrap();
    fs::write(module.join("src/commonMain/kotlin/sample/domain/Dto.kt"), "package sample.domain\nimport kotlinx.serialization.Serializable\n@Serializable\ndata class UserDto(val id: String)\n").unwrap();
    fs::write(
        module.join("src/commonMain/kotlin/sample/domain/OtherClock.kt"),
        "package another.feature\nclass Clock\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
        .arg("--repo")
        .arg(repo.path())
        .args(["audit", "--module", "shared/domain"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let unit = &report["units"][0];
    assert_eq!(unit["expect_actual_total"], 1);
    let names = unit["same_name_candidates"].as_array().unwrap();
    let clocks: Vec<_> = names
        .iter()
        .filter(|candidate| candidate["name"] == "Clock")
        .collect();
    assert_eq!(clocks.len(), 2);
    assert!(clocks.iter().all(|candidate| candidate["path"]
        .as_str()
        .unwrap()
        .ends_with("OtherClock.kt")
        || candidate["other_path"]
            .as_str()
            .unwrap()
            .ends_with("OtherClock.kt")));
    assert_eq!(
        unit["expect_actual"][0]["classification"],
        "inferencia_sintactica"
    );
    let sets = unit["source_sets"].as_array().unwrap();
    assert!(sets.contains(&"commonMain".into()) && sets.contains(&"androidMain".into()));
    assert!(unit["signals"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["kind"] == "serializacion_en_domain_observada"));
}
