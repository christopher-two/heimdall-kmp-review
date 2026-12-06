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
