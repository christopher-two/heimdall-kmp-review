use serde_json::{json, Value};
use std::{
    fs,
    process::{Command, Stdio},
};

fn model(prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
    let out = Command::new("/reviewer/bin/llama-cli")
        .args([
            "-m",
            "/reviewer/model.gguf",
            "-p",
            prompt,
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
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_uppercase())
}
fn choice(response: &str, options: &[&str]) -> Option<String> {
    response
        .lines()
        .rev()
        .map(|line| line.trim().trim_matches(|c: char| !c.is_alphabetic()))
        .find(|line| options.contains(line))
        .map(str::to_owned)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let tasks: Vec<Value> = serde_json::from_slice(&fs::read(&args[2])?)?;
    let mut sources = String::new();
    for entry in walkdir::WalkDir::new(&args[1])
        .sort_by_file_name()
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
    if !git.status.success() {
        return Err("git failed".into());
    }
    sources.push_str(&format!(
        "\nSTAGED FILES:\n{}",
        String::from_utf8_lossy(&git.stdout)
    ));
    let mut answers = Vec::new();
    for task in tasks {
        let question = task["question"].as_str().ok_or("question")?;
        let mut evidence = sources.clone();
        let mut selected: Option<String> = None;
        let mut selection_tail: Option<String> = None;
        if let Ok(tool) = std::env::var("HEIMDALL_CLI") {
            let selection = model(&format!("You are a Kotlin reviewer. The AUDIT tool reports possible code similarities and architecture signals. Based on this question, choose whether to call it. Output only AUDIT or SKIP.\nQuestion: {question}\nChoice:"))?;
            selected = choice(&selection, &["AUDIT", "SKIP"]);
            selection_tail = Some(
                selection
                    .chars()
                    .rev()
                    .take(500)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect(),
            );
            if selected.as_deref() == Some("AUDIT") {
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
                    evidence.push_str(&format!("\nHEIMDALL AUDIT {module}:\n{compact}\n"));
                }
            }
        }
        let response = model(&format!("You are a Kotlin code reviewer. Answer the question using only the supplied evidence. Output exactly YES, NO, or UNKNOWN.\nEvidence:\n{evidence}\nQuestion: {question}\nAnswer:"))?;
        let answer = match choice(&response, &["YES", "NO", "UNKNOWN"]).as_deref() {
            Some("YES") => Some(true),
            Some("NO") => Some(false),
            _ => None,
        };
        let response_tail: String = response
            .chars()
            .rev()
            .take(500)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        answers.push(json!({"id":task["id"],"answer":answer,"tool_selection":selected,"selection_tail":selection_tail,"raw_tail":response_tail}));
    }
    println!("{}", json!({"answers":answers}));
    Ok(())
}
