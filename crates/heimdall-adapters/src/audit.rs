use anyhow::{bail, Context, Result};
use heimdall_core::content_hash;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::Path,
    process::Command,
};

const VERSION: u32 = 7;
#[derive(Serialize, Deserialize, Clone)]
struct Declaration {
    line: usize,
    name: String,
    kind: String,
    signature: String,
    fingerprint: Vec<String>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Signal {
    line: usize,
    kind: String,
    evidence: String,
}
#[derive(Serialize, Deserialize, Clone)]
struct Record {
    path: String,
    hash: String,
    module: String,
    source_set: Option<String>,
    declarations: Vec<Declaration>,
    imports: Vec<String>,
    dependencies: Vec<String>,
    signals: Vec<Signal>,
}
#[derive(Serialize, Deserialize)]
struct Cache {
    version: u32,
    repo: String,
    profile: Option<String>,
    records: Vec<Record>,
}
#[derive(Serialize, Deserialize, Default)]
struct Progress {
    snapshot: String,
    modules: BTreeMap<String, Attestation>,
}
#[derive(Serialize, Deserialize)]
struct Attestation {
    reviewer: String,
    files: BTreeSet<String>,
}
fn snapshot(records: &[Record], profile: Option<&str>) -> Result<String> {
    let rules_hash = if profile == Some("jukskani") {
        Some(hash(include_bytes!(
            "../../../profiles/jukskani/rules.json"
        )))
    } else {
        None
    };
    Ok(hash(&serde_json::to_vec(&(
        VERSION,
        profile,
        rules_hash,
        records
            .iter()
            .map(|r| (&r.path, &r.hash))
            .collect::<Vec<_>>(),
    ))?))
}
fn load_cache(path: &Path) -> Result<Cache> {
    let conn = rusqlite::Connection::open(path)?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE IF NOT EXISTS records (path TEXT PRIMARY KEY, payload TEXT NOT NULL);")?;
    let version: String =
        conn.query_row("SELECT value FROM metadata WHERE key='version'", [], |r| {
            r.get(0)
        })?;
    let repo: String = conn.query_row("SELECT value FROM metadata WHERE key='repo'", [], |r| {
        r.get(0)
    })?;
    let mut query = conn.prepare("SELECT payload FROM records ORDER BY path")?;
    let rows = query.query_map([], |r| r.get::<_, String>(0))?;
    let mut records = Vec::new();
    for row in rows {
        records.push(serde_json::from_str(&row?)?);
    }
    let profile: Option<String> = conn
        .query_row("SELECT value FROM metadata WHERE key='profile'", [], |r| {
            r.get::<_, String>(0)
        })
        .ok()
        .filter(|v| !v.is_empty());
    Ok(Cache {
        version: version.parse()?,
        repo,
        profile,
        records,
    })
}
fn save_cache(path: &Path, cache: &Cache) -> Result<()> {
    let mut conn = rusqlite::Connection::open(path)?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE IF NOT EXISTS records (path TEXT PRIMARY KEY, payload TEXT NOT NULL);")?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT OR REPLACE INTO metadata VALUES ('version', ?1)",
        [cache.version.to_string()],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO metadata VALUES ('repo', ?1)",
        [&cache.repo],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO metadata VALUES ('profile', ?1)",
        [cache.profile.as_deref().unwrap_or("")],
    )?;
    tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS current_paths(path TEXT PRIMARY KEY); DELETE FROM current_paths;")?;
    for r in &cache.records {
        tx.execute("INSERT INTO current_paths VALUES (?1)", [&r.path])?;
        tx.execute("INSERT INTO records VALUES (?1, ?2) ON CONFLICT(path) DO UPDATE SET payload=excluded.payload WHERE records.payload != excluded.payload", rusqlite::params![r.path, serde_json::to_string(r)?])?;
    }
    tx.execute(
        "DELETE FROM records WHERE path NOT IN (SELECT path FROM current_paths)",
        [],
    )?;
    tx.commit()?;
    Ok(())
}
fn hash(bytes: &[u8]) -> String {
    content_hash(bytes)
}
fn collect_declarations(node: tree_sitter::Node<'_>, bytes: &[u8], out: &mut Vec<Declaration>) {
    let kind = match node.kind() {
        "class_declaration" => Some("class"),
        "object_declaration" => Some("object"),
        "function_declaration" => Some("fun"),
        "type_alias" => Some("typealias"),
        _ => None,
    };
    if let Some(kind) = kind {
        let mut cursor = node.walk();
        if let Some(name) = node
            .named_children(&mut cursor)
            .find(|n| matches!(n.kind(), "type_identifier" | "simple_identifier"))
        {
            let signature = node
                .utf8_text(bytes)
                .unwrap_or("")
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .chars()
                .take(220)
                .collect();
            out.push(Declaration {
                line: node.start_position().row + 1,
                kind: kind.into(),
                name: name.utf8_text(bytes).unwrap_or("").to_owned(),
                signature,
                fingerprint: Vec::new(),
            });
        };
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_declarations(child, bytes, out);
    }
}
fn parse(
    path: &str,
    bytes: &[u8],
    modules: &BTreeSet<String>,
    _decl: &Regex,
    dep: &Regex,
    accessor: &Regex,
) -> Record {
    let text = String::from_utf8_lossy(bytes);
    let module = modules
        .iter()
        .filter(|m| m.is_empty() || path.starts_with(&format!("{m}/")))
        .max_by_key(|m| m.len())
        .cloned()
        .unwrap_or_else(|| "(sin módulo Gradle)".into());
    let source_set = path
        .split('/')
        .find(|p| p.ends_with("Main") || p.ends_with("Test"))
        .map(str::to_owned);
    let mut declarations = Vec::new();
    let mut imports = Vec::new();
    let mut dependencies = Vec::new();
    let mut signals = Vec::new();
    if path.ends_with(".kt") || path.ends_with(".kts") {
        let mut parser = tree_sitter::Parser::new();
        if parser
            .set_language(&tree_sitter_kt::LANGUAGE.into())
            .is_err()
        {
            signals.push(Signal {
                line: 1,
                kind: "parser_no_disponible".into(),
                evidence: "No se pudo cargar la gramática Kotlin".into(),
            });
        } else if let Some(tree) = parser.parse(bytes, None) {
            if path.ends_with(".kt") {
                collect_declarations(tree.root_node(), bytes, &mut declarations);
            }
            if tree.root_node().has_error() {
                signals.push(Signal{line:1,kind:"parser_sintaxis_incompleta".into(),evidence:"El parser no pudo interpretar todo el archivo; no implica que Kotlin sea inválido".into()});
            }
        } else {
            signals.push(Signal {
                line: 1,
                kind: "parser_sin_resultado".into(),
                evidence: "El parser no produjo un árbol".into(),
            });
        }
    }
    for (n, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("//") || t.starts_with('*') {
            continue;
        }
        if path.ends_with(".kt") {
            if t.starts_with("import ") {
                imports.push(t.chars().take(240).collect());
                if path.contains("/domain/")
                    && ["io.supabase", "androidx.room", "androidx.compose", ".data."]
                        .iter()
                        .any(|x| t.contains(x))
                {
                    signals.push(Signal {
                        line: n + 1,
                        kind: "domain_import_candidato".into(),
                        evidence: t.chars().take(240).collect(),
                    });
                }
            }
            if path.contains("/domain/")
                && !signals
                    .iter()
                    .any(|s: &Signal| s.kind == "domain_serializacion_candidato")
                && (t.contains("@SerialName(") || t.contains("@SerialName ("))
            {
                signals.push(Signal {
                    line: n + 1,
                    kind: "domain_serializacion_candidato".into(),
                    evidence: t.chars().take(240).collect(),
                });
            }
        }
        if path.ends_with(".kts") {
            if path.ends_with("settings.gradle.kts") {
                let include =
                    Regex::new(r#"includeBuild\s*\(\s*["']([^"']+)["']"#).expect("regex válida");
                for c in include.captures_iter(t) {
                    dependencies.push(format!("{}:included_build:{}", n + 1, &c[1]));
                }
            }
            for c in dep.captures_iter(t) {
                dependencies.push(format!("{}:{}:{}", n + 1, "literal", &c[1]));
            }
            for c in accessor.captures_iter(t) {
                dependencies.push(format!("{}:{}:{}", n + 1, "accessor", &c[1]));
            }
        }
    }
    // Fingerprints are lexical candidates, not Kotlin symbol resolution.
    let lines: Vec<_> = text.lines().collect();
    for i in 0..declarations.len() {
        if declarations[i].kind != "fun" {
            continue;
        }
        let start = declarations[i].line.saturating_sub(1);
        let end = declarations
            .get(i + 1)
            .map(|d| d.line.saturating_sub(1))
            .unwrap_or(lines.len())
            .min(start + 100);
        let mut features = BTreeSet::new();
        for line in &lines[start.saturating_add(1).min(end)..end] {
            let normalized = line.trim();
            if normalized.len() >= 18
                && !normalized.starts_with("//")
                && !normalized.starts_with('*')
            {
                features.insert(hash(normalized.as_bytes()));
            }
        }
        declarations[i].fingerprint = features.into_iter().collect();
    }
    if path.contains("/domain/") {
        let usecases: Vec<_> = declarations
            .iter()
            .filter(|d| d.kind == "class" && d.name.ends_with("UseCase"))
            .collect();
        if usecases.len() > 1 {
            signals.push(Signal {
                line: usecases[1].line,
                kind: "varios_usecases_candidato".into(),
                evidence: usecases
                    .iter()
                    .map(|x| x.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            });
        }
    }
    Record {
        path: path.into(),
        hash: hash(bytes),
        module,
        source_set,
        declarations,
        imports,
        dependencies,
        signals,
    }
}
pub fn run(
    repo: &Path,
    profile: Option<&str>,
    limit: usize,
    cache_dir: Option<&Path>,
    module_filter: Option<&str>,
    offset: usize,
    gradle_graph_path: Option<&Path>,
    source_commit: Option<&str>,
) -> Result<()> {
    let external_graph: Option<serde_json::Value> = if let Some(path) = gradle_graph_path {
        let g: serde_json::Value =
            serde_json::from_slice(&fs::read(path).context("No se pudo leer el grafo Gradle")?)?;
        let modules = g["graph"]["modules"]
            .as_array()
            .context("Grafo Gradle sin módulos")?;
        if g["source"] != "gradle_projects_evaluated"
            || !modules.iter().any(|m| {
                m["path"] == ":"
                    && m["directory"]
                        .as_str()
                        .and_then(|p| fs::canonicalize(p).ok())
                        .as_deref()
                        == Some(repo)
            })
        {
            bail!("El grafo no corresponde al repositorio seleccionado");
        }
        Some(g)
    } else {
        None
    };
    let rules: Vec<serde_json::Value> = match profile {
        None => vec![],
        Some("jukskani") => {
            serde_json::from_str(include_str!("../../../profiles/jukskani/rules.json"))?
        }
        Some(p) => bail!("Perfil desconocido: {p}"),
    };
    let out = Command::new("git")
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
    if !out.status.success() {
        bail!("git ls-files: {}", String::from_utf8_lossy(&out.stderr));
    }
    let paths: Vec<String> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|b| !b.is_empty())
        .map(|b| std::str::from_utf8(b).map(str::to_owned))
        .collect::<std::result::Result<_, _>>()
        .context("La auditoría requiere rutas UTF-8")?;
    let paths: BTreeSet<_> = paths
        .into_iter()
        .filter(|p| p.ends_with(".kt") || p.ends_with(".kts") || p.ends_with("libs.versions.toml"))
        .collect();
    let modules: BTreeSet<String> = paths
        .iter()
        .filter_map(|p| {
            p.strip_suffix("build.gradle.kts")
                .map(|x| x.trim_end_matches('/').to_owned())
        })
        .collect();
    let cache_base = cache_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join("kmp-review-cache"));
    fs::create_dir_all(&cache_base)?;
    let cache_path = cache_base.join(format!(
        "{}.sqlite",
        hash(repo.to_string_lossy().as_bytes())
    ));
    let old: HashMap<String, Record> = load_cache(&cache_path)
        .ok()
        .filter(|c| c.version == VERSION && c.repo == repo.to_string_lossy())
        .map(|c| c.records.into_iter().map(|r| (r.path.clone(), r)).collect())
        .unwrap_or_default();
    let decl = Regex::new(
        r"\b(class|interface|object|fun|typealias)\s+(?:<[^>]+>\s*)?([A-Za-z_][A-Za-z0-9_]*)",
    )?;
    let dep = Regex::new(r#"project\s*\(\s*["'](:[^"']+)["']\s*\)"#)?;
    let accessor = Regex::new(r"\bprojects\.([A-Za-z_][A-Za-z0-9_.]*)")?;
    let mut records = Vec::new();
    let mut errors = Vec::new();
    let mut reused = 0;
    let mut updated = 0;
    for path in &paths {
        let full = repo.join(path);
        match fs::read(&full) {
            Ok(bytes) => {
                let h = hash(&bytes);
                let module = modules
                    .iter()
                    .filter(|m| m.is_empty() || path.starts_with(&format!("{m}/")))
                    .max_by_key(|m| m.len())
                    .cloned()
                    .unwrap_or_else(|| "(sin módulo Gradle)".into());
                if let Some(r) = old.get(path).filter(|r| r.hash == h && r.module == module) {
                    records.push(r.clone());
                    reused += 1;
                } else {
                    records.push(parse(path, &bytes, &modules, &decl, &dep, &accessor));
                    updated += 1;
                }
            }
            Err(e) => errors.push(serde_json::json!({"path":path,"error":e.to_string()})),
        }
    }
    let mut changed = Vec::new();
    for r in &records {
        match fs::read(repo.join(&r.path)) {
            Ok(b) if hash(&b) == r.hash => {}
            _ => changed.push(r.path.clone()),
        }
    }
    let out2 = Command::new("git")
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
    if !out2.status.success() {
        bail!("No se pudo comprobar el inventario Git");
    }
    let paths_after: BTreeSet<String> = out2
        .stdout
        .split(|b| *b == 0)
        .filter(|b| !b.is_empty())
        .map(|b| std::str::from_utf8(b).map(str::to_owned))
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|p| p.ends_with(".kt") || p.ends_with(".kts") || p.ends_with("libs.versions.toml"))
        .collect();
    let inventory_changed = paths != paths_after;
    if changed.is_empty() && errors.is_empty() && !inventory_changed {
        let cache = Cache {
            version: VERSION,
            repo: repo.to_string_lossy().into_owned(),
            profile: profile.map(str::to_owned),
            records: records.clone(),
        };
        save_cache(&cache_path, &cache)?;
    }
    let snapshot_id = snapshot(&records, profile)?;
    let progress_path = cache_path.with_extension("progress.json");
    let progress: Progress = fs::read(&progress_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .filter(|p: &Progress| {
            p.snapshot == snapshot_id
                && changed.is_empty()
                && errors.is_empty()
                && !inventory_changed
        })
        .unwrap_or_default();
    let included_builds: Vec<_> = records
        .iter()
        .flat_map(|r| {
            r.dependencies.iter().filter_map(|d| {
                let mut p = d.splitn(3, ':');
                let line = p.next()?.parse::<usize>().ok()?;
                if p.next()? != "included_build" {
                    return None;
                }
                Some(serde_json::json!({"path":r.path,"line":line,"expression":p.next()?}))
            })
        })
        .collect();
    let mut groups: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
    for r in &records {
        groups.entry(r.module.clone()).or_default().push(r);
    }
    let mut names: HashMap<String, Vec<(&Record, &Declaration)>> = HashMap::new();
    for r in &records {
        for d in &r.declarations {
            names.entry(d.name.to_lowercase()).or_default().push((r, d));
        }
    }
    if module_filter.is_some_and(|m| !groups.contains_key(m)) {
        bail!("Módulo no encontrado: {}", module_filter.unwrap());
    }
    let project_units_total = groups.len();
    let mut inverted: HashMap<&str, Vec<(&Record, &Declaration)>> = HashMap::new();
    for r in &records {
        for d in &r.declarations {
            for feature in &d.fingerprint {
                inverted.entry(feature).or_default().push((r, d));
            }
        }
    }
    let cap = limit.clamp(1, 100);
    let mut units = Vec::new();
    for (module, files) in groups {
        if module_filter.is_some_and(|m| m != module) {
            continue;
        }
        let applicable: Vec<_> = rules
            .iter()
            .filter(|r| {
                r["when"].as_array().is_some_and(|a| {
                    a.iter().any(|v| {
                        files
                            .iter()
                            .any(|f| f.path.contains(v.as_str().unwrap_or("\0")))
                    })
                })
            })
            .collect();
        let signals:Vec<_>=files.iter().flat_map(|f|f.signals.iter().map(|s|serde_json::json!({"path":f.path,"line":s.line,"kind":s.kind,"evidence":s.evidence}))).collect();
        let mut candidates = Vec::new();
        let mut seen = BTreeSet::new();
        for f in &files {
            for d in &f.declarations {
                if let Some(matches) = names.get(&d.name.to_lowercase()) {
                    for (other, od) in matches {
                        if f.path != other.path
                            && d.kind == od.kind
                            && !(d.signature.contains("expect ")
                                || d.signature.contains("actual ")
                                || od.signature.contains("expect ")
                                || od.signature.contains("actual "))
                            && seen.insert((f.path.clone(), d.line, other.path.clone(), od.line))
                        {
                            candidates.push(serde_json::json!({"name":d.name,"path":f.path,"line":d.line,"other_path":other.path,"other_line":od.line}));
                        }
                    }
                }
            }
        }
        let deps: Vec<_> = files.iter().flat_map(|f| f.dependencies.iter().map(|d| {
            let mut parts=d.splitn(3, ':'); let line=parts.next().unwrap_or("0").parse::<usize>().unwrap_or(0); let kind=parts.next().unwrap_or(""); let target=parts.next().unwrap_or("");
            let matching:Vec<_>=modules.iter().filter(|m| m.replace('/', ".").replace('-', "").eq_ignore_ascii_case(&target.replace('-', ""))).collect();
            let resolved=if kind=="literal" {Some(target.to_owned())} else if matching.len()==1 {Some(format!(":{}", matching[0].replace('/', ":")))} else {None};
            serde_json::json!({"path":f.path,"line":line,"syntax":kind,"expression":target,"target":resolved})
        })).collect();
        let gradle_path = if module.is_empty() {
            ":".to_owned()
        } else {
            format!(":{}", module.replace('/', ":"))
        };
        let evaluated = external_graph
            .as_ref()
            .and_then(|g| g["graph"]["modules"].as_array())
            .and_then(|ms| {
                ms.iter()
                    .find(|m| m["path"].as_str() == Some(gradle_path.as_str()))
            })
            .map(|m| &m["dependencies"]);
        let mut similar = Vec::new();
        for f in &files {
            for d in &f.declarations {
                if d.fingerprint.len() < 5 {
                    continue;
                }
                let mut hits: HashMap<(&str, usize), (&Record, &Declaration, usize)> =
                    HashMap::new();
                for feature in &d.fingerprint {
                    if let Some(postings) = inverted.get(feature.as_str()) {
                        if postings.len() > 40 {
                            continue;
                        }
                        for (other, od) in postings {
                            if f.path == other.path || d.name == od.name || d.kind != od.kind {
                                continue;
                            }
                            let entry =
                                hits.entry((&other.path, od.line)).or_insert((other, od, 0));
                            entry.2 += 1;
                        }
                    }
                }
                for (_, (other, od, count)) in hits {
                    let min = d.fingerprint.len().min(od.fingerprint.len());
                    if count >= 5 && count * 100 >= min * 55 {
                        similar.push(serde_json::json!({"path":f.path,"line":d.line,"name":d.name,"other_path":other.path,"other_line":od.line,"other_name":od.name,"shared_lines":count,"smaller_fingerprint_lines":min}));
                    }
                }
            }
        }
        similar.sort_by(|a, b| {
            b["shared_lines"]
                .as_u64()
                .cmp(&a["shared_lines"].as_u64())
                .then_with(|| a["path"].as_str().cmp(&b["path"].as_str()))
                .then_with(|| a["other_path"].as_str().cmp(&b["other_path"].as_str()))
        });
        let file_paths: Vec<_> = files.iter().map(|f| &f.path).collect();
        let attestation = progress.modules.get(&module);
        let reviewed = attestation.map(|a| a.files.len()).unwrap_or(0);
        let status = if reviewed == 0 {
            "pendiente"
        } else if reviewed >= files.len() {
            "completo_declarado"
        } else {
            "parcial_declarado"
        };
        if module_filter.is_none() {
            units.push(serde_json::json!({"module":module,"file_count":files.len(),"signals_total":signals.len(),"same_name_candidates_total":candidates.len(),"similar_candidates_total":similar.len(),"review_status":status,"reviewed_files_declared":reviewed,"reviewer":attestation.map(|a|&a.reviewer)}));
            continue;
        }
        units.push(serde_json::json!({"module":module,"files":file_paths,"file_count":files.len(),"source_sets":files.iter().filter_map(|f|f.source_set.as_ref()).collect::<BTreeSet<_>>(),"dependency_graph_status":"parcial_no_resuelve_plugins_ni_transitivas","declared_project_dependencies":deps,"gradle_evaluated_dependencies":evaluated,"rules":applicable,"signals_total":signals.len(),"signals":signals.iter().skip(offset).take(cap).collect::<Vec<_>>(),"signals_next_offset":if offset.saturating_add(cap)<signals.len(){Some(offset+cap)}else{None},"similar_candidates_total":similar.len(),"similar_candidates":similar.iter().skip(offset).take(cap).collect::<Vec<_>>(),"similar_next_offset":if offset.saturating_add(cap)<similar.len(){Some(offset+cap)}else{None},"same_name_candidates_total":candidates.len(),"same_name_candidates":candidates.iter().skip(offset).take(cap).collect::<Vec<_>>(),"candidates_next_offset":if offset.saturating_add(cap)<candidates.len(){Some(offset+cap)}else{None},"review_status":status,"reviewed_files_declared":reviewed,"reviewer":attestation.map(|a|&a.reviewer)}));
    }
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"scope":if source_commit.is_some_and(|v|v.starts_with("index:")){"git_index_blobs"}else if source_commit.is_some(){"git_commit_blobs"}else{"working_tree_git_tracked_and_untracked_nonignored"},"source_commit":source_commit,"gradle_graph_input":gradle_graph_path,"profile":profile,"coverage":{"indexed_files":records.len(),"failed_files":errors,"changed_during_scan":changed,"semantic_reviewed_files_declared":progress.modules.values().map(|a|a.files.len()).sum::<usize>(),"units_total":project_units_total,"units_with_attestation":progress.modules.len(),"units_returned":units.len(),"inventory_changed":inventory_changed},"cache":{"path":cache_path,"reused":reused,"parsed":updated},"snapshot_status":if !errors.is_empty(){"incompleto"}else if !changed.is_empty() || inventory_changed {"inestable"}else{"estable_no_atomico"},"snapshot_sha256":snapshot_id,"included_builds":included_builds,"units":units,"limitations":["Inventario limitado a Kotlin, Gradle Kotlin y catálogo de versiones; Git ignora archivos excluidos.","Análisis estático parcial; un grafo evaluado adicional puede haberse generado en otro momento y no está vinculado al snapshot.","Señales y similitudes léxicas son candidatos; la comparación por líneas no comprende Kotlin ni prueba duplicación.","El avance es declarado por el revisor; no demuestra que se haya revisado semánticamente cada archivo.","El árbol de trabajo no es atómico; las capturas de commit rechazan submódulos y enlaces simbólicos."]})
        )?
    );
    Ok(())
}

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

/// Executes the repository's Gradle wrapper and reads declared project dependencies
/// after Gradle evaluates build scripts and convention plugins.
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
    fs::write(&script, include_str!("gradle/graph.init.gradle"))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_serialized_fields_and_recognizes_gradle_references() {
        let modules = BTreeSet::from(["feature/example/domain".to_string()]);
        let decl = Regex::new(
            r"\b(class|interface|object|fun|typealias)\s+(?:<[^>]+>\s*)?([A-Za-z_][A-Za-z0-9_]*)",
        )
        .unwrap();
        let dep = Regex::new(r#"project\s*\(\s*["'](:[^"']+)["']\s*\)"#).unwrap();
        let accessor = Regex::new(r"\bprojects\.([A-Za-z_][A-Za-z0-9_.]*)").unwrap();
        let record = parse("feature/example/domain/Dto.kt", b"@SerialName(\"one\") val one: String\n@SerialName(\"two\") val two: String\nclass FirstUseCase\nclass SecondUseCase\n", &modules, &decl, &dep, &accessor);
        assert_eq!(
            record
                .signals
                .iter()
                .filter(|s| s.kind == "domain_serializacion_candidato")
                .count(),
            1
        );
        assert_eq!(
            record
                .signals
                .iter()
                .filter(|s| s.kind == "varios_usecases_candidato")
                .count(),
            1
        );
        let build = parse(
            "feature/example/domain/build.gradle.kts",
            b"implementation(projects.core.model)\nimplementation(project(\":core:ui\"))\n",
            &modules,
            &decl,
            &dep,
            &accessor,
        );
        assert!(build
            .dependencies
            .iter()
            .any(|d| d == "1:accessor:core.model"));
        assert!(build.dependencies.iter().any(|d| d == "2:literal::core:ui"));
    }
    #[test]
    fn syntax_tree_ignores_comments_and_finds_multiline_functions() {
        let modules = BTreeSet::from(["feature/example/domain".to_string()]);
        let decl = Regex::new(
            r"\b(class|interface|object|fun|typealias)\s+(?:<[^>]+>\s*)?([A-Za-z_][A-Za-z0-9_]*)",
        )
        .unwrap();
        let dep = Regex::new(r#"project\s*\(\s*["'](:[^"']+)["']\s*\)"#).unwrap();
        let accessor = Regex::new(r"\bprojects\.([A-Za-z_][A-Za-z0-9_.]*)").unwrap();
        let input = b"// fun Fake() {}\nfun Actual(\n  value: String\n): String = value\n";
        let r = parse(
            "feature/example/domain/Example.kt",
            input,
            &modules,
            &decl,
            &dep,
            &accessor,
        );
        assert!(r.declarations.iter().any(|d| d.name == "Actual"));
        assert!(!r.declarations.iter().any(|d| d.name == "Fake"));
    }
}
