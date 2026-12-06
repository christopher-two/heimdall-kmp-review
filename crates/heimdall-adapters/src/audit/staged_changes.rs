//! Map added or modified staged lines to syntax-tree declaration ranges.
use super::*;
use serde_json::{json, Value};

pub(super) fn changed_declarations(
    repo: &Path,
    records: &[Record],
    changes: &[Value],
    limit: usize,
) -> Result<Value> {
    let hunk = Regex::new(r"(?m)^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@")?;
    let mut declarations = Vec::new();
    let mut coverage = Vec::new();
    for change in changes {
        let path = change["path"].as_str().context("Cambio sin ruta")?;
        if !path.ends_with(".kt") || change["status"] == "D" {
            continue;
        }
        let Some(record) = records.iter().find(|record| record.path == path) else {
            continue;
        };
        let pathspec = format!(":(literal){path}");
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args([
                "diff",
                "--cached",
                "--no-ext-diff",
                "--no-textconv",
                "--no-renames",
                "--unified=0",
                "--",
                &pathspec,
            ])
            .output()?;
        if !out.status.success() {
            bail!("No se pudo analizar el diff staged de {path}");
        }
        let diff = std::str::from_utf8(&out.stdout).context("Diff no UTF-8")?;
        let mut ranges = Vec::new();
        let mut deletion_only = 0usize;
        for capture in hunk.captures_iter(diff) {
            let start: usize = capture[1].parse()?;
            let count: usize = capture.get(2).map_or(Ok(1), |n| n.as_str().parse())?;
            if count == 0 {
                deletion_only += 1;
            } else {
                ranges.push((start, start.saturating_add(count - 1)));
            }
        }
        for declaration in &record.declarations {
            let overlapping: Vec<_> = ranges
                .iter()
                .filter(|(start, end)| *start <= declaration.end_line && *end >= declaration.line)
                .map(|(start, end)| json!({"start":start,"end":end}))
                .collect();
            if !overlapping.is_empty() {
                declarations.push(json!({"path":path,"module":record.module,"name":declaration.name,"kind":declaration.kind,"line":declaration.line,"end_line":declaration.end_line,"changed_ranges":overlapping,"classification":"interseccion_sintactica"}));
            }
        }
        coverage.push(json!({"path":path,"added_or_modified_ranges":ranges.iter().map(|(start,end)| json!({"start":start,"end":end})).collect::<Vec<_>>(),"deletion_only_hunks":deletion_only,"hunks_detected":ranges.len()+deletion_only,"parser_incomplete":record.signals.iter().any(|s| s.kind == "parser_sintaxis_incompleta" || s.kind == "parser_sin_resultado" || s.kind == "parser_no_disponible")}));
    }
    let total = declarations.len();
    declarations.truncate(limit.min(100));
    Ok(
        json!({"total":total,"items":declarations,"truncated":declarations.len()<total,"file_coverage":coverage,"limitations":["Solo líneas añadidas o modificadas del lado staged; borrados puros se informan pero no se asignan a declaraciones.","La intersección es sintáctica y puede incluir declaraciones anidadas; no demuestra impacto semántico.","Cambios fuera de declaraciones y archivos eliminados requieren revisión del diff."]}),
    )
}
