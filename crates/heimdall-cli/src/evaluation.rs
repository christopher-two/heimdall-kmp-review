use anyhow::{bail, Result};
use heimdall_core::evaluation::{calculate, Case};
use std::{collections::BTreeSet, fs, path::Path};

pub(crate) fn run(path: &Path) -> Result<()> {
    let cases: Vec<Case> = serde_json::from_slice(&fs::read(path)?)?;
    if cases.is_empty() {
        bail!("La evaluación necesita al menos un caso");
    }
    let mut ids = BTreeSet::new();
    for c in &cases {
        if c.id.trim().is_empty() || !ids.insert(&c.id) {
            bail!("Cada caso debe tener un identificador único no vacío");
        }
    }
    let baseline = calculate(&cases, |c| c.baseline);
    let heimdall = calculate(&cases, |c| c.heimdall);
    let paired: Vec<_> = cases
        .iter()
        .filter(|c| c.baseline.is_some() && c.heimdall.is_some())
        .cloned()
        .collect();
    let paired_baseline = calculate(&paired, |c| c.baseline);
    let paired_heimdall = calculate(&paired, |c| c.heimdall);
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"version":1,"cases":cases.len(),"baseline":baseline,"heimdall":heimdall,"paired_cases":paired.len(),"paired_baseline":paired_baseline,"paired_heimdall":paired_heimdall,"notice":"Etiquetas y resultados declarados; recall_reviewed solo incluye casos evaluados. No mide tokens, tiempo ni una ejecución real de agentes."})
        )?
    );
    Ok(())
}
