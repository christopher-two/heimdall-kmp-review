use anyhow::{bail, Context, Result};
use heimdall_core::content_hash;
mod cache;
mod candidate_context;
mod decision_input;
mod decision_policy;
pub use candidate_context::candidate_context;
pub use decision_input::{prepare_candidates, validate_index_snapshot};
pub use decision_policy::validate_candidate_policy;
mod gradle;
mod parsing;
mod progress;
mod staged;
mod staged_changes;
pub use staged::{prepare_staged, staged_context};
#[cfg(test)]
mod tests;
mod units;
use cache::{load_cache, save_cache};
pub use gradle::gradle_graph;
use parsing::parse;
pub use progress::mark;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::Path,
    process::Command,
};
use units::{build_units, build_units_all};

const VERSION: u32 = 15;
#[derive(Serialize, Deserialize, Clone)]
struct Declaration {
    line: usize,
    end_line: usize,
    name: String,
    kind: String,
    signature: String,
    header: String,
    visibility: Option<String>,
    fingerprint: Vec<String>,
    body_structure: Option<String>,
    composable: bool,
    preview: bool,
    multiplatform: Option<String>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Signal {
    line: usize,
    kind: String,
    evidence: String,
}
#[derive(Serialize, Deserialize, Clone)]
struct Call {
    name: String,
    line: usize,
}
#[derive(Serialize, Deserialize, Clone)]
struct Record {
    path: String,
    hash: String,
    module: String,
    source_set: Option<String>,
    package: Option<String>,
    declarations: Vec<Declaration>,
    calls: Vec<Call>,
    imports: Vec<String>,
    dependencies: Vec<String>,
    signals: Vec<Signal>,
}
#[derive(Serialize, Deserialize)]
struct Cache {
    version: u32,
    repo: String,
    profile: Option<String>,
    records: Vec<Record>,
}
#[derive(Serialize, Deserialize, Default)]
struct Progress {
    snapshot: String,
    modules: BTreeMap<String, Attestation>,
}
#[derive(Serialize, Deserialize)]
struct Attestation {
    reviewer: String,
    files: BTreeSet<String>,
}
fn snapshot(records: &[Record], profile: Option<&str>) -> Result<String> {
    let rules_hash = if profile == Some("jukskani") {
        Some(hash(include_bytes!(
            "../../../../profiles/jukskani/rules.json"
        )))
    } else {
        None
    };
    Ok(hash(&serde_json::to_vec(&(
        VERSION,
        profile,
        rules_hash,
        records
            .iter()
            .map(|r| (&r.path, &r.hash))
            .collect::<Vec<_>>(),
    ))?))
}
fn hash(bytes: &[u8]) -> String {
    content_hash(bytes)
}
pub fn run(
    repo: &Path,
    profile: Option<&str>,
    limit: usize,
    cache_dir: Option<&Path>,
    module_filter: Option<&str>,
    offset: usize,
    gradle_graph_path: Option<&Path>,
    source_commit: Option<&str>,
    component_filter: &heimdall_core::ComponentFilter,
) -> Result<()> {
    let external_graph: Option<serde_json::Value> = if let Some(path) = gradle_graph_path {
        let g: serde_json::Value =
            serde_json::from_slice(&fs::read(path).context("No se pudo leer el grafo Gradle")?)?;
        let modules = g["graph"]["modules"]
            .as_array()
            .context("Grafo Gradle sin módulos")?;
        if g["source"] != "gradle_projects_evaluated"
            || !modules.iter().any(|m| {
                m["path"] == ":"
                    && m["directory"]
                        .as_str()
                        .and_then(|p| fs::canonicalize(p).ok())
                        .as_deref()
                        == Some(repo)
            })
        {
            bail!("El grafo no corresponde al repositorio seleccionado");
        }
        Some(g)
    } else {
        None
    };
    let rules: Vec<serde_json::Value> = match profile {
        None => vec![],
        Some("jukskani") => {
            serde_json::from_str(include_str!("../../../../profiles/jukskani/rules.json"))?
        }
        Some(p) => bail!("Perfil desconocido: {p}"),
    };
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ])
        .output()?;
    if !out.status.success() {
        bail!("git ls-files: {}", String::from_utf8_lossy(&out.stderr));
    }
    let paths: Vec<String> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|b| !b.is_empty())
        .map(|b| std::str::from_utf8(b).map(str::to_owned))
        .collect::<std::result::Result<_, _>>()
        .context("La auditoría requiere rutas UTF-8")?;
    let paths: BTreeSet<_> = paths
        .into_iter()
        .filter(|p| p.ends_with(".kt") || p.ends_with(".kts") || p.ends_with("libs.versions.toml"))
        .collect();
    let modules: BTreeSet<String> = paths
        .iter()
        .filter_map(|p| {
            p.strip_suffix("build.gradle.kts")
                .map(|x| x.trim_end_matches('/').to_owned())
        })
        .collect();
    let cache_base = cache_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join("kmp-review-cache"));
    fs::create_dir_all(&cache_base)?;
    let cache_path = cache_base.join(format!(
        "{}.sqlite",
        hash(repo.to_string_lossy().as_bytes())
    ));
    let old: HashMap<String, Record> = load_cache(&cache_path)
        .ok()
        .filter(|c| c.version == VERSION && c.repo == repo.to_string_lossy())
        .map(|c| c.records.into_iter().map(|r| (r.path.clone(), r)).collect())
        .unwrap_or_default();
    let decl = Regex::new(
        r"\b(class|interface|object|fun|typealias)\s+(?:<[^>]+>\s*)?([A-Za-z_][A-Za-z0-9_]*)",
    )?;
    let dep = Regex::new(r#"project\s*\(\s*["'](:[^"']+)["']\s*\)"#)?;
    let accessor = Regex::new(r"\bprojects\.([A-Za-z_][A-Za-z0-9_.]*)")?;
    let mut records = Vec::new();
    let mut errors = Vec::new();
    let mut reused = 0;
    let mut updated = 0;
    for path in &paths {
        let full = repo.join(path);
        match fs::read(&full) {
            Ok(bytes) => {
                let h = hash(&bytes);
                let module = modules
                    .iter()
                    .filter(|m| m.is_empty() || path.starts_with(&format!("{m}/")))
                    .max_by_key(|m| m.len())
                    .cloned()
                    .unwrap_or_else(|| "(sin módulo Gradle)".into());
                if let Some(r) = old.get(path).filter(|r| r.hash == h && r.module == module) {
                    records.push(r.clone());
                    reused += 1;
                } else {
                    records.push(parse(path, &bytes, &modules, &decl, &dep, &accessor));
                    updated += 1;
                }
            }
            Err(e) => errors.push(serde_json::json!({"path":path,"error":e.to_string()})),
        }
    }
    let mut changed = Vec::new();
    for r in &records {
        match fs::read(repo.join(&r.path)) {
            Ok(b) if hash(&b) == r.hash => {}
            _ => changed.push(r.path.clone()),
        }
    }
    let out2 = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ])
        .output()?;
    if !out2.status.success() {
        bail!("No se pudo comprobar el inventario Git");
    }
    let paths_after: BTreeSet<String> = out2
        .stdout
        .split(|b| *b == 0)
        .filter(|b| !b.is_empty())
        .map(|b| std::str::from_utf8(b).map(str::to_owned))
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|p| p.ends_with(".kt") || p.ends_with(".kts") || p.ends_with("libs.versions.toml"))
        .collect();
    let inventory_changed = paths != paths_after;
    if changed.is_empty() && errors.is_empty() && !inventory_changed {
        let cache = Cache {
            version: VERSION,
            repo: repo.to_string_lossy().into_owned(),
            profile: profile.map(str::to_owned),
            records: records.clone(),
        };
        save_cache(&cache_path, &cache)?;
    }
    let snapshot_id = snapshot(&records, profile)?;
    let progress_path = cache_path.with_extension("progress.json");
    let progress: Progress = fs::read(&progress_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .filter(|p: &Progress| {
            p.snapshot == snapshot_id
                && changed.is_empty()
                && errors.is_empty()
                && !inventory_changed
        })
        .unwrap_or_default();
    let included_builds: Vec<_> = records
        .iter()
        .flat_map(|r| {
            r.dependencies.iter().filter_map(|d| {
                let mut p = d.splitn(3, ':');
                let line = p.next()?.parse::<usize>().ok()?;
                if p.next()? != "included_build" {
                    return None;
                }
                Some(serde_json::json!({"path":r.path,"line":line,"expression":p.next()?}))
            })
        })
        .collect();
    let mut calls_by_name: HashMap<&str, Vec<serde_json::Value>> = HashMap::new();
    for record in &records {
        for call in &record.calls {
            calls_by_name.entry(&call.name).or_default().push(
                serde_json::json!({"path":record.path,"line":call.line,"module":record.module}),
            );
        }
    }
    let components:Vec<_> = records.iter().filter(|r|module_filter.is_none_or(|m|r.module==m)).flat_map(|r|r.declarations.iter().filter(|d| d.composable).map(|d| {
        let calls=calls_by_name.get(d.name.as_str());
        serde_json::json!({"name":d.name,"path":r.path,"line":d.line,"header":d.header,"visibility":d.visibility,"module":r.module,"source_set":r.source_set,"kind":if d.preview {"preview"} else if d.name.ends_with("Screen") {"screen"} else if d.name.ends_with("Root") {"root"} else {"component"},"classification":"naming_convention","usage_matches_total":calls.map_or(0,|v|v.len()),"usage_matches":calls.map(|v|v.iter().take(10).collect::<Vec<_>>()).unwrap_or_default(),"usage_kind":"syntactic_name_match"})
    })).collect();
    let query = component_filter
        .query
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let components: Vec<_> = components
        .into_iter()
        .filter(|v| {
            let matches_kind = component_filter
                .kind
                .as_deref()
                .is_none_or(|k| v["kind"].as_str() == Some(k));
            let matches_query = query.is_empty()
                || ["name", "path", "module"].iter().any(|key| {
                    v[*key]
                        .as_str()
                        .is_some_and(|text| text.to_lowercase().contains(&query))
                });
            matches_kind && matches_query
        })
        .collect();
    let (project_units_total, units) = build_units(
        &records,
        &rules,
        &modules,
        &progress,
        module_filter,
        limit,
        offset,
        &external_graph,
    )?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"scope":if source_commit.is_some_and(|v|v.starts_with("index:")){"git_index_blobs"}else if source_commit.is_some(){"git_commit_blobs"}else{"working_tree_git_tracked_and_untracked_nonignored"},"source_commit":source_commit,"gradle_graph_input":gradle_graph_path,"profile":profile,"coverage":{"indexed_files":records.len(),"failed_files":errors,"changed_during_scan":changed,"semantic_reviewed_files_declared":progress.modules.values().map(|a|a.files.len()).sum::<usize>(),"units_total":project_units_total,"units_with_attestation":progress.modules.len(),"units_returned":units.len(),"inventory_changed":inventory_changed},"cache":{"path":cache_path,"reused":reused,"parsed":updated},"snapshot_status":if !errors.is_empty(){"incompleto"}else if !changed.is_empty() || inventory_changed {"inestable"}else{"estable_no_atomico"},"snapshot_sha256":snapshot_id,"included_builds":included_builds,"component_filter":{"query":component_filter.query,"kind":component_filter.kind},"components_total":components.len(),"components":components.iter().skip(offset).take(limit.clamp(1,100)).collect::<Vec<_>>(),"components_next_offset":if offset.saturating_add(limit.clamp(1,100))<components.len(){Some(offset+limit.clamp(1,100))}else{None},"units":units,"limitations":["Inventario limitado a Kotlin, Gradle Kotlin y catálogo de versiones; Git ignora archivos excluidos.","Análisis estático parcial; un grafo evaluado adicional puede haberse generado en otro momento y no está vinculado al snapshot.","Señales y similitudes léxicas son candidatos; la comparación por líneas no comprende Kotlin ni prueba duplicación.","El avance es declarado por el revisor; no demuestra que se haya revisado semánticamente cada archivo.","El árbol de trabajo no es atómico; las capturas de commit rechazan submódulos y enlaces simbólicos."]})
        )?
    );
    Ok(())
}
