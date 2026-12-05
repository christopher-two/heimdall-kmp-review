use anyhow::{bail, Context, Result};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

pub fn audit_commit(
    repo: &Path,
    reference: &str,
    profile: Option<&str>,
    limit: usize,
    cache: Option<&Path>,
    module: Option<&str>,
    offset: usize,
) -> Result<()> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{reference}^{{commit}}"),
        ])
        .output()?;
    if !output.status.success() {
        bail!("No se pudo resolver la referencia de commit");
    }
    let oid = String::from_utf8(output.stdout)?.trim().to_owned();
    let archive = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["archive", "--format=tar", &oid])
        .output()?;
    if !archive.status.success() {
        bail!("No se pudo crear el archivo del commit");
    }
    let temp = tempfile::tempdir().context("No se pudo crear la captura temporal")?;
    let mut tar = Command::new("tar")
        .args(["-xf", "-", "-C"])
        .arg(temp.path())
        .stdin(Stdio::piped())
        .spawn()?;
    tar.stdin
        .take()
        .context("No se pudo abrir entrada de tar")?
        .write_all(&archive.stdout)?;
    if !tar.wait()?.success() {
        bail!("No se pudo extraer la captura");
    }
    for entry in walkdir::WalkDir::new(temp.path()) {
        let entry = entry?;
        if entry.file_type().is_symlink() {
            bail!("La captura contiene un enlace simbólico; no se admite en auditorías de commit");
        }
    }
    for args in [&["init", "-q"][..], &["add", "-f", "--all"][..]] {
        if !Command::new("git")
            .arg("-C")
            .arg(temp.path())
            .args(args)
            .status()?
            .success()
        {
            bail!("No se pudo preparar el inventario de la captura");
        }
    }
    eprintln!("Auditoría del commit fijado: {oid}; captura temporal de git archive");
    crate::audit::run(
        temp.path(),
        profile,
        limit,
        cache,
        module,
        offset,
        None,
        Some(&oid),
    )
}
