use super::*;
use heimdall_core::decisions::{Candidate, Category, DecisionInput};

pub(super) fn current_cache(repo: &Path) -> Result<Cache> {
    current_cache_at(repo, None)
}
pub(super) fn current_cache_at(repo: &Path, cache_dir: Option<&Path>) -> Result<Cache> {
    let path = cache_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join("kmp-review-cache"))
        .join(format!(
            "{}.sqlite",
            hash(repo.to_string_lossy().as_bytes())
        ));
    let cache = load_cache(&path).context(
        "Ejecuta audit en el proyecto con la caché predeterminada antes de preparar candidatos",
    )?;
    if cache.version != VERSION || cache.repo != repo.to_string_lossy() {
        bail!("La caché no corresponde a esta versión o proyecto");
    }
    let output = Command::new("git")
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
    if !output.status.success() {
        bail!("No se pudo verificar el inventario Git");
    }
    let paths: BTreeSet<String> = output
        .stdout
        .split(|b| *b == 0)
        .filter(|b| !b.is_empty())
        .map(|b| std::str::from_utf8(b).map(str::to_owned))
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|p| p.ends_with(".kt") || p.ends_with(".kts") || p.ends_with("libs.versions.toml"))
        .collect();
    if paths != cache.records.iter().map(|r| r.path.clone()).collect() {
        bail!("Cambió el inventario; ejecuta audit de nuevo");
    }
    for record in &cache.records {
        let full = fs::canonicalize(repo.join(&record.path))?;
        if !full.starts_with(repo) {
            bail!("Archivo fuera del proyecto");
        }
        if hash(&fs::read(full)?) != record.hash {
            bail!("Cambió {}; ejecuta audit de nuevo", record.path);
        }
    }
    Ok(cache)
}
pub fn validate_index_snapshot(repo: &Path, expected: &str) -> Result<()> {
    validate_index_snapshot_at(repo, expected, None)
}
pub(super) fn validate_index_snapshot_at(
    repo: &Path,
    expected: &str,
    cache_dir: Option<&Path>,
) -> Result<()> {
    let cache = current_cache_at(repo, cache_dir)?;
    if snapshot(&cache.records, cache.profile.as_deref())? != expected {
        bail!("La captura del proyecto cambió; genera los candidatos de nuevo");
    }
    Ok(())
}
fn excerpt(repo: &Path, path: &str, line: usize) -> Result<String> {
    if !path.ends_with(".kt") || line == 0 {
        bail!("Solo se admiten ubicaciones Kotlin válidas");
    }
    let full = fs::canonicalize(repo.join(path))?;
    if !full.starts_with(repo) {
        bail!("Ruta fuera del proyecto");
    }
    let text = fs::read_to_string(full)?;
    let lines = text
        .lines()
        .skip(line - 1)
        .take(30)
        .collect::<Vec<_>>()
        .join("\n");
    if lines.is_empty() {
        bail!("Ubicación de candidato vacía");
    }
    Ok(lines.chars().take(800).collect())
}
/// Selecciona pares del índice local; no envía datos ni escribe el archivo de entrada.
pub fn prepare_candidates(repo: &Path, module: &str, limit: usize) -> Result<DecisionInput> {
    if !(1..=10).contains(&limit) {
        bail!("El límite debe estar entre 1 y 10");
    }
    let policy = super::decision_policy::Policy::load(repo)?;
    let cache = current_cache(repo)?;
    let id = snapshot(&cache.records, cache.profile.as_deref())?;
    let modules: BTreeSet<String> = cache.records.iter().map(|r| r.module.clone()).collect();
    let (_, units) = build_units(
        &cache.records,
        &[],
        &modules,
        &Progress::default(),
        Some(module),
        limit,
        0,
        &None,
    )?;
    let pairs = units[0]["similar_candidates"]
        .as_array()
        .context("No hay candidatos de similitud")?;
    if pairs.is_empty() {
        bail!("No se encontraron pares de similitud en el módulo");
    }
    let mut candidates = Vec::new();
    for (i, pair) in pairs.iter().enumerate() {
        let a = pair["path"].as_str().context("Ruta ausente")?;
        let b = pair["other_path"].as_str().context("Ruta ausente")?;
        let al = pair["line"].as_u64().context("Línea ausente")? as usize;
        let bl = pair["other_line"].as_u64().context("Línea ausente")? as usize;
        policy.check_file(repo, a)?;
        policy.check_file(repo, b)?;
        let context = format!(
            "Archivo A: {a}:{al}\n{}\n\nArchivo B: {b}:{bl}\n{}",
            excerpt(repo, a, al)?,
            excerpt(repo, b, bl)?
        );
        candidates.push(Candidate {
            id: format!("pair_{i}"),
            category: Category::Duplicate,
            context,
            source_paths: vec![a.into(), b.into()],
        });
    }
    Ok(DecisionInput {
        version: 1,
        project: repo.to_string_lossy().into_owned(),
        snapshot: id,
        source: Some("local_index".into()),
        candidates,
    })
}
