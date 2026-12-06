use std::{fs, process::Command};

#[test]
fn deduplicates_pairs_and_detects_short_compose_bodies() {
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
    for (file, name) in [("A.kt", "GreetingCard"), ("B.kt", "WelcomeCard")] {
        fs::write(module.join(file), format!("@Composable\nfun {name}(name: String) {{\n    Card {{\n        Text(\"Hola, $name\")\n    }}\n}}\n")).unwrap();
    }
    fs::write(
        module.join("C.kt"),
        "fun statusLabel(enabled: Boolean): String = if (enabled) \"active\" else \"inactive\"\n",
    )
    .unwrap();
    fs::write(
        module.join("D.kt"),
        "fun statusLabel(online: Boolean): String = if (online) \"online\" else \"offline\"\n",
    )
    .unwrap();
    let audit = || {
        let out = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .arg("--repo")
            .arg(repo.path())
            .args(["audit", "--module", "feature/ui", "--limit", "100"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    let first = audit();
    let unit = &first["units"][0];
    assert_eq!(unit["same_name_candidates_total"], 1);
    assert_eq!(
        unit["same_name_candidates"][0]["match_reason"],
        "same_name_and_declaration_kind"
    );
    assert_eq!(unit["similar_candidates_total"], 1);
    assert_eq!(
        unit["similar_candidates"][0]["match_reason"],
        "equal_small_composable_fingerprint"
    );
    assert_eq!(
        unit["similar_candidates"][0]["different_fingerprint_lines"],
        0
    );
    assert_eq!(unit["similar_candidates"][0]["same_body_structure"], true);
    assert_eq!(
        unit["similar_candidates"],
        audit()["units"][0]["similar_candidates"]
    );
}

#[test]
fn detects_matching_one_line_compose_body_across_modules() {
    let repo = tempfile::tempdir().unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(repo.path())
        .status()
        .unwrap()
        .success());
    for module in ["core/ui", "feature/profile"] {
        fs::create_dir_all(repo.path().join(module)).unwrap();
        fs::write(
            repo.path().join(module).join("build.gradle.kts"),
            "plugins {}\n",
        )
        .unwrap();
    }
    fs::write(
        repo.path().join("core/ui/A.kt"),
        "@Composable\nfun StatusPill(text: String) {\n    Surface { Text(text) }\n}\n",
    )
    .unwrap();
    fs::write(
        repo.path().join("feature/profile/B.kt"),
        "@Composable\nfun ProfileStatus(text: String) {\n    Surface { Text(text) }\n}\n",
    )
    .unwrap();
    fs::write(repo.path().join("feature/profile/C.kt"), "@Composable\nfun StatusEditor(text: String, edit: () -> Unit) {\n    Surface(onClick = edit) { Text(text) }\n}\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
        .arg("--repo")
        .arg(repo.path())
        .args(["audit", "--module", "feature/profile", "--limit", "100"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let candidates = report["units"][0]["similar_candidates"].as_array().unwrap();
    assert!(candidates
        .iter()
        .any(|x| x["name"] == "ProfileStatus" && x["other_name"] == "StatusPill"));
    let matching = candidates
        .iter()
        .find(|x| x["name"] == "ProfileStatus" && x["other_name"] == "StatusPill")
        .unwrap();
    assert_eq!(matching["shared_lines"], 1);
    assert_eq!(matching["matching_exact_body"], true);
    assert!(!candidates
        .iter()
        .any(|x| x["name"] == "StatusEditor" || x["other_name"] == "StatusEditor"));
}
