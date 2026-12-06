//! Local, conservative checks for automatically extracted decision candidates.
use anyhow::{bail, Context, Result};
use heimdall_core::decisions::DecisionInput;
use regex::Regex;
use std::{
    fs,
    path::{Component, Path},
    sync::OnceLock,
};

pub(super) struct Policy {
    excluded: Vec<String>,
}

fn relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

impl Policy {
    fn is_excluded(&self, path: &str) -> bool {
        self.excluded.iter().any(|item| {
            path == item
                || path
                    .strip_prefix(item)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    pub(super) fn load(repo: &Path) -> Result<Self> {
        let path = repo.join(".heimdall/decisions-exclude");
        let text = match fs::read_to_string(&path) {
            Ok(text) => {
                if !fs::canonicalize(&path)?.starts_with(repo) {
                    bail!("La configuración de exclusiones está fuera del proyecto");
                }
                text
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && !path.is_symlink() => {
                String::new()
            }
            Err(error) => {
                return Err(error).context("No se pudo leer la configuración de exclusiones")
            }
        };
        let mut excluded = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let entry = line.trim();
            if entry.is_empty() || entry.starts_with('#') {
                continue;
            }
            let entry = entry.trim_end_matches('/');
            if !relative_path(entry) {
                bail!("Ruta de exclusión inválida en la línea {}", index + 1);
            }
            excluded.push(entry.to_owned());
        }
        Ok(Self { excluded })
    }

    pub(super) fn check_file(&self, repo: &Path, path: &str) -> Result<()> {
        if !relative_path(path) || !path.ends_with(".kt") {
            bail!("Ruta de candidato Kotlin inválida");
        }
        if self.is_excluded(path) {
            bail!("Archivo de candidato excluido por la configuración: {path}");
        }
        let full = fs::canonicalize(repo.join(path))
            .context("No se pudo resolver el archivo de candidato")?;
        if !full.starts_with(repo) {
            bail!("Archivo de candidato fuera del proyecto");
        }
        let resolved = full.strip_prefix(repo)?.to_str().context("Ruta no UTF-8")?;
        if self.is_excluded(resolved) {
            bail!("Archivo de candidato excluido por la configuración: {path}");
        }
        let text = fs::read_to_string(full).context("No se pudo leer el archivo de candidato")?;
        if contains_sensitive_pattern(&text) {
            bail!("Posible credencial detectada en el archivo de candidato: {path}");
        }
        Ok(())
    }
}

fn contains_sensitive_pattern(text: &str) -> bool {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS
        .get_or_init(|| {
            [
        r#"(?i)(?:api[_-]?key|secret|password|token)\s*(?::[^=\n]+)?=\s*[\"'][^\"'\n]{8,}[\"']"#,
        r"AIza[0-9A-Za-z_-]{20,}",
        r"-----BEGIN (?:[A-Z ]+ )?PRIVATE KEY-----",
        r"(?i)bearer\s+[A-Za-z0-9._~+/-]{16,}",
    ].iter().map(|pattern| Regex::new(pattern).expect("valid credential pattern")).collect()
        })
        .iter()
        .any(|pattern| pattern.is_match(text))
}

/// Rechecks current exclusions and source files before a local-index submission.
pub fn validate_candidate_policy(repo: &Path, input: &DecisionInput) -> Result<()> {
    let policy = Policy::load(repo)?;
    for candidate in &input.candidates {
        if contains_sensitive_pattern(&candidate.context) {
            bail!("Posible credencial detectada en el contexto del candidato");
        }
        if candidate.source_paths.len() != 2 {
            bail!("El candidato automático no tiene dos rutas de origen; vuelve a generarlo");
        }
        for path in &candidate.source_paths {
            policy.check_file(repo, path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_paths_by_component_and_rejects_invalid_configuration() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".heimdall")).unwrap();
        fs::create_dir_all(dir.path().join("private")).unwrap();
        fs::create_dir_all(dir.path().join("private2")).unwrap();
        fs::write(dir.path().join("private/A.kt"), "fun a() = 1").unwrap();
        fs::write(dir.path().join("private2/A.kt"), "fun a() = 1").unwrap();
        let config = dir.path().join(".heimdall/decisions-exclude");
        fs::write(&config, "# local\nprivate/\n").unwrap();
        let policy = Policy::load(dir.path()).unwrap();
        assert!(policy.check_file(dir.path(), "private/A.kt").is_err());
        assert!(policy.check_file(dir.path(), "private2/A.kt").is_ok());
        fs::write(config, "../outside\n").unwrap();
        assert!(Policy::load(dir.path()).is_err());
    }

    #[test]
    fn finds_credential_patterns_without_disclosing_values() {
        let dir = tempfile::tempdir().unwrap();
        let example = "val apiKey = \"synthetic-example-value\"";
        fs::write(dir.path().join("Example.kt"), example).unwrap();
        let error = Policy::load(dir.path())
            .unwrap()
            .check_file(dir.path(), "Example.kt")
            .unwrap_err()
            .to_string();
        assert!(!error.contains("synthetic-example-value"));
        assert!(contains_sensitive_pattern(example));
        assert!(contains_sensitive_pattern("-----BEGIN PRIVATE KEY-----"));
        assert!(!contains_sensitive_pattern("val token = getToken()"));
    }

    #[test]
    fn rechecks_exclusions_before_submission() {
        use heimdall_core::decisions::{Candidate, Category};
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("A.kt"), "fun a() = 1").unwrap();
        fs::write(dir.path().join("B.kt"), "fun b() = 1").unwrap();
        let input = DecisionInput {
            version: 1,
            project: dir.path().to_string_lossy().into_owned(),
            snapshot: "example".into(),
            source: Some("local_index".into()),
            candidates: vec![Candidate {
                id: "a".into(),
                category: Category::Duplicate,
                context: "fun a() = 1; fun b() = 1".into(),
                source_paths: vec!["A.kt".into(), "B.kt".into()],
            }],
        };
        assert!(validate_candidate_policy(dir.path(), &input).is_ok());
        fs::create_dir(dir.path().join(".heimdall")).unwrap();
        fs::write(dir.path().join(".heimdall/decisions-exclude"), "B.kt\n").unwrap();
        assert!(validate_candidate_policy(dir.path(), &input).is_err());
    }
}
