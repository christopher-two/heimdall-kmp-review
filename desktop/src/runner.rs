use serde_json::Value;
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

pub fn audit(
    project: &Path,
    offset: usize,
    kind: Option<&str>,
    query: &str,
) -> Result<Value, String> {
    let binary = env::var_os("HEIMDALL_CLI")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/debug/kmp-review")
        });
    let mut command = Command::new(&binary);
    command.arg("--repo").arg(project).args([
        "audit",
        "--limit",
        "100",
        "--offset",
        &offset.to_string(),
    ]);
    if let Some(kind) = kind {
        command.args(["--component-kind", kind]);
    }
    if !query.is_empty() {
        command.args(["--component-query", query]);
    }
    let result=command.output().map_err(|e| format!("No se pudo iniciar Heimdall ({}): {e}. Compila la CLI con cargo build -p kmp-review o configura HEIMDALL_CLI.",binary.display()))?;
    if !result.status.success() {
        return Err(format!(
            "La auditoría terminó con error: {}",
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    let report: Value = serde_json::from_slice(&result.stdout)
        .map_err(|_| "La auditoría devolvió JSON inválido".to_owned())?;
    if report["snapshot_status"] != "estable_no_atomico" {
        return Err(
            "La auditoría está incompleta o cambió durante la lectura. Vuelve a intentarlo.".into(),
        );
    }
    Ok(report)
}
