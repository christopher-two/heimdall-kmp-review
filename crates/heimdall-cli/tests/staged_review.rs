use std::{fs, path::Path, process::Command};

fn git(repo: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
#[test]
fn staged_review_and_context_ignore_unstaged_edits_and_show_deletions() {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q"]);
    git(repo.path(), &["config", "user.name", "Fixture"]);
    git(
        repo.path(),
        &["config", "user.email", "fixture@example.invalid"],
    );
    fs::create_dir(repo.path().join("feature")).unwrap();
    fs::write(repo.path().join("feature/build.gradle.kts"), "plugins {}\n").unwrap();
    fs::write(repo.path().join("feature/B.kt"), "fun shared() = 2\n").unwrap();
    fs::write(repo.path().join("feature/Old.kt"), "class Old\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "base"]);
    fs::remove_file(repo.path().join("feature/Old.kt")).unwrap();
    fs::write(repo.path().join("feature/A.kt"), "fun shared() = 1\n").unwrap();
    git(repo.path(), &["add", "-A"]);
    fs::write(repo.path().join("feature/A.kt"), "fun unstaged() = 99\n").unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .arg("--repo")
            .arg(repo.path())
            .args(args)
            .output()
            .unwrap()
    };
    let result = run(&["prepare", "--staged-snapshot"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["scope"], "git_index_blobs");
    let base = Command::new("git")
        .arg("-C")
        .arg(repo.path())
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    assert_eq!(
        report["base_commit"].as_str().unwrap(),
        String::from_utf8(base.stdout).unwrap().trim()
    );
    assert!(report["diff"]
        .as_str()
        .unwrap()
        .contains("fun shared() = 1"));
    assert!(!report["diff"].as_str().unwrap().contains("unstaged"));
    assert!(report["changes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["status"] == "D" && v["path"] == "feature/Old.kt"));
    assert_eq!(report["units"][0]["same_name_candidates_total"], 1);
    assert!(report["changed_declarations"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["path"] == "feature/A.kt" && item["name"] == "shared"));
    let snapshot = report["snapshot"].as_str().unwrap();
    let context = run(&[
        "candidate-context",
        "--staged",
        "--module",
        "feature",
        "--kind",
        "same-name",
        "--index",
        "0",
        "--snapshot",
        snapshot,
    ]);
    assert!(
        context.status.success(),
        "{}",
        String::from_utf8_lossy(&context.stderr)
    );
    let text = String::from_utf8(context.stdout).unwrap();
    assert!(text.contains("fun shared() = 1"));
    assert!(!text.contains("unstaged"));
    git(repo.path(), &["add", "feature/A.kt"]);
    assert!(!run(&[
        "candidate-context",
        "--staged",
        "--module",
        "feature",
        "--kind",
        "same-name",
        "--index",
        "0",
        "--snapshot",
        snapshot
    ])
    .status
    .success());
}

#[test]
fn staged_review_rejects_unresolved_index_conflicts() {
    use std::io::Write;
    use std::process::Stdio;
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q"]);
    fs::write(repo.path().join("Conflict.kt"), "class Example\n").unwrap();
    let output = Command::new("git")
        .arg("-C")
        .arg(repo.path())
        .args(["hash-object", "-w", "Conflict.kt"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let oid = String::from_utf8(output.stdout).unwrap();
    let mut child = Command::new("git")
        .arg("-C")
        .arg(repo.path())
        .args(["update-index", "--index-info"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    write!(
        child.stdin.take().unwrap(),
        "100644 {} 1\tConflict.kt\n100644 {} 2\tConflict.kt\n",
        oid.trim(),
        oid.trim()
    )
    .unwrap();
    assert!(child.wait().unwrap().success());
    let result = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
        .arg("--repo")
        .arg(repo.path())
        .args(["prepare", "--staged-snapshot"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("conflictos"));
}

#[test]
fn changed_candidate_after_first_hundred_is_available_with_original_index() {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q"]);
    git(repo.path(), &["config", "user.name", "Fixture"]);
    git(
        repo.path(),
        &["config", "user.email", "fixture@example.invalid"],
    );
    let module = repo.path().join("feature");
    fs::create_dir(&module).unwrap();
    fs::write(module.join("build.gradle.kts"), "plugins {}\n").unwrap();
    for i in 0..105 {
        for suffix in ["a", "b"] {
            fs::write(
                module.join(format!("{i:03}{suffix}.kt")),
                format!("fun item{i:03}() = 1\n"),
            )
            .unwrap();
        }
    }
    fs::write(module.join("zzz_original.kt"), "fun lastItem() = 1\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "base"]);
    fs::write(module.join("zzz_new.kt"), "fun lastItem() = 2\n").unwrap();
    git(repo.path(), &["add", "feature/zzz_new.kt"]);
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kmp-review"))
            .arg("--repo")
            .arg(repo.path())
            .args(args)
            .output()
            .unwrap()
    };
    let output = run(&["prepare", "--staged-snapshot"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let unit = &report["units"][0];
    assert_eq!(unit["same_name_candidates_changed_total"], 1);
    let candidate = &unit["same_name_candidates"][0];
    let position = candidate["candidate_index"].as_u64().unwrap();
    assert!(position >= 100);
    let context = run(&[
        "candidate-context",
        "--staged",
        "--module",
        "feature",
        "--kind",
        "same-name",
        "--index",
        &position.to_string(),
        "--snapshot",
        report["snapshot"].as_str().unwrap(),
    ]);
    assert!(
        context.status.success(),
        "{}",
        String::from_utf8_lossy(&context.stderr)
    );
    assert!(String::from_utf8_lossy(&context.stdout).contains("lastItem"));
}

#[test]
fn detects_only_declarations_intersecting_added_lines() {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q"]);
    git(repo.path(), &["config", "user.name", "Fixture"]);
    git(
        repo.path(),
        &["config", "user.email", "fixture@example.invalid"],
    );
    fs::write(repo.path().join("build.gradle.kts"), "plugins {}\n").unwrap();
    let file = repo.path().join("Changes.kt");
    fs::write(
        &file,
        "fun first() = 1\n\nfun second() = 2\n\nfun third() = 3\n",
    )
    .unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "base"]);
    fs::write(
        &file,
        "fun first() = 1\n\nfun second() = 9\n\nfun third() = 3\n",
    )
    .unwrap();
    git(repo.path(), &["add", "Changes.kt"]);
    let output = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
        .arg("--repo")
        .arg(repo.path())
        .args(["prepare", "--staged-snapshot"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let items = report["changed_declarations"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["name"], "second");
    assert_eq!(items[0]["changed_ranges"][0]["start"], 3);
}

#[test]
fn prioritizes_candidates_whose_declarations_intersect_changed_lines() {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q"]);
    git(repo.path(), &["config", "user.name", "Fixture"]);
    git(
        repo.path(),
        &["config", "user.email", "fixture@example.invalid"],
    );
    fs::write(repo.path().join("build.gradle.kts"), "plugins {}\n").unwrap();
    let a = repo.path().join("A.kt");
    fs::write(&a, "fun alpha() = 1\nfun beta() = 2\n").unwrap();
    fs::write(
        repo.path().join("B.kt"),
        "fun alpha() = 3\nfun beta() = 4\n",
    )
    .unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "base"]);
    fs::write(&a, "fun alpha() = 1\nfun beta() = 5\n").unwrap();
    git(repo.path(), &["add", "A.kt"]);
    let output = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
        .arg("--repo")
        .arg(repo.path())
        .args(["prepare", "--staged-snapshot", "--limit", "2"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let candidates = report["units"][0]["same_name_candidates"]
        .as_array()
        .unwrap();
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0]["name"], "beta");
    assert_eq!(
        candidates[0]["change_relation"],
        "declaracion_o_linea_modificada"
    );
    assert_eq!(candidates[1]["name"], "alpha");
    assert_eq!(candidates[1]["change_relation"], "mismo_archivo");
    assert_eq!(candidates[0]["candidate_index"], 1);
}

#[test]
fn staged_review_records_unborn_repository_without_base_commit() {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q"]);
    fs::write(repo.path().join("build.gradle.kts"), "plugins {}\n").unwrap();
    fs::write(repo.path().join("New.kt"), "class New\n").unwrap();
    git(repo.path(), &["add", "."]);
    let output = Command::new(env!("CARGO_BIN_EXE_kmp-review"))
        .arg("--repo")
        .arg(repo.path())
        .args(["prepare", "--staged-snapshot"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["base_commit"].is_null());
    assert!(report["diff"].as_str().unwrap().contains("class New"));
}
