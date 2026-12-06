use anyhow::{bail, Result};
use regex::Regex;
use serde::Serialize;
use std::{fs, path::Path, process::Command};
use walkdir::WalkDir;
#[derive(Serialize, Clone)]
pub(crate) struct Symbol {
    pub(crate) path: String,
    pub(crate) line: usize,
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) signature: String,
    pub(crate) source_set: Option<String>,
}
pub(crate) fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let o = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()?;
    if !o.status.success() {
        bail!("git: {}", String::from_utf8_lossy(&o.stderr));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}
pub(crate) fn symbols(repo: &Path) -> Result<Vec<Symbol>> {
    let re = Regex::new(
        r"\b(class|interface|object|fun|typealias)\s+(?:<[^>]+>\s*)?([A-Za-z_][A-Za-z0-9_]*)",
    )?;
    let mut out = Vec::new();
    for e in WalkDir::new(repo)
        .into_iter()
        .filter_entry(|e| {
            !matches!(
                e.file_name().to_str(),
                Some(".git" | ".gradle" | "build" | ".idea" | "node_modules" | ".kotlin")
            )
        })
        .filter_map(|x| x.ok())
        .filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "kt"))
    {
        let path = e
            .path()
            .strip_prefix(repo)?
            .to_string_lossy()
            .replace('\\', "/");
        let parts: Vec<_> = path.split('/').collect();
        let source_set = parts
            .windows(3)
            .find(|p| {
                p[0] == "src"
                    && (p[1].ends_with("Main") || p[1].ends_with("Test"))
                    && matches!(p[2], "kotlin" | "java")
            })
            .map(|p| p[1].to_owned());
        if let Ok(content) = fs::read_to_string(e.path()) {
            for (i, line) in content.lines().enumerate() {
                let t = line.trim();
                if t.starts_with("//") || t.starts_with('*') {
                    continue;
                }
                if let Some(c) = re.captures(t) {
                    out.push(Symbol {
                        path: path.clone(),
                        line: i + 1,
                        kind: c[1].into(),
                        name: c[2].into(),
                        signature: t.chars().take(240).collect(),
                        source_set: source_set.clone(),
                    });
                }
            }
        }
    }
    Ok(out)
}
