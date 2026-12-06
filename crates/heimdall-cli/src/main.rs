mod arguments;
mod benchmark;
mod evaluation;
mod review;
mod review_context;
mod search;
use anyhow::{bail, Result};
use arguments::{Action, Cli};
use clap::Parser;
use heimdall_adapters::{audit, snapshot};
use regex::Regex;
use search::{git, symbols, Symbol};
use std::{fs, path::Path};
fn main() -> Result<()> {
    let cli = Cli::parse();
    let repo = fs::canonicalize(&cli.repo)?;
    match cli.command {
        Action::BenchmarkExportReview { dataset, output } => {
            benchmark::export_review(&dataset, &output)?
        }
        Action::BenchmarkCompareReview { reference, review } => {
            benchmark::compare_review(&reference, &review)?
        }
        Action::BenchmarkRun {
            dataset,
            reviewer_dir,
            heimdall,
            image,
            memory_mib,
        } => benchmark::run(&dataset, &reviewer_dir, &heimdall, &image, memory_mib)?,
        Action::BenchmarkPrepareEvaluation {
            run,
            reference,
            dataset,
        } => benchmark::prepare_evaluation(&run, &reference, dataset.as_deref())?,
        Action::CandidateContext {
            module,
            kind,
            index,
            snapshot,
            cache_dir,
            staged,
            profile,
        } => {
            let context = if staged {
                audit::staged_context(&repo, &module, &kind, index, &snapshot, profile.as_deref())?
            } else {
                audit::candidate_context(
                    &repo,
                    &module,
                    &kind,
                    index,
                    &snapshot,
                    cache_dir.as_deref(),
                )?
            };
            println!("{}", serde_json::to_string_pretty(&context)?);
        }
        Action::Evaluate { input } => evaluation::run(&input)?,
        Action::DecisionsCandidates { module, limit } => {
            let input = audit::prepare_candidates(&repo, &module, limit)?;
            println!("{}", serde_json::to_string_pretty(&input)?);
        }
        Action::DecisionsPreview { input } => decisions_preview(&input)?,
        Action::DecisionsRun { input, confirm } => decisions_run(&repo, &input, &confirm)?,
        Action::ReviewPackage { audit, module } => review::package(audit, module)?,
        Action::ReviewMerge { result, package } => review::merge(result, package)?,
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
            component_query,
            component_kind,
            commit,
            staged,
        } => {
            let filter = heimdall_core::ComponentFilter {
                query: component_query,
                kind: component_kind,
            };
            if let Some(reference) = commit {
                snapshot::audit_commit(
                    &repo,
                    &reference,
                    profile.as_deref(),
                    limit,
                    cache_dir.as_deref(),
                    module.as_deref(),
                    offset,
                    &filter,
                )?;
            } else if staged {
                snapshot::audit_index(
                    &repo,
                    profile.as_deref(),
                    limit,
                    cache_dir.as_deref(),
                    module.as_deref(),
                    offset,
                    &filter,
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
                    &filter,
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
        Action::Prepare {
            limit,
            profile,
            staged_snapshot,
        } if staged_snapshot => {
            let result = audit::prepare_staged(&repo, profile.as_deref(), limit)?;
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
        Action::Prepare { limit, profile, .. } => {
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

fn decisions_payload(
    path: &Path,
) -> Result<(
    heimdall_core::decisions::DecisionInput,
    serde_json::Value,
    String,
)> {
    let input: heimdall_core::decisions::DecisionInput = serde_json::from_slice(&fs::read(path)?)?;
    let payload = heimdall_adapters::decisions::prepare(&input)?;
    let digest = heimdall_core::content_hash(&serde_json::to_vec(&(&input, &payload))?);
    Ok((input, payload, digest))
}
fn decisions_preview(path: &Path) -> Result<()> {
    let (input, payload, digest) = decisions_payload(path)?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"project":input.project,"snapshot":input.snapshot,"payload_sha256":digest,"payload":payload,"notice":"Vista previa: no se enviaron datos. Revisa todo el contenido antes de autorizarlo."})
        )?
    );
    Ok(())
}
fn decisions_run(repo: &Path, path: &Path, confirm: &str) -> Result<()> {
    let (input, payload, digest) = decisions_payload(path)?;
    if digest != confirm {
        bail!("La confirmación no coincide con la carga; revisa la vista previa");
    }
    let project = fs::canonicalize(&input.project)?;
    let allowed = std::env::var_os("HEIMDALL_GEMINI_PROJECT").ok_or_else(|| {
        anyhow::anyhow!("Activa explícitamente el proyecto mediante HEIMDALL_GEMINI_PROJECT")
    })?;
    if project != repo || fs::canonicalize(allowed)? != repo {
        bail!("El proyecto autorizado no coincide con el seleccionado");
    }
    if input.source.as_deref() == Some("local_index") {
        audit::validate_index_snapshot(repo, &input.snapshot)?;
        audit::validate_candidate_policy(repo, &input)?;
    }
    let key = std::env::var("GEMINI_API_KEY")
        .map_err(|_| anyhow::anyhow!("GEMINI_API_KEY no está configurada"))?;
    let started = std::time::Instant::now();
    let response = heimdall_adapters::decisions::send(&payload, &key)?;
    let suggestions = heimdall_adapters::decisions::validate_response(&response, &input)?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"version":1,"snapshot":input.snapshot,"payload_sha256":digest,"model":"gemini-decision-1","suggestions":suggestions,"usage":response["usage"],"latency_ms":started.elapsed().as_millis(),"notice":"Sugerencias sin calibrar; no prueban infracciones ni bloquean commits."})
        )?
    );
    Ok(())
}
