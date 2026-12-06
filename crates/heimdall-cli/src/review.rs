use anyhow::{bail, Result};
use std::collections::{BTreeMap, BTreeSet};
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
            &serde_json::json!({"version":1,"snapshot":snapshot,"module":module,"source":{"scope":report["scope"],"source_commit":report["source_commit"],"profile":report["profile"]},"context_coverage":crate::review_context::coverage(unit),"unit":unit,"limitations":report["limitations"],"instruction":"Las señales son candidatas; consulta las páginas faltantes, verifica evidencia y declara la cobertura."})
        )?
    );
    Ok(())
}
pub(crate) fn merge(result: Vec<PathBuf>, packages: Vec<PathBuf>) -> Result<()> {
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
    let coverage = if packages.is_empty() {
        None
    } else {
        Some(coverage_from_packages(&packages, &reviews)?)
    };
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"version":1,"snapshot":reviews[0].snapshot,"reviews":reviews,"coverage":coverage,"notice":"Los resultados se conservan por revisor; la cobertura y los hallazgos son declarados y no están verificados automáticamente."})
        )?
    );
    Ok(())
}

fn coverage_from_packages(
    packages: &[PathBuf],
    reviews: &[heimdall_core::review::ReviewResult],
) -> Result<Vec<serde_json::Value>> {
    let mut inventories: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in packages {
        let package: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
        if package["version"] != 1 || package["snapshot"].as_str() != Some(&reviews[0].snapshot) {
            bail!("Paquete con versión o snapshot incompatible");
        }
        let module = package["module"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Paquete sin módulo"))?;
        if package["unit"]["module"].as_str() != Some(module) {
            bail!("El módulo del paquete no coincide con su unidad");
        }
        let files = package["unit"]["files"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("Paquete sin inventario detallado"))?;
        let mut inventory = BTreeSet::new();
        for file in files {
            let path = file
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Ruta inválida en el paquete"))?;
            if !inventory.insert(path.to_string()) {
                bail!("Ruta duplicada en el inventario del paquete");
            }
        }
        if let Some(count) = package["unit"]["file_count"].as_u64() {
            if count != inventory.len() as u64 {
                bail!("Inventario incompleto en el paquete");
            }
        }
        if inventories.insert(module.to_string(), inventory).is_some() {
            bail!("Paquetes duplicados para el módulo {module}");
        }
    }
    let mut reviewed: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for review in reviews {
        let inventory = inventories
            .get(&review.module)
            .ok_or_else(|| anyhow::anyhow!("Falta el paquete del módulo {}", review.module))?;
        for file in &review.reviewed_files {
            if !inventory.contains(file) {
                bail!(
                    "Archivo declarado fuera del paquete del módulo {}: {}",
                    review.module,
                    file
                );
            }
            reviewed.entry(&review.module).or_default().insert(file);
        }
        for finding in &review.findings {
            if !inventory.contains(&finding.path) {
                bail!(
                    "Hallazgo fuera del paquete del módulo {}: {}",
                    review.module,
                    finding.path
                );
            }
        }
    }
    Ok(inventories.iter().map(|(module, inventory)| {
        let done = reviewed.get(module.as_str());
        let remaining: Vec<&str> = inventory.iter().map(String::as_str).filter(|file| !done.is_some_and(|set| set.contains(file))).collect();
        serde_json::json!({"module":module,"files_total":inventory.len(),"reviewed_files_declared":inventory.len()-remaining.len(),"remaining_files":remaining,"status":if remaining.is_empty() {"completo_declarado"} else if remaining.len()==inventory.len() {"pendiente"} else {"parcial_declarado"}})
    }).collect())
}
