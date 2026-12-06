//! Bounded source context for one candidate in the current local audit snapshot.
use super::*;
use serde_json::{json, Value};

const BEFORE: usize = 4;
const AFTER: usize = 15;
const LINE_CHARS: usize = 200;
const TOTAL_CHARS: usize = 2400;

pub fn candidate_context(
    repo: &Path,
    module: &str,
    kind: &str,
    index: usize,
    expected: &str,
    cache_dir: Option<&Path>,
) -> Result<Value> {
    let cache = super::decision_input::current_cache_at(repo, cache_dir)?;
    if snapshot(&cache.records, cache.profile.as_deref())? != expected {
        bail!("La captura no coincide; ejecuta audit de nuevo");
    }
    let context = context_from_records(
        &cache.records,
        cache.profile.as_deref(),
        module,
        kind,
        index,
        expected,
        "working_tree_git_tracked_and_untracked_nonignored",
        &|path| {
            let full = fs::canonicalize(repo.join(path))?;
            if !full.starts_with(repo) {
                bail!("Archivo del candidato fuera del proyecto");
            }
            Ok(fs::read(full)?)
        },
    )?;
    super::decision_input::validate_index_snapshot_at(repo, expected, cache_dir)?;
    Ok(context)
}

pub(super) fn context_from_records(
    records: &[Record],
    profile: Option<&str>,
    module: &str,
    kind: &str,
    index: usize,
    expected: &str,
    scope: &str,
    read: &impl Fn(&str) -> Result<Vec<u8>>,
) -> Result<Value> {
    let field = match kind {
        "signal" => "signals",
        "similar" => "similar_candidates",
        "same-name" => "same_name_candidates",
        _ => bail!("Tipo de candidato desconocido"),
    };
    let modules: BTreeSet<String> = records.iter().map(|record| record.module.clone()).collect();
    let rules: Vec<Value> = match profile {
        Some("jukskani") => {
            serde_json::from_str(include_str!("../../../../profiles/jukskani/rules.json"))?
        }
        None => vec![],
        Some(_) => bail!("Perfil de caché desconocido"),
    };
    let (_, units) = build_units(
        &records,
        &rules,
        &modules,
        &Progress::default(),
        Some(module),
        1,
        index,
        &None,
    )?;
    let candidate = units[0][field]
        .as_array()
        .and_then(|items| items.first())
        .context("No existe un candidato en ese índice")?;
    let mut locations = vec![location(&records, candidate, "path", "line", read)?];
    if kind != "signal" {
        locations.push(location(
            &records,
            candidate,
            "other_path",
            "other_line",
            read,
        )?);
    }
    let applicable_rules: Vec<_> = rules
        .iter()
        .filter(|rule| {
            rule["when"].as_array().is_some_and(|patterns| {
                patterns
                    .iter()
                    .filter_map(|pattern| pattern.as_str())
                    .any(|pattern| {
                        locations
                            .iter()
                            .filter_map(|location| location["path"].as_str())
                            .any(|path| path.contains(pattern))
                    })
            })
        })
        .collect();
    let source_limit = if scope == "git_index_blobs" {
        "Se leen blobs del índice; el análisis rechaza conflictos, submódulos y enlaces simbólicos."
    } else {
        "La captura del árbol de trabajo no es atómica."
    };
    Ok(
        json!({"version":1,"snapshot":expected,"scope":scope,"profile":profile,"module":module,"kind":kind,"index":index,"candidate":candidate,"locations":locations,"rules":applicable_rules,"rule_selection":"coincidencia_de_rutas_del_candidato","limitations":[source_limit,"Los fragmentos son limitados y no prueban una infracción; consulta el archivo completo y las reglas relevantes.","Los usos son coincidencias sintácticas por nombre, no resuelven símbolos.","Las similitudes y señales son heurísticas; no se resuelven símbolos ni comportamiento."]}),
    )
}

fn location(
    records: &[Record],
    candidate: &Value,
    path_key: &str,
    line_key: &str,
    read: &impl Fn(&str) -> Result<Vec<u8>>,
) -> Result<Value> {
    let path = candidate[path_key].as_str().context("Candidato sin ruta")?;
    let line = candidate[line_key]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| *n > 0)
        .context("Candidato sin línea válida")?;
    let record = records
        .iter()
        .find(|record| record.path == path)
        .context("Archivo del candidato fuera del índice")?;
    let bytes = read(path)?;
    if hash(&bytes) != record.hash {
        bail!("Cambió el archivo del candidato; ejecuta audit de nuevo");
    }
    let text = std::str::from_utf8(&bytes)?;
    let all: Vec<&str> = text.lines().collect();
    if line > all.len() {
        bail!("La línea del candidato está fuera del archivo");
    }
    let start = line.saturating_sub(BEFORE + 1);
    let end = line.saturating_add(AFTER).min(all.len());
    let mut remaining = TOTAL_CHARS;
    let mut excerpt = Vec::new();
    let mut truncated = false;
    for (i, source) in all.iter().enumerate().take(end).skip(start) {
        if remaining == 0 {
            truncated = true;
            break;
        }
        let limit = LINE_CHARS.min(remaining);
        let part: String = source.chars().take(limit).collect();
        let chars = part.chars().count();
        let line_truncated = source.chars().nth(chars).is_some();
        remaining -= chars;
        truncated |= line_truncated;
        excerpt.push(json!({"line":i + 1,"text":part,"truncated":line_truncated}));
    }
    let declaration = record
        .declarations
        .iter()
        .find(|declaration| declaration.line == line)
        .map(
            |d| json!({"name":d.name,"kind":d.kind,"signature":d.header,"visibility":d.visibility,"multiplatform":d.multiplatform}),
        );
    let name = record
        .declarations
        .iter()
        .find(|d| d.line == line)
        .map(|d| d.name.as_str());
    let mut matches = Vec::new();
    let mut uses_total = 0;
    for record in records {
        for call in &record.calls {
            if Some(call.name.as_str()) == name {
                uses_total += 1;
                if matches.len() < 10 {
                    matches.push(json!({"path":record.path,"line":call.line}));
                }
            }
        }
    }
    Ok(
        json!({"path":path,"line":line,"module":record.module,"source_set":record.source_set,"package":record.package,"file_sha256":record.hash,"declaration":declaration,"usage_matches_total":if name.is_some() {Some(uses_total)} else {None},"usage_matches":matches.into_iter().take(10).collect::<Vec<_>>(),"usage_kind":"syntactic_name_match","excerpt":excerpt,"truncated":truncated || start > 0 || end < all.len()}),
    )
}
