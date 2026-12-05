use anyhow::{bail, Result};
use std::{fs, path::PathBuf};

pub(crate) fn package(audit: PathBuf, module: String) -> Result<()> {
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
    Ok(())
}
pub(crate) fn merge(result: Vec<PathBuf>) -> Result<()> {
    let mut reviews = Vec::new();
    for file in result {
        let review: heimdall_core::review::ReviewResult = serde_json::from_slice(&fs::read(file)?)?;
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
            .is_some_and(|r: &heimdall_core::review::ReviewResult| r.snapshot != review.snapshot)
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
    Ok(())
}
