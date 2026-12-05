use super::*;
pub fn gradle_graph(repo: &Path, offline: bool) -> Result<()> {
    let wrapper = repo.join("gradlew");
    if !wrapper.is_file() {
        bail!("No existe gradlew en la raíz del repositorio");
    }
    let script = std::env::temp_dir().join(format!(
        "heimdall-gradle-{}-{}.gradle",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::write(&script, include_str!("../gradle/graph.init.gradle"))?;
    let mut command = Command::new(wrapper);
    command
        .current_dir(repo)
        .arg("--no-daemon")
        .arg("--no-configuration-cache")
        .arg("--console=plain")
        .arg("--quiet")
        .arg("--init-script")
        .arg(&script);
    if offline {
        command.arg("--offline");
    }
    let output = command.arg("help").output();
    let _ = fs::remove_file(&script);
    let output = output.context("No se pudo iniciar el wrapper Gradle")?;
    if !output.status.success() {
        bail!("La configuración Gradle falló ({}). Ejecuta ./gradlew help para diagnosticar; Heimdall no publica la salida del build.",output.status);
    }
    let stdout = String::from_utf8(output.stdout).context("Gradle devolvió salida no UTF-8")?;
    let lines: Vec<_> = stdout
        .lines()
        .filter_map(|l| l.strip_prefix("HEIMDALL_GRAPH_V1:"))
        .collect();
    let mut matched = Vec::new();
    for line in lines {
        let value: serde_json::Value =
            serde_json::from_str(line).context("El grafo Gradle no es JSON válido")?;
        let is_root = value["modules"].as_array().is_some_and(|ms| {
            ms.iter().any(|m| {
                m["path"].as_str() == Some(":")
                    && m["directory"]
                        .as_str()
                        .and_then(|p| fs::canonicalize(p).ok())
                        .as_deref()
                        == Some(repo)
            })
        });
        if is_root {
            matched.push(value);
        }
    }
    if matched.len() != 1 {
        bail!(
            "Gradle no devolvió exactamente un grafo del build raíz; se recibieron {}",
            matched.len()
        );
    }
    let data = matched.remove(0);
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"source":"gradle_projects_evaluated","scope":"root_build_project_dependencies","graph":data,"limitations":["Configuraciones declaradas después de evaluar el build; no resuelve dependencias externas ni construye un grafo transitivo.","No incluye automáticamente proyectos de builds incluidos ni identifica la línea fuente de las dependencias.","El wrapper ejecuta código del build objetivo y puede acceder a red o modificar archivos."]})
        )?
    );
    Ok(())
}
