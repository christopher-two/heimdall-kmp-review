use serde_json::{json, Value};
use std::{
    fs,
    process::{Command, Stdio},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let tasks: Vec<Value> = serde_json::from_slice(&fs::read(&args[2])?)?;
    let mut sources = String::new();
    for entry in walkdir::WalkDir::new(&args[1])
        .into_iter()
        .filter_entry(|e| e.file_name() != ".git")
        .filter_map(Result::ok)
    {
        if entry.path().extension().is_some_and(|ext| ext == "kt") {
            sources.push_str(&format!(
                "\nFILE {}\n{}\n",
                entry.path().display(),
                fs::read_to_string(entry.path())?
            ));
        }
    }
    let git = Command::new("git")
        .args(["-C", &args[1], "diff", "--cached", "--name-only"])
        .output()?;
    sources.push_str(&format!(
        "\nSTAGED FILES:\n{}",
        String::from_utf8_lossy(&git.stdout)
    ));
    if let Ok(tool) = std::env::var("HEIMDALL_CLI") {
        for module in ["ui", "core/domain"] {
            let out = Command::new(&tool)
                .args([
                    "--repo", &args[1], "audit", "--module", module, "--limit", "30",
                ])
                .output()?;
            if !out.status.success() {
                return Err("audit failed".into());
            }
            let report: Value = serde_json::from_slice(&out.stdout)?;
            let unit = &report["units"][0];
            let compact = json!({"module":module,"signals":unit["signals"],"similar_candidates":unit["similar_candidates"],"same_name_candidates":unit["same_name_candidates"],"expect_actual":unit["expect_actual"]});
            sources.push_str(&format!("\nHEIMDALL AUDIT {module}:\n{compact}\n"));
        }
    }
    let mut answers = Vec::new();
    for task in tasks {
        let question = task["question"].as_str().ok_or("question")?;
        let prompt=format!("You are a Kotlin code reviewer. Answer the question using only the supplied evidence. Output exactly YES, NO, or UNKNOWN.\nEvidence:\n{sources}\nQuestion: {question}\nAnswer:");
        let out = Command::new("/reviewer/bin/llama-cli")
            .args([
                "-m",
                "/reviewer/model.gguf",
                "-p",
                &prompt,
                "-c",
                "4096",
                "-n",
                "8",
                "-t",
                "1",
                "--temp",
                "0",
                "--no-display-prompt",
                "--single-turn",
                "--simple-io",
                "--color",
                "off",
            ])
            .env("LD_LIBRARY_PATH", "/reviewer/bin")
            .stderr(Stdio::null())
            .output()?;
        if !out.status.success() {
            return Err("model execution failed".into());
        }
        let response = String::from_utf8_lossy(&out.stdout).trim().to_uppercase();
        let answer = response
            .lines()
            .rev()
            .find_map(
                |line| match line.trim().trim_matches(|c: char| !c.is_alphabetic()) {
                    "YES" => Some(Some(true)),
                    "NO" => Some(Some(false)),
                    "UNKNOWN" => Some(None),
                    _ => None,
                },
            )
            .unwrap_or(None);
        answers.push(json!({"id":task["id"],"answer":answer,"raw":response}));
    }
    println!("{}", json!({"answers":answers}));
    Ok(())
}
