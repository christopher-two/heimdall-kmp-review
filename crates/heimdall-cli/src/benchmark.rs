//! Offline container harness. Reviewers and reference labels remain separate.
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, path::Path, process::Command, time::Instant};

fn mount(path: &Path, target: &str) -> Result<String> {
    let path = fs::canonicalize(path)?;
    let source = path.to_str().context("Ruta no UTF-8")?;
    if source.contains(',') {
        bail!("Las rutas del benchmark no admiten comas");
    }
    Ok(format!("type=bind,src={source},dst={target},readonly"))
}
fn copy_dir(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        if entry.file_name() == ".git" {
            bail!("El proyecto del corpus no debe contener metadatos Git previos");
        }
        let ty = entry.file_type()?;
        if ty.is_symlink() {
            bail!("El corpus no admite enlaces simbólicos");
        }
        let target = destination.join(entry.file_name());
        if ty.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), target)?;
        } else {
            bail!("El corpus solo admite archivos y directorios");
        }
    }
    Ok(())
}
fn command_ok(program: &str, args: &[&str]) -> Result<()> {
    let out = Command::new(program).args(args).output()?;
    if !out.status.success() {
        bail!(
            "{} falló: {}",
            program,
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(())
}
fn prepare_project(source: &Path, destination: &Path) -> Result<String> {
    copy_dir(source, destination)?;
    let project_str = destination.to_str().context("Ruta no UTF-8")?;
    command_ok("git", &["-C", project_str, "init", "-q"])?;
    command_ok("git", &["-C", project_str, "add", "-f", "--all"])?;
    let tree = Command::new("git")
        .args(["-C", project_str, "write-tree"])
        .output()?;
    if !tree.status.success() {
        bail!("No se pudo identificar el corpus");
    }
    Ok(String::from_utf8(tree.stdout)?.trim().to_owned())
}
fn detector_audit(
    project: &Path,
    heimdall: &Path,
    image: &str,
    module: Option<&str>,
    memory: &str,
) -> Result<Value> {
    let mut command = Command::new("docker");
    command
        .args([
            "run",
            "--rm",
            "--network",
            "none",
            "--read-only",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--memory",
            memory,
            "--cpus",
            "1",
            "--pids-limit",
            "128",
            "--tmpfs",
            "/tmp:rw,nosuid,nodev,size=256m",
            "--env",
            "GIT_CONFIG_COUNT=1",
            "--env",
            "GIT_CONFIG_KEY_0=safe.directory",
            "--env",
            "GIT_CONFIG_VALUE_0=/work",
            "--mount",
        ])
        .arg(mount(project, "/work")?)
        .arg("--mount")
        .arg(mount(heimdall, "/opt/heimdall")?)
        .args([
            "--entrypoint",
            "/opt/heimdall",
            image,
            "--repo",
            "/work",
            "audit",
            "--limit",
            "100",
        ]);
    if let Some(module) = module {
        command.args(["--module", module]);
    }
    let output = command.output()?;
    if !output.status.success() {
        bail!(
            "Falló el análisis del detector: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}
fn detector(project: &Path, heimdall: &Path, image: &str, memory: &str) -> Result<Value> {
    let report = detector_audit(project, heimdall, image, None, memory)?;
    let mut details = Vec::new();
    for unit in report["units"]
        .as_array()
        .context("Auditoría sin unidades")?
    {
        let module = unit["module"].as_str().context("Unidad sin módulo")?;
        let detail = detector_audit(project, heimdall, image, Some(module), memory)?;
        if detail["snapshot_sha256"] != report["snapshot_sha256"] {
            bail!("Las capturas del detector no coinciden");
        }
        details.push(detail["units"][0].clone());
    }
    Ok(
        json!({"snapshot":report["snapshot_sha256"],"coverage":report["coverage"],"units":details,"notice":"Candidatos y señales por módulo, hasta 100 por lista; requieren comparación independiente con las referencias."}),
    )
}
fn exercise(
    dataset: &Path,
    reviewer: &Path,
    heimdall: &Path,
    image: &str,
    enabled: bool,
    expected: &BTreeSet<String>,
    memory: &str,
) -> Result<Value> {
    let temp = tempfile::tempdir()?;
    let project = temp.path().join("project");
    let tree = prepare_project(&dataset.join("project"), &project)?;
    let tasks = temp.path().join("tasks.json");
    fs::copy(dataset.join("tasks.json"), &tasks)?;
    let mut cmd = Command::new("docker");
    cmd.args([
        "run",
        "--rm",
        "--network",
        "none",
        "--read-only",
        "--cap-drop",
        "ALL",
        "--security-opt",
        "no-new-privileges",
        "--memory",
        memory,
        "--cpus",
        "1",
        "--pids-limit",
        "128",
        "--tmpfs",
        "/tmp:rw,nosuid,nodev,size=256m",
        "--env",
        "GIT_CONFIG_COUNT=1",
        "--env",
        "GIT_CONFIG_KEY_0=safe.directory",
        "--env",
        "GIT_CONFIG_VALUE_0=/work",
        "--mount",
    ]);
    cmd.arg(mount(&project, "/work")?)
        .arg("--mount")
        .arg(mount(&tasks, "/tasks.json")?)
        .arg("--mount")
        .arg(mount(reviewer, "/reviewer")?);
    if enabled {
        cmd.arg("--mount")
            .arg(mount(heimdall, "/opt/heimdall")?)
            .args(["--env", "HEIMDALL_CLI=/opt/heimdall"]);
    }
    let start = Instant::now();
    let out = cmd
        .args([
            "--entrypoint",
            "/usr/bin/time",
            image,
            "-f",
            "HEIMDALL_MAX_RSS_KIB=%M",
            "/reviewer/review",
            "/work",
            "/tasks.json",
        ])
        .output()?;
    let elapsed_ms = start.elapsed().as_millis();
    if !out.status.success() {
        bail!(
            "Revisor {} falló: {}",
            if enabled { "heimdall" } else { "baseline" },
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let response: Value =
        serde_json::from_slice(&out.stdout).context("El revisor debe emitir JSON válido")?;
    let answers = response["answers"]
        .as_array()
        .context("Falta la lista answers")?;
    let mut seen = BTreeSet::new();
    for answer in answers {
        let id = answer["id"].as_str().context("Respuesta sin id")?;
        if !expected.contains(id)
            || !seen.insert(id.to_owned())
            || !(answer["answer"].is_boolean() || answer["answer"].is_null())
            || answer.get("answer").is_none()
        {
            bail!("Respuesta duplicada, desconocida o inválida");
        }
    }
    if &seen != expected {
        bail!("El revisor debe responder todos los casos, con null si están pendientes");
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let max_rss_kib = stderr.lines().rev().find_map(|line| {
        line.strip_prefix("HEIMDALL_MAX_RSS_KIB=")
            .and_then(|n| n.parse::<u64>().ok())
    });
    let detection = if enabled {
        Some(detector(&project, heimdall, image, memory)?)
    } else {
        None
    };
    Ok(
        json!({"answers":answers,"project_tree":tree,"detector":detection,"elapsed_ms_including_docker":elapsed_ms,"max_rss_kib_reported_by_time":max_rss_kib,"usage_reported_by_reviewer":response.get("usage"),"exit_status":out.status.code()}),
    )
}
pub(crate) fn run(
    dataset: &Path,
    reviewer: &Path,
    heimdall: &Path,
    image: &str,
    memory_mib: u32,
) -> Result<()> {
    let dataset = fs::canonicalize(dataset)?;
    let reviewer = fs::canonicalize(reviewer)?;
    let heimdall = fs::canonicalize(heimdall)?;
    if !reviewer.join("review").is_file() || !heimdall.is_file() {
        bail!("Se requieren reviewer-dir/review y un ejecutable Heimdall");
    }
    let task_bytes = fs::read(dataset.join("tasks.json"))?;
    let tasks: Vec<Value> = serde_json::from_slice(&task_bytes)?;
    let mut ids = BTreeSet::new();
    for task in &tasks {
        let id = task["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .context("Tarea sin id")?;
        if !task["question"].is_string()
            || task
                .as_object()
                .is_none_or(|o| o.keys().any(|k| k != "id" && k != "question"))
            || !ids.insert(id.to_owned())
        {
            bail!("Tarea duplicada o sin pregunta");
        }
    }
    if ids.is_empty() {
        bail!("El benchmark necesita tareas");
    }
    let memory = format!("{memory_mib}m");
    let baseline = exercise(&dataset, &reviewer, &heimdall, image, false, &ids, &memory)?;
    let assisted = exercise(&dataset, &reviewer, &heimdall, image, true, &ids, &memory)?;
    if baseline["project_tree"] != assisted["project_tree"] {
        bail!("Los corpus de las condiciones no coinciden");
    }
    let image_info = Command::new("docker")
        .args(["image", "inspect", "--format", "{{.Id}}", image])
        .output()?;
    if !image_info.status.success() {
        bail!("No se pudo identificar la imagen del benchmark");
    }
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"version":1,"baseline":baseline,"heimdall":assisted,"image":image,"image_id":String::from_utf8(image_info.stdout)?.trim(),"memory_limit_mib":memory_mib,"tasks_sha256":heimdall_core::content_hash(&task_bytes),"reviewer_sha256":heimdall_core::content_hash(&fs::read(reviewer.join("review"))?),"heimdall_sha256":heimdall_core::content_hash(&fs::read(heimdall)?),"limitations":["Red desactivada; el revisor debe incluir un modelo local o ser autónomo.","Solo se identifica el ejecutable del revisor; otros archivos de su paquete no están incluidos en esa huella.","La memoria máxima es informada por time para el proceso y puede no incluir todos los procesos descendientes.","Los resultados, tokens y costes comunicados por el revisor son declarados.","Las referencias no se montaron; este comando no calcula precisión."]})
        )?
    );
    Ok(())
}

pub(crate) fn prepare_evaluation(
    run: &Path,
    reference: &Path,
    dataset: Option<&Path>,
) -> Result<()> {
    let run: Value = serde_json::from_slice(&fs::read(run)?)?;
    if let Some(dataset) = dataset {
        let tasks = fs::read(dataset.join("tasks.json"))?;
        if run["tasks_sha256"].as_str() != Some(&heimdall_core::content_hash(&tasks)) {
            bail!("Las preguntas no coinciden con la ejecución");
        }
        let temp = tempfile::tempdir()?;
        let tree = prepare_project(&dataset.join("project"), &temp.path().join("project"))?;
        if run["baseline"]["project_tree"].as_str() != Some(&tree)
            || run["heimdall"]["project_tree"].as_str() != Some(&tree)
        {
            bail!("El proyecto del corpus no coincide con ambas condiciones");
        }
    } else {
        eprintln!("No se verificó el corpus: usa --dataset para contrastar preguntas y árbol Git.");
    }
    let refs: Vec<Value> = serde_json::from_slice(&fs::read(reference)?)?;
    let mut ids = BTreeSet::new();
    let mut cases = Vec::new();
    for reference in refs {
        let id = reference["id"].as_str().context("Referencia sin id")?;
        let expected = reference["expected"]
            .as_bool()
            .context("Referencia sin etiqueta")?;
        if !ids.insert(id.to_owned()) {
            bail!("Referencia duplicada");
        }
        let answer = |group: &str| -> Result<Value> {
            let entries = run[group]["answers"]
                .as_array()
                .context("Respuestas ausentes")?;
            let found: Vec<_> = entries.iter().filter(|entry| entry["id"] == id).collect();
            if found.len() != 1
                || !(found[0]["answer"].is_boolean() || found[0]["answer"].is_null())
                || found[0].get("answer").is_none()
            {
                bail!("Respuesta ausente o inválida para {id}");
            }
            Ok(found[0]["answer"].clone())
        };
        cases.push(json!({"id":id,"expected":expected,"baseline":answer("baseline")?,"heimdall":answer("heimdall")?}));
    }
    for group in ["baseline", "heimdall"] {
        let answers = run[group]["answers"]
            .as_array()
            .context("Respuestas ausentes")?;
        if answers.len() != cases.len()
            || answers
                .iter()
                .any(|a| a["id"].as_str().is_none_or(|id| !ids.contains(id)))
        {
            bail!("Las respuestas no coinciden con las referencias");
        }
    }
    if cases.is_empty() {
        bail!("No hay casos");
    }
    eprintln!("Las referencias son declaradas; verifica su validación independiente antes de interpretar las métricas.");
    println!("{}", serde_json::to_string_pretty(&cases)?);
    Ok(())
}

/// Export a review bundle without reference labels or prior results.
pub(crate) fn export_review(dataset: &Path, output: &Path) -> Result<()> {
    let dataset = fs::canonicalize(dataset)?;
    let project = fs::canonicalize(dataset.join("project"))?;
    let parent = fs::canonicalize(
        output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    if parent.starts_with(&project) {
        bail!("La salida no puede estar dentro del proyecto del corpus");
    }
    let output = parent.join(output.file_name().context("Ruta de salida inválida")?);
    let task_bytes = fs::read(dataset.join("tasks.json"))?;
    let tasks: Vec<Value> = serde_json::from_slice(&task_bytes)?;
    let mut ids = BTreeSet::new();
    let mut template = Vec::new();
    for task in &tasks {
        let id = task["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .context("Tarea sin id")?;
        if !task["question"].is_string()
            || task
                .as_object()
                .is_none_or(|o| o.keys().any(|key| key != "id" && key != "question"))
            || !ids.insert(id.to_owned())
        {
            bail!("Tarea inválida, duplicada o con campos adicionales");
        }
        template.push(json!({"id":id,"answer":null,"evidence":""}));
    }
    if ids.is_empty() {
        bail!("No hay tareas");
    }
    fs::create_dir(&output).context("La carpeta de salida debe ser nueva")?;
    copy_dir(&project, &output.join("project"))?;
    fs::write(output.join("tasks.json"), task_bytes)?;
    fs::write(
        output.join("review.json"),
        serde_json::to_vec_pretty(&template)?,
    )?;
    let path = output.join("project");
    let project_str = path.to_str().context("Ruta no UTF-8")?;
    command_ok("git", &["-C", project_str, "init", "-q"])?;
    command_ok("git", &["-C", project_str, "add", "-f", "--all"])?;
    fs::write(output.join("README.txt"), "Revise project y tasks.json sin consultar etiquetas o resultados previos. Para cada id, complete answer con true, false o null y aporte evidencia con rutas y líneas en review.json. Los archivos de project están añadidos al índice Git; compruébelo con git diff --cached --name-only. Entregue review.json al responsable de la evaluación; el resultado no valida automáticamente la independencia.\n")?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"output":output,"tasks":ids.len(),"notice":"Paquete sin etiquetas ni resultados; la independencia depende del proceso de entrega."})
        )?
    );
    Ok(())
}

/// Compare independent declarations without modifying or certifying the reference.
pub(crate) fn compare_review(reference: &Path, review: &Path) -> Result<()> {
    let reference: Vec<Value> = serde_json::from_slice(&fs::read(reference)?)?;
    let review: Vec<Value> = serde_json::from_slice(&fs::read(review)?)?;
    let mut lookup = std::collections::BTreeMap::new();
    for item in &review {
        let id = item["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .context("Revisión sin id")?;
        if item.get("answer").is_none()
            || !(item["answer"].is_boolean() || item["answer"].is_null())
            || !item["evidence"].is_string()
        {
            bail!("Respuesta o evidencia inválida: {id}");
        }
        if item["answer"].is_boolean() && item["evidence"].as_str().unwrap().trim().is_empty() {
            bail!("Falta evidencia para {id}");
        }
        if lookup.insert(id, item).is_some() {
            bail!("Id duplicado en revisión: {id}");
        }
    }
    let mut result = Vec::new();
    for item in &reference {
        let id = item["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .context("Referencia sin id")?;
        let expected = item["expected"]
            .as_bool()
            .context("Referencia sin etiqueta booleana")?;
        let other = lookup.remove(id).context("Falta respuesta para un caso")?;
        let answer = other["answer"].as_bool();
        result.push(json!({"id":id,"expected":expected,"answer":answer,"status":match answer { None => "pendiente", Some(a) if a == expected => "coincide", Some(_) => "desacuerdo" },"evidence":other["evidence"]}));
    }
    if !lookup.is_empty() || result.is_empty() {
        bail!("La revisión contiene ids adicionales o no hay referencias");
    }
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"version":1,"cases":result,"notice":"Declaraciones no certificadas; la independencia y evidencia requieren revisión humana. No se modifica la referencia."})
        )?
    );
    Ok(())
}
