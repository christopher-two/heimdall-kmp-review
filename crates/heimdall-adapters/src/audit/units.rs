use super::*;

pub(super) fn build_units(
    records: &[Record],
    rules: &[serde_json::Value],
    modules: &BTreeSet<String>,
    progress: &Progress,
    module_filter: Option<&str>,
    limit: usize,
    offset: usize,
    external_graph: &Option<serde_json::Value>,
) -> Result<(usize, Vec<serde_json::Value>)> {
    build_units_impl(
        records,
        rules,
        modules,
        progress,
        module_filter,
        limit,
        offset,
        external_graph,
        false,
    )
}

/// Internal full listing for filtering staged candidates before applying the output limit.
pub(super) fn build_units_all(
    records: &[Record],
    rules: &[serde_json::Value],
    modules: &BTreeSet<String>,
    progress: &Progress,
    module: &str,
) -> Result<(usize, Vec<serde_json::Value>)> {
    build_units_impl(
        records,
        rules,
        modules,
        progress,
        Some(module),
        100,
        0,
        &None,
        true,
    )
}

fn build_units_impl(
    records: &[Record],
    rules: &[serde_json::Value],
    modules: &BTreeSet<String>,
    progress: &Progress,
    module_filter: Option<&str>,
    limit: usize,
    offset: usize,
    external_graph: &Option<serde_json::Value>,
    all: bool,
) -> Result<(usize, Vec<serde_json::Value>)> {
    let mut groups: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
    for r in records {
        groups.entry(r.module.clone()).or_default().push(r);
    }
    let mut names: HashMap<String, Vec<(&Record, &Declaration)>> = HashMap::new();
    for r in records {
        for d in &r.declarations {
            names.entry(d.name.to_lowercase()).or_default().push((r, d));
        }
    }
    if module_filter.is_some_and(|m| !groups.contains_key(m)) {
        bail!("Módulo no encontrado: {}", module_filter.unwrap());
    }
    let project_units_total = groups.len();
    let mut inverted: HashMap<&str, Vec<(&Record, &Declaration)>> = HashMap::new();
    for r in records {
        for d in &r.declarations {
            for feature in &d.fingerprint {
                inverted.entry(feature).or_default().push((r, d));
            }
        }
    }
    let cap = if all { usize::MAX } else { limit.clamp(1, 100) };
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
        let candidates = same_name_candidates(&files, &names);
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
        let similar = similar_candidates(&files, &inverted);
        let multiplatform = multiplatform_relations(&files, records);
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
        units.push(serde_json::json!({"module":module,"files":file_paths,"file_count":files.len(),"pagination":{"offset":offset,"limit":cap},"source_sets":files.iter().filter_map(|f|f.source_set.as_ref()).collect::<BTreeSet<_>>(),"dependency_graph_status":"parcial_no_resuelve_plugins_ni_transitivas","declared_project_dependencies":deps,"gradle_evaluated_dependencies":evaluated,"rules":applicable,"signals_total":signals.len(),"signals":signals.iter().skip(offset).take(cap).collect::<Vec<_>>(),"signals_next_offset":if offset.saturating_add(cap)<signals.len(){Some(offset+cap)}else{None},"similar_candidates_total":similar.len(),"similar_candidates":similar.iter().skip(offset).take(cap).collect::<Vec<_>>(),"similar_next_offset":if offset.saturating_add(cap)<similar.len(){Some(offset+cap)}else{None},"same_name_candidates_total":candidates.len(),"same_name_candidates":candidates.iter().skip(offset).take(cap).collect::<Vec<_>>(),"candidates_next_offset":if offset.saturating_add(cap)<candidates.len(){Some(offset+cap)}else{None},"expect_actual_total":multiplatform.len(),"expect_actual":multiplatform.iter().skip(offset).take(cap).collect::<Vec<_>>(),"expect_actual_next_offset":if offset.saturating_add(cap)<multiplatform.len(){Some(offset+cap)}else{None},"review_status":status,"reviewed_files_declared":reviewed,"reviewer":attestation.map(|a|&a.reviewer)}));
    }
    Ok((project_units_total, units))
}

fn multiplatform_relations(files: &[&Record], records: &[Record]) -> Vec<serde_json::Value> {
    let mut pairs = Vec::new();
    let mut seen = BTreeSet::new();
    for file in files {
        for declaration in &file.declarations {
            let Some(role) = declaration.multiplatform.as_deref() else {
                continue;
            };
            if file.package.is_none() {
                continue;
            }
            for other in records {
                if other.path == file.path || other.package != file.package {
                    continue;
                }
                for candidate in &other.declarations {
                    if candidate.name != declaration.name
                        || candidate.kind != declaration.kind
                        || candidate.multiplatform.as_deref()
                            != Some(if role == "expect" { "actual" } else { "expect" })
                    {
                        continue;
                    }
                    if !seen.insert(pair_key(
                        &file.path,
                        declaration.line,
                        &other.path,
                        candidate.line,
                    )) {
                        continue;
                    }
                    pairs.push(serde_json::json!({"name":declaration.name,"kind":declaration.kind,"package":file.package,"path":file.path,"line":declaration.line,"role":role,"source_set":file.source_set,"other_path":other.path,"other_line":candidate.line,"other_role":candidate.multiplatform,"other_source_set":other.source_set,"classification":"inferencia_sintactica","limitation":"Mismo nombre y paquete; no se resuelve el símbolo ni la configuración KMP."}));
                }
            }
        }
    }
    pairs.sort_by(|a, b| {
        a["path"]
            .as_str()
            .cmp(&b["path"].as_str())
            .then_with(|| a["line"].as_u64().cmp(&b["line"].as_u64()))
            .then_with(|| a["other_path"].as_str().cmp(&b["other_path"].as_str()))
            .then_with(|| a["other_line"].as_u64().cmp(&b["other_line"].as_u64()))
    });
    pairs
}

fn same_name_candidates(
    files: &[&Record],
    names: &HashMap<String, Vec<(&Record, &Declaration)>>,
) -> Vec<serde_json::Value> {
    let mut candidates = Vec::new();
    let mut seen = BTreeSet::new();
    for f in files {
        for d in &f.declarations {
            if let Some(matches) = names.get(&d.name.to_lowercase()) {
                for (other, od) in matches {
                    if f.path != other.path
                        && d.kind == od.kind
                        && !conventional_expect_actual_pair(f, d, other, od)
                        && seen.insert(pair_key(&f.path, d.line, &other.path, od.line))
                    {
                        candidates.push(serde_json::json!({"name":d.name,"path":f.path,"line":d.line,"other_path":other.path,"other_line":od.line,"match_reason":"same_name_and_declaration_kind","limitation":"La coincidencia de nombre no demuestra responsabilidad compartida."}));
                    }
                }
            }
        }
    }
    candidates
}

fn conventional_expect_actual_pair(
    a: &Record,
    x: &Declaration,
    b: &Record,
    y: &Declaration,
) -> bool {
    if a.module != b.module || a.package.is_none() || a.package != b.package {
        return false;
    }
    let (expect_file, actual_file) = match (x.multiplatform.as_deref(), y.multiplatform.as_deref())
    {
        (Some("expect"), Some("actual")) => (a, b),
        (Some("actual"), Some("expect")) => (b, a),
        _ => return false,
    };
    expect_file.source_set.as_deref() == Some("commonMain")
        && actual_file
            .source_set
            .as_deref()
            .is_some_and(|set| set.ends_with("Main") && set != "commonMain")
}
fn similar_candidates(
    files: &[&Record],
    inverted: &HashMap<&str, Vec<(&Record, &Declaration)>>,
) -> Vec<serde_json::Value> {
    let mut similar = Vec::new();
    let mut seen = BTreeSet::new();
    for f in files {
        for d in &f.declarations {
            if d.fingerprint.len() < if d.composable { 2 } else { 5 } {
                continue;
            }
            let mut hits: HashMap<(&str, usize), (&Record, &Declaration, usize)> = HashMap::new();
            for feature in &d.fingerprint {
                if let Some(postings) = inverted.get(feature.as_str()) {
                    if postings.len() > 40 {
                        continue;
                    }
                    for (other, od) in postings {
                        if f.path == other.path || d.name == od.name || d.kind != od.kind {
                            continue;
                        }
                        let entry = hits.entry((&other.path, od.line)).or_insert((other, od, 0));
                        entry.2 += 1;
                    }
                }
            }
            for (_, (other, od, count)) in hits {
                let min = d.fingerprint.len().min(od.fingerprint.len());
                let small_composable = d.composable && od.composable && min < 5;
                let matches = if small_composable {
                    count >= 2
                        && count == min
                        && d.fingerprint.len() == od.fingerprint.len()
                        && d.body_structure.is_some()
                        && d.body_structure == od.body_structure
                } else {
                    count >= 5 && count * 100 >= min * 55
                };
                if matches && seen.insert(pair_key(&f.path, d.line, &other.path, od.line)) {
                    let exact_body = d.fingerprint.iter().any(|feature| {
                        feature.starts_with("body:")
                            && od.fingerprint.contains(feature)
                            && inverted
                                .get(feature.as_str())
                                .is_some_and(|postings| postings.len() <= 40)
                    });
                    let d_lines = d
                        .fingerprint
                        .iter()
                        .filter(|feature| !feature.starts_with("body:"))
                        .count();
                    let od_lines = od
                        .fingerprint
                        .iter()
                        .filter(|feature| !feature.starts_with("body:"))
                        .count();
                    let shared_lines = count - usize::from(exact_body);
                    similar.push(serde_json::json!({"path":f.path,"line":d.line,"name":d.name,"other_path":other.path,"other_line":od.line,"other_name":od.name,"shared_lines":shared_lines,"shared_features":count,"matching_exact_body":exact_body,"smaller_fingerprint_lines":d_lines.min(od_lines),"match_reason":if small_composable {"equal_small_composable_fingerprint"} else {"shared_lexical_features"},"same_body_structure":if small_composable {Some(true)} else {None},"different_fingerprint_lines":d_lines+od_lines-2*shared_lines,"limitation":"Similitud sintáctica y léxica; no determina responsabilidad ni equivalencia funcional."}));
                }
            }
        }
    }
    similar.sort_by(|a, b| {
        b["shared_features"]
            .as_u64()
            .cmp(&a["shared_features"].as_u64())
            .then_with(|| a["path"].as_str().cmp(&b["path"].as_str()))
            .then_with(|| a["other_path"].as_str().cmp(&b["other_path"].as_str()))
            .then_with(|| a["line"].as_u64().cmp(&b["line"].as_u64()))
            .then_with(|| a["other_line"].as_u64().cmp(&b["other_line"].as_u64()))
    });
    similar
}

fn pair_key(a: &str, al: usize, b: &str, bl: usize) -> ((String, usize), (String, usize)) {
    let a = (a.to_owned(), al);
    let b = (b.to_owned(), bl);
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}
