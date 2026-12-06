//! A review view built exclusively from Git index blobs.
use super::*;
use heimdall_core::Snapshot;
use serde_json::{json, Value};

struct Index {
    source: crate::snapshot::GitCommit,
    records: Vec<Record>,
    modules: BTreeSet<String>,
    snapshot: String,
}
impl Index {
    fn open(repo: &Path, profile: Option<&str>) -> Result<Self> {
        let source = crate::snapshot::GitCommit::open_index(repo)?;
        let paths: Vec<_> = source
            .paths()?
            .into_iter()
            .filter(|p| {
                p.ends_with(".kt") || p.ends_with(".kts") || p.ends_with("libs.versions.toml")
            })
            .collect();
        let modules: BTreeSet<String> = paths
            .iter()
            .filter_map(|p| {
                p.strip_suffix("build.gradle.kts")
                    .map(|x| x.trim_end_matches('/').to_owned())
            })
            .collect();
        let decl = Regex::new(
            r"\b(class|interface|object|fun|typealias)\s+(?:<[^>]+>\s*)?([A-Za-z_][A-Za-z0-9_]*)",
        )?;
        let dep = Regex::new(r#"project\s*\(\s*["'](:[^"']+)["']\s*\)"#)?;
        let accessor = Regex::new(r"\bprojects\.([A-Za-z_][A-Za-z0-9_.]*)")?;
        let mut records = Vec::new();
        for path in &paths {
            records.push(parse(
                path,
                &source.read(Path::new(path))?,
                &modules,
                &decl,
                &dep,
                &accessor,
            ));
        }
        let snapshot = snapshot(&records, profile)?;
        Ok(Self {
            source,
            records,
            modules,
            snapshot,
        })
    }
    fn recheck(&self, repo: &Path) -> Result<()> {
        if crate::snapshot::GitCommit::open_index(repo)?.identity() != self.source.identity() {
            bail!("El índice Git cambió durante la consulta");
        }
        Ok(())
    }
}
fn rules(profile: Option<&str>) -> Result<Vec<Value>> {
    match profile {
        None => Ok(vec![]),
        Some("jukskani") => Ok(serde_json::from_str(include_str!(
            "../../../../profiles/jukskani/rules.json"
        ))?),
        Some(_) => bail!("Perfil desconocido"),
    }
}
fn base_commit(repo: &Path) -> Result<Option<String>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
        .output()?;
    if output.status.success() {
        return Ok(Some(String::from_utf8(output.stdout)?.trim().to_owned()));
    }
    if output.status.code() == Some(1) {
        return Ok(None);
    }
    bail!("No se pudo identificar el commit base de staging")
}
fn changes(repo: &Path, base: Option<&str>) -> Result<Vec<Value>> {
    let mut command = Command::new("git");
    command.arg("-C").arg(repo).args([
        "diff",
        "--cached",
        "--no-ext-diff",
        "--no-renames",
        "--name-status",
        "-z",
    ]);
    if let Some(base) = base {
        command.arg(base);
    }
    let out = command.arg("--").output()?;
    if !out.status.success() {
        bail!("No se pudo leer el diff staged");
    }
    let fields: Vec<_> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .collect();
    if fields.len() % 2 != 0 {
        bail!("Diff staged inválido");
    }
    fields
        .chunks_exact(2)
        .map(|f| Ok(json!({"status":std::str::from_utf8(f[0])?,"path":std::str::from_utf8(f[1])?})))
        .collect()
}
pub fn prepare_staged(repo: &Path, profile: Option<&str>, limit: usize) -> Result<Value> {
    let base = base_commit(repo)?;
    let index = Index::open(repo, profile)?;
    let changes = changes(repo, base.as_deref())?;
    let changed: BTreeSet<&str> = changes
        .iter()
        .filter(|x| x["status"] != "D")
        .filter_map(|x| x["path"].as_str())
        .collect();
    let changed_declarations = super::staged_changes::changed_declarations(
        repo,
        &index.records,
        &changes,
        limit,
        base.as_deref(),
    )?;
    let rules = rules(profile)?;
    let mut units = Vec::new();
    let modules: BTreeSet<_> = index
        .records
        .iter()
        .filter(|r| changed.contains(r.path.as_str()))
        .map(|r| r.module.clone())
        .collect();
    for module in modules {
        let (_, mut result) = build_units(
            &index.records,
            &rules,
            &index.modules,
            &Progress::default(),
            Some(&module),
            100,
            0,
            &None,
        )?;
        let mut unit = result.remove(0);
        let fields = ["signals", "similar_candidates", "same_name_candidates"];
        let max_total = [
            "signals_total",
            "similar_candidates_total",
            "same_name_candidates_total",
        ]
        .iter()
        .filter_map(|key| unit[*key].as_u64())
        .max()
        .unwrap_or(0) as usize;
        let mut offset = 100;
        while offset < max_total {
            let (_, mut page) = build_units(
                &index.records,
                &rules,
                &index.modules,
                &Progress::default(),
                Some(&module),
                100,
                offset,
                &None,
            )?;
            let page = page.remove(0);
            for field in fields {
                if let (Some(destination), Some(source)) =
                    (unit[field].as_array_mut(), page[field].as_array())
                {
                    destination.extend(source.iter().cloned());
                }
            }
            offset += 100;
        }
        for field in fields {
            let mut filtered_total = 0;
            if let Some(items) = unit[field].as_array_mut() {
                for (position, item) in items.iter_mut().enumerate() {
                    item["candidate_index"] = json!(position);
                }
                items.retain(|item| {
                    item["path"].as_str().is_some_and(|p| changed.contains(p))
                        || item["other_path"]
                            .as_str()
                            .is_some_and(|p| changed.contains(p))
                });
                for item in items.iter_mut() {
                    item["change_relation"] = json!(super::staged_changes::candidate_relation(
                        item,
                        &index.records,
                        &changed_declarations
                    ));
                }
                items.sort_by_key(|item| match item["change_relation"].as_str() {
                    Some("declaracion_o_linea_modificada") => 0,
                    Some("desconocido") => 1,
                    _ => 2,
                });
                filtered_total = items.len();
                items.truncate(limit.min(100));
            }
            unit[format!("{field}_changed_total")] = json!(filtered_total);
        }
        units.push(unit);
    }
    let mut command = Command::new("git");
    command.arg("-C").arg(repo).args([
        "diff",
        "--cached",
        "--no-ext-diff",
        "--no-renames",
        "--unified=3",
    ]);
    if let Some(base) = base.as_deref() {
        command.arg(base);
    }
    let output = command
        .args(["--", "*.kt", "*.kts", "libs.versions.toml"])
        .output()?;
    if !output.status.success() {
        bail!("No se pudo leer el diff staged");
    }
    let diff = std::str::from_utf8(&output.stdout).context("Diff no UTF-8")?;
    let diff_truncated = diff.chars().count() > 32000;
    let diff: String = diff.chars().take(32000).collect();
    index.recheck(repo)?;
    if base_commit(repo)? != base {
        bail!("El commit base cambió durante la consulta");
    }
    Ok(
        json!({"version":1,"scope":"git_index_blobs","snapshot":index.snapshot,"source_index":index.source.identity().revision,"base_commit":base,"profile":profile,"changes":changes,"changed_declarations":changed_declarations,"diff":diff,"diff_truncated":diff_truncated,"units":units,"limitations":["Las listas filtradas se limitan mediante --limit; pueden omitirse coincidencias adicionales.","La selección se limita a archivos modificados, no a líneas cambiadas.","Señales y similitudes son candidatas, no hallazgos.","La captura rechaza conflictos, submódulos y enlaces simbólicos."]}),
    )
}
pub fn staged_context(
    repo: &Path,
    module: &str,
    kind: &str,
    position: usize,
    expected: &str,
    profile: Option<&str>,
) -> Result<Value> {
    let index = Index::open(repo, profile)?;
    if index.snapshot != expected {
        bail!("La captura staged no coincide");
    }
    let result = super::candidate_context::context_from_records(
        &index.records,
        profile,
        module,
        kind,
        position,
        expected,
        "git_index_blobs",
        &|path| Ok(index.source.read(Path::new(path))?),
    )?;
    index.recheck(repo)?;
    Ok(result)
}
