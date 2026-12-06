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
) -> Result<Value> {
    let cache = super::decision_input::current_cache(repo)?;
    if snapshot(&cache.records, cache.profile.as_deref())? != expected {
        bail!("La captura no coincide; ejecuta audit de nuevo");
    }
    let field = match kind {
        "signal" => "signals",
        "similar" => "similar_candidates",
        "same-name" => "same_name_candidates",
        _ => bail!("Tipo de candidato desconocido"),
    };
    let modules: BTreeSet<String> = cache
        .records
        .iter()
        .map(|record| record.module.clone())
        .collect();
    let (_, units) = build_units(
        &cache.records,
        &[],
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
    let mut locations = vec![location(repo, &cache.records, candidate, "path", "line")?];
    if kind != "signal" {
        locations.push(location(
            repo,
            &cache.records,
            candidate,
            "other_path",
            "other_line",
        )?);
    }
    // Recheck inventory and all tracked content after the bounded reads. The working tree remains non-atomic.
    super::decision_input::validate_index_snapshot(repo, expected)?;
    Ok(
        json!({"version":1,"snapshot":expected,"scope":"working_tree_git_tracked_and_untracked_nonignored","profile":cache.profile,"module":module,"kind":kind,"index":index,"candidate":candidate,"locations":locations,"limitations":["La captura del árbol de trabajo no es atómica.","Los fragmentos son limitados y no prueban una infracción; consulta el archivo completo y las reglas relevantes.","Las similitudes y señales son heurísticas; no se resuelven símbolos ni comportamiento."]}),
    )
}

fn location(
    repo: &Path,
    records: &[Record],
    candidate: &Value,
    path_key: &str,
    line_key: &str,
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
    let full = fs::canonicalize(repo.join(path))?;
    if !full.starts_with(repo) {
        bail!("Archivo del candidato fuera del proyecto");
    }
    let bytes = fs::read(full)?;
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
            |d| json!({"name":d.name,"kind":d.kind,"signature":d.header,"visibility":d.visibility}),
        );
    Ok(
        json!({"path":path,"line":line,"module":record.module,"source_set":record.source_set,"file_sha256":record.hash,"declaration":declaration,"excerpt":excerpt,"truncated":truncated || start > 0 || end < all.len()}),
    )
}
