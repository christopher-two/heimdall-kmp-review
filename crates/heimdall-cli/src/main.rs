use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use heimdall_adapters::{audit, snapshot};
use regex::Regex;
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use walkdir::WalkDir;
#[derive(Parser)]
struct Cli {
    #[arg(long, default_value = ".", global = true)]
    repo: PathBuf,
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand)]
enum Action {
    ReviewPackage {
        #[arg(long)]
        audit: PathBuf,
        #[arg(long)]
        module: String,
    },
    ReviewMerge {
        #[arg(long, required = true)]
        result: Vec<PathBuf>,
    },
    GradleGraph {
        #[arg(long)]
        offline: bool,
    },
    MarkReviewed {
        #[arg(long)]
        module: String,
        #[arg(long)]
        snapshot: String,
        #[arg(long)]
        reviewer: String,
        #[arg(long, required = true)]
        file: Vec<String>,
        #[arg(long)]
        cache_dir: Option<PathBuf>,
    },
    Audit {
        #[arg(long)]
        profile: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        #[arg(long)]
        module: Option<String>,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long)]
        gradle_graph: Option<PathBuf>,
        #[arg(long, conflicts_with = "gradle_graph")]
        commit: Option<String>,
        #[arg(long, conflicts_with_all = ["commit", "gradle_graph"])]
        staged: bool,
    },
    Prepare {
        #[arg(long, default_value_t = 8)]
        limit: usize,
        #[arg(long)]
        profile: Option<String>,
    },
    Find {
        query: String,
        #[arg(long, default_value_t = 12)]
        limit: usize,
    },
    Inspect {
        path: String,
        #[arg(long, default_value_t = 1)]
        line: usize,
        #[arg(long, default_value_t = 40)]
        lines: usize,
    },
}
#[derive(Serialize, Clone)]
struct Symbol {
    path: String,
    line: usize,
    kind: String,
    name: String,
    signature: String,
    source_set: Option<String>,
}
fn git(repo: &Path, args: &[&str]) -> Result<String> {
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
fn symbols(repo: &Path) -> Result<Vec<Symbol>> {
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
        let source_set = path
            .split('/')
            .find(|s| s.ends_with("Main") || s.ends_with("Test"))
            .map(str::to_owned);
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
fn main() -> Result<()> {
    let cli = Cli::parse();
    let repo = fs::canonicalize(&cli.repo)?;
    match cli.command {
        Action::ReviewPackage { audit, module } => {
            let report: serde_json::Value = serde_json::from_slice(&fs::read(audit)?)?;
            let status = report["snapshot_status"].as_str().unwrap_or("");
            if status != "estable_no_atomico" {
                bail!("La auditoría es incompleta o inestable");
            }
            let snapshot = report["snapshot_sha256"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Auditoría sin snapshot"))?;
            let unit = report["units"]
                .as_array()
                .and_then(|u| u.iter().find(|u| u["module"].as_str() == Some(&module)))
                .ok_or_else(|| anyhow::anyhow!("Módulo ausente"))?;
            if !unit["files"].is_array() {
                bail!("Se requiere la vista detallada del módulo");
            }
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({"version":1,"snapshot":snapshot,"module":module,"unit":unit,"limitations":report["limitations"],"instruction":"Las señales son candidatas; verifica evidencia y declara la cobertura."})
                )?
            );
        }
        Action::ReviewMerge { result } => {
            let mut reviews = Vec::new();
            for file in result {
                let review: heimdall_core::review::ReviewResult =
                    serde_json::from_slice(&fs::read(file)?)?;
                if review.version != 1
                    || review.snapshot.is_empty()
                    || review.module.is_empty()
                    || review.reviewer.is_empty()
                {
                    bail!("Resultado de revisión inválido");
                }
                if review
                    .findings
                    .iter()
                    .any(|f| f.line == 0 || f.path.is_empty() || f.evidence.trim().is_empty())
                {
                    bail!("Hallazgo sin ubicación o evidencia");
                }
                if reviews
                    .first()
                    .is_some_and(|r: &heimdall_core::review::ReviewResult| {
                        r.snapshot != review.snapshot
                    })
                {
                    bail!("No se pueden mezclar snapshots");
                }
                reviews.push(review);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({"version":1,"snapshot":reviews[0].snapshot,"reviews":reviews,"notice":"Los resultados se conservan por revisor; la cobertura y los hallazgos son declarados y no están verificados automáticamente."})
                )?
            );
        }
        Action::GradleGraph { offline } => {
            audit::gradle_graph(&repo, offline)?;
        }
        Action::MarkReviewed {
            module,
            snapshot,
            reviewer,
            file,
            cache_dir,
        } => {
            audit::mark(
                &repo,
                &module,
                &snapshot,
                &reviewer,
                &file,
                cache_dir.as_deref(),
            )?;
        }
        Action::Audit {
            profile,
            limit,
            cache_dir,
            module,
            offset,
            gradle_graph,
            commit,
            staged,
        } => {
            if let Some(reference) = commit {
                snapshot::audit_commit(
                    &repo,
                    &reference,
                    profile.as_deref(),
                    limit,
                    cache_dir.as_deref(),
                    module.as_deref(),
                    offset,
                )?;
            } else if staged {
                snapshot::audit_index(
                    &repo,
                    profile.as_deref(),
                    limit,
                    cache_dir.as_deref(),
                    module.as_deref(),
                    offset,
                )?;
            } else {
                audit::run(
                    &repo,
                    profile.as_deref(),
                    limit,
                    cache_dir.as_deref(),
                    module.as_deref(),
                    offset,
                    gradle_graph.as_deref(),
                    None,
                )?;
            }
        }
        Action::Find { query, limit } => {
            let q = query.to_lowercase();
            let mut found: Vec<_> = symbols(&repo)?
                .into_iter()
                .filter(|s| {
                    s.name.to_lowercase().contains(&q) || s.signature.to_lowercase().contains(&q)
                })
                .collect();
            found.truncate(limit.min(100));
            println!("{}", serde_json::to_string_pretty(&found)?);
        }
        Action::Inspect { path, line, lines } => {
            let p = fs::canonicalize(repo.join(&path))?;
            if !p.starts_with(&repo) {
                bail!("Ruta fuera del repositorio")
            };
            let text = fs::read_to_string(p)?;
            let selected: Vec<_> = text
                .lines()
                .enumerate()
                .skip(line.saturating_sub(1))
                .take(lines.min(120))
                .map(|(i, s)| serde_json::json!({"line":i+1,"text":s}))
                .collect();
            println!("{}", serde_json::to_string_pretty(&selected)?);
        }
        Action::Prepare { limit, profile } => {
            let diff = git(
                &repo,
                &[
                    "diff",
                    "--cached",
                    "--no-ext-diff",
                    "--unified=3",
                    "--",
                    "*.kt",
                    "*.kts",
                    "libs.versions.toml",
                ],
            )?;
            let files = git(
                &repo,
                &[
                    "diff",
                    "--cached",
                    "--name-only",
                    "--diff-filter=ACMR",
                    "--",
                    "*.kt",
                    "*.kts",
                    "libs.versions.toml",
                ],
            )?;
            let all = symbols(&repo)?;
            let changed: Vec<_> = files.lines().collect();
            let mut staged_symbols = Vec::new();
            let re = Regex::new(
                r"\b(class|interface|object|fun|typealias)\s+(?:<[^>]+>\s*)?([A-Za-z_][A-Za-z0-9_]*)",
            )?;
            for path in &changed {
                if !path.ends_with(".kt") {
                    continue;
                }
                let content = git(&repo, &["show", &format!(":{path}")])?;
                for (i, line) in content.lines().enumerate() {
                    let t = line.trim();
                    if t.starts_with("//") || t.starts_with('*') {
                        continue;
                    }
                    if let Some(c) = re.captures(t) {
                        staged_symbols.push(Symbol {
                            path: (*path).into(),
                            line: i + 1,
                            kind: c[1].into(),
                            name: c[2].into(),
                            signature: t.chars().take(240).collect(),
                            source_set: path
                                .split('/')
                                .find(|x| x.ends_with("Main") || x.ends_with("Test"))
                                .map(str::to_owned),
                        });
                    }
                }
            }
            let rules: Vec<serde_json::Value> = match profile.as_deref() {
                None => vec![],
                Some("jukskani") => {
                    serde_json::from_str(include_str!("../../../profiles/jukskani/rules.json"))?
                }
                Some(x) => bail!("Perfil desconocido: {x}"),
            };
            let selected: Vec<_> = rules
                .into_iter()
                .filter(|r| {
                    r["when"].as_array().is_some_and(|a| {
                        a.iter().any(|w| {
                            changed
                                .iter()
                                .any(|p| p.contains(w.as_str().unwrap_or("\0")))
                        })
                    })
                })
                .collect();
            let modules: Vec<_> = changed
                .iter()
                .map(|p| {
                    let mut d = Path::new(p).parent();
                    while let Some(dir) = d {
                        if repo.join(dir).join("build.gradle.kts").exists() {
                            return serde_json::json!({"path":p,"module":dir.to_string_lossy()});
                        }
                        d = dir.parent();
                    }
                    serde_json::json!({"path":p,"module":null})
                })
                .collect();
            let mut related = Vec::new();
            for s in &staged_symbols {
                for candidate in all
                    .iter()
                    .filter(|c| c.path != s.path && c.name.eq_ignore_ascii_case(&s.name))
                    .take(3)
                {
                    if related.len() >= limit.min(50) {
                        break;
                    }
                    related.push(candidate.clone());
                }
            }
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({"scope":"staged","files":changed,"diff":diff,"modules":modules,"rules":selected,"changed_symbols_staged":staged_symbols,"related_exact_names":related,"notice":"Declaraciones cambiadas y diff usan staging; candidatos y detección de módulos usan árbol de trabajo. Análisis heurístico; candidatos no prueban duplicación."})
                )?
            );
        }
    }
    Ok(())
}
