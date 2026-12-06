use anyhow::{bail, Context, Result};
use heimdall_core::{Snapshot, SnapshotIdentity};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
};

/// Captura de blobs de Git fijada a un objeto commit, sin aplicar filtros de checkout.
pub struct GitCommit {
    repo: PathBuf,
    identity: SnapshotIdentity,
    blobs: BTreeMap<String, String>,
}
impl GitCommit {
    /// Read selected Git blobs in one process, without applying checkout filters.
    pub fn read_each(
        &self,
        paths: &[String],
        mut consume: impl FnMut(&str, &[u8]) -> Result<()>,
    ) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        struct Process(Child);
        impl Drop for Process {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let mut child = Process(
            Command::new("git")
                .arg("-C")
                .arg(&self.repo)
                .args(["cat-file", "--batch"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?,
        );
        let mut input = child.0.stdin.take().context("Git sin entrada")?;
        let mut output = BufReader::new(child.0.stdout.take().context("Git sin salida")?);
        for path in paths {
            let oid = self
                .blobs
                .get(path)
                .with_context(|| format!("Blob ausente: {path}"))?;
            writeln!(input, "{oid}")?;
            input.flush()?;
            let mut header = String::new();
            output.read_line(&mut header)?;
            let mut parts = header.split_whitespace();
            let returned = parts.next().context("Cabecera Git vacía")?;
            let kind = parts.next().context("Tipo Git ausente")?;
            let size: usize = parts.next().context("Tamaño Git ausente")?.parse()?;
            if returned != oid || kind != "blob" || parts.next().is_some() {
                bail!("Respuesta Git incompatible con el blob solicitado");
            }
            let mut bytes = vec![0; size];
            output.read_exact(&mut bytes)?;
            let mut newline = [0];
            output.read_exact(&mut newline)?;
            if newline != [b'\n'] {
                bail!("Separador de blob Git inválido");
            }
            consume(path, &bytes)?;
        }
        drop(input);
        if !child.0.wait()?.success() {
            bail!("Falló la lectura de blobs Git");
        }
        Ok(())
    }
    pub fn open_index(repo: &Path) -> Result<Self> {
        let output = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["ls-files", "--stage", "-z"])
            .output()?;
        if !output.status.success() {
            bail!("No se pudo leer el índice Git");
        }
        let mut blobs = BTreeMap::new();
        for row in output.stdout.split(|b| *b == 0).filter(|b| !b.is_empty()) {
            let tab = row
                .iter()
                .position(|b| *b == b'\t')
                .context("Entrada de índice inválida")?;
            let meta = std::str::from_utf8(&row[..tab])?;
            let path = std::str::from_utf8(&row[tab + 1..])?;
            let mut fields = meta.split_whitespace();
            let mode = fields.next().context("Modo ausente")?;
            let oid = fields.next().context("Blob ausente")?;
            let stage = fields.next().context("Etapa ausente")?;
            if stage != "0" {
                bail!("El índice contiene conflictos sin resolver");
            }
            if mode == "120000" || mode == "160000" {
                bail!("La captura de staging aún no admite enlaces simbólicos ni submódulos");
            }
            if !Path::new(path)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
                || path.split('/').any(|p| p.eq_ignore_ascii_case(".git"))
            {
                bail!("Ruta Git no permitida");
            }
            blobs.insert(path.to_owned(), oid.to_owned());
        }
        let id = heimdall_core::content_hash(&serde_json::to_vec(&blobs)?);
        Ok(Self {
            repo: repo.into(),
            identity: SnapshotIdentity {
                source: "git_index".into(),
                revision: Some(format!("index:{id}")),
                content_hash: id,
            },
            blobs,
        })
    }
    pub fn open(repo: &Path, reference: &str) -> Result<Self> {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args([
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{reference}^{{commit}}"),
            ])
            .output()?;
        if !out.status.success() {
            bail!("No se pudo resolver el commit");
        }
        let oid = String::from_utf8(out.stdout)?.trim().to_owned();
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["ls-tree", "-rz", "--full-tree", &oid])
            .output()?;
        if !out.status.success() {
            bail!("No se pudo leer el árbol del commit");
        }
        let mut blobs = BTreeMap::new();
        for row in out.stdout.split(|b| *b == 0).filter(|b| !b.is_empty()) {
            let tab = row
                .iter()
                .position(|b| *b == b'\t')
                .context("Entrada Git inválida")?;
            let meta = std::str::from_utf8(&row[..tab])?;
            let path = std::str::from_utf8(&row[tab + 1..])?;
            let mut parts = meta.split_whitespace();
            let mode = parts.next().context("Modo Git ausente")?;
            let kind = parts.next().context("Tipo Git ausente")?;
            let object = parts.next().context("Objeto Git ausente")?;
            if kind == "commit" {
                bail!("El commit incluye submódulos; la captura completa aún no es compatible");
            }
            if kind != "blob" {
                continue;
            }
            if mode == "120000" {
                bail!("El commit incluye enlaces simbólicos; la captura completa aún no es compatible");
            }
            if !Path::new(path)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
                || path.split('/').any(|p| p.eq_ignore_ascii_case(".git"))
            {
                bail!("Ruta Git no permitida");
            }
            blobs.insert(path.into(), object.into());
        }
        Ok(Self {
            repo: repo.into(),
            identity: SnapshotIdentity {
                source: "git_commit".into(),
                revision: Some(oid.clone()),
                content_hash: oid,
            },
            blobs,
        })
    }
}
impl Snapshot for GitCommit {
    type Error = std::io::Error;
    fn identity(&self) -> &SnapshotIdentity {
        &self.identity
    }
    fn paths(&self) -> std::io::Result<Vec<String>> {
        Ok(self.blobs.keys().cloned().collect())
    }
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        let oid = self
            .blobs
            .get(&path.to_string_lossy().to_string())
            .ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "blob no encontrado")
            })?;
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.repo)
            .args(["cat-file", "blob", oid])
            .output()?;
        if !output.status.success() {
            return Err(std::io::Error::other("no se pudo leer el blob"));
        }
        Ok(output.stdout)
    }
}
pub fn audit_commit(
    repo: &Path,
    reference: &str,
    profile: Option<&str>,
    limit: usize,
    cache: Option<&Path>,
    module: Option<&str>,
    offset: usize,
    filter: &heimdall_core::ComponentFilter,
) -> Result<()> {
    let source = GitCommit::open(repo, reference)?;
    audit_source(source, profile, limit, cache, module, offset, filter)
}
pub fn audit_index(
    repo: &Path,
    profile: Option<&str>,
    limit: usize,
    cache: Option<&Path>,
    module: Option<&str>,
    offset: usize,
    filter: &heimdall_core::ComponentFilter,
) -> Result<()> {
    let source = GitCommit::open_index(repo)?;
    audit_source(source, profile, limit, cache, module, offset, filter)
}
fn audit_source(
    source: GitCommit,
    profile: Option<&str>,
    limit: usize,
    cache: Option<&Path>,
    module: Option<&str>,
    offset: usize,
    filter: &heimdall_core::ComponentFilter,
) -> Result<()> {
    let oid = source
        .identity()
        .revision
        .as_deref()
        .context("Commit sin identidad")?;
    let temp = tempfile::tempdir()?;
    let paths: Vec<_> = source
        .paths()?
        .into_iter()
        .filter(|path| {
            path.ends_with(".kt") || path.ends_with(".kts") || path.ends_with("libs.versions.toml")
        })
        .collect();
    source.read_each(&paths, |path, bytes| {
        let dest = temp.path().join(&path);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(dest, bytes)?;
        Ok(())
    })?;
    for args in [&["init", "-q"][..], &["add", "-f", "--all"][..]] {
        if !Command::new("git")
            .arg("-C")
            .arg(temp.path())
            .args(args)
            .status()?
            .success()
        {
            bail!("No se pudo preparar el inventario temporal");
        }
    }
    eprintln!("Auditoría de fuente fijada: {oid}");
    crate::audit::run(
        temp.path(),
        profile,
        limit,
        cache,
        module,
        offset,
        None,
        Some(oid),
        filter,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn git(repo: &Path, args: &[&str]) {
        assert!(Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .status()
            .unwrap()
            .success());
    }
    #[test]
    fn batched_blobs_preserve_bytes_and_duplicate_objects() {
        let temp = tempfile::tempdir().unwrap();
        git(temp.path(), &["init", "-q"]);
        let bytes = b"one\n\0two\n";
        fs::write(temp.path().join("A.kt"), bytes).unwrap();
        fs::write(temp.path().join("B.kt"), bytes).unwrap();
        git(temp.path(), &["add", "."]);
        let source = GitCommit::open_index(temp.path()).unwrap();
        let paths = vec!["A.kt".to_owned(), "B.kt".to_owned()];
        let mut seen = Vec::new();
        source
            .read_each(&paths, |path, content| {
                seen.push((path.to_owned(), content.to_vec()));
                Ok(())
            })
            .unwrap();
        assert_eq!(
            seen,
            vec![
                ("A.kt".to_owned(), bytes.to_vec()),
                ("B.kt".to_owned(), bytes.to_vec())
            ]
        );
        assert!(source
            .read_each(&["missing.kt".into()], |_, _| Ok(()))
            .is_err());
    }
    #[test]
    fn commit_reads_git_blob_instead_of_worktree_or_export_attributes() {
        let temp = tempfile::tempdir().unwrap();
        git(temp.path(), &["init", "-q"]);
        git(temp.path(), &["config", "user.name", "Fixture"]);
        git(
            temp.path(),
            &["config", "user.email", "fixture@example.invalid"],
        );
        fs::write(
            temp.path().join(".gitattributes"),
            "Example.kt export-ignore\n",
        )
        .unwrap();
        fs::write(temp.path().join("Example.kt"), "class Original\n").unwrap();
        git(temp.path(), &["add", "."]);
        git(temp.path(), &["commit", "-qm", "fixture"]);
        fs::write(temp.path().join("Example.kt"), "class Modified\n").unwrap();
        let snapshot = GitCommit::open(temp.path(), "HEAD").unwrap();
        assert!(snapshot.paths().unwrap().contains(&"Example.kt".to_owned()));
        assert_eq!(
            snapshot.read(Path::new("Example.kt")).unwrap(),
            b"class Original\n"
        );
    }
    #[test]
    fn staged_snapshot_uses_index_and_excludes_unstaged_edits() {
        let temp = tempfile::tempdir().unwrap();
        git(temp.path(), &["init", "-q"]);
        fs::write(temp.path().join("Example.kt"), "class Staged\n").unwrap();
        git(temp.path(), &["add", "Example.kt"]);
        fs::write(temp.path().join("Example.kt"), "class Unstaged\n").unwrap();
        let snap = GitCommit::open_index(temp.path()).unwrap();
        assert_eq!(
            snap.read(Path::new("Example.kt")).unwrap(),
            b"class Staged\n"
        );
    }
}
