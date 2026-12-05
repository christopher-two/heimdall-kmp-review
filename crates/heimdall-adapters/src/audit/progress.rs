use super::*;
pub fn mark(
    repo: &Path,
    module: &str,
    expected: &str,
    reviewer: &str,
    files: &[String],
    cache_dir: Option<&Path>,
) -> Result<()> {
    if reviewer.trim().is_empty() {
        bail!("Se requiere un revisor");
    }
    let base = cache_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join("kmp-review-cache"));
    let cache_path = base.join(format!(
        "{}.sqlite",
        hash(repo.to_string_lossy().as_bytes())
    ));
    let cache = load_cache(&cache_path).context("Ejecuta audit primero")?;
    if cache.version != VERSION
        || cache.repo != repo.to_string_lossy()
        || snapshot(&cache.records, cache.profile.as_deref())? != expected
    {
        bail!("Snapshot no coincide con la caché; ejecuta audit de nuevo");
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
        bail!("No se pudo comprobar inventario Git");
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
        bail!("Inventario cambió; ejecuta audit otra vez");
    }
    for r in &cache.records {
        if hash(&fs::read(repo.join(&r.path))?) != r.hash {
            bail!("Archivo cambió: {}; ejecuta audit otra vez", r.path);
        }
    }
    let allowed: BTreeSet<_> = cache
        .records
        .iter()
        .filter(|r| r.module == module)
        .map(|r| r.path.clone())
        .collect();
    if allowed.is_empty() {
        bail!("Módulo no encontrado: {module}");
    }
    let supplied: BTreeSet<_> = files.iter().cloned().collect();
    if !supplied.is_subset(&allowed) {
        bail!("La lista incluye archivos ajenos al módulo");
    }
    let progress_path = cache_path.with_extension("progress.json");
    let mut progress: Progress = fs::read(&progress_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .filter(|p: &Progress| p.snapshot == expected)
        .unwrap_or(Progress {
            snapshot: expected.into(),
            modules: BTreeMap::new(),
        });
    progress.modules.insert(
        module.into(),
        Attestation {
            reviewer: reviewer.into(),
            files: supplied,
        },
    );
    let tmp = progress_path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec_pretty(&progress)?)?;
    fs::rename(tmp, progress_path)?;
    println!("Registro guardado para {module}; el avance es declarado por el revisor.");
    Ok(())
}
