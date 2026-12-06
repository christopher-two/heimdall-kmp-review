use super::*;
fn body_structure(node: tree_sitter::Node<'_>) -> Option<String> {
    fn visit(node: tree_sitter::Node<'_>, depth: usize, parts: &mut Vec<String>) -> bool {
        if depth > 32 || parts.len() >= 512 {
            return false;
        }
        parts.push(format!("{depth}:{}", node.kind()));
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if !visit(child, depth + 1, parts) {
                return false;
            }
        }
        true
    }
    let mut parts = Vec::new();
    visit(node, 0, &mut parts).then(|| hash(parts.join("|").as_bytes()))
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
            let declaration_text = node.utf8_text(bytes).unwrap_or("");
            let prefix = declaration_text.split("fun ").next().unwrap_or("");
            let annotations = prefix
                .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
                .collect::<Vec<_>>();
            let composable = kind == "fun"
                && annotations
                    .iter()
                    .any(|a| *a == "Composable" || a.ends_with(".Composable"));
            let preview = annotations
                .iter()
                .any(|a| *a == "Preview" || a.ends_with(".Preview"));
            let mut body_cursor = node.walk();
            let body = node
                .named_children(&mut body_cursor)
                .find(|n| n.kind() == "function_body");
            let end = body.map(|n| n.start_byte()).unwrap_or(node.end_byte());
            let header = String::from_utf8_lossy(&bytes[node.start_byte()..end])
                .trim()
                .chars()
                .take(1200)
                .collect::<String>();
            let visibility = annotations
                .iter()
                .find(|token| matches!(**token, "private" | "internal" | "protected" | "public"))
                .map(|s| (*s).to_owned());
            let prefix = header.split(&format!("{kind} ")).next().unwrap_or("");
            let multiplatform = prefix
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .find(|word| matches!(*word, "expect" | "actual"))
                .map(str::to_owned);
            let exact_body = if composable {
                body.and_then(|body| body.utf8_text(bytes).ok())
                    .map(str::trim)
                    .filter(|text| (20..=2048).contains(&text.len()))
                    .map(|text| format!("body:{}", hash(text.as_bytes())))
            } else {
                None
            };
            out.push(Declaration {
                header,
                visibility,
                composable,
                preview,
                multiplatform,
                line: node.start_position().row + 1,
                end_line: (node.end_position().row + usize::from(node.end_position().column > 0))
                    .max(node.start_position().row + 1),
                kind: kind.into(),
                name: name.utf8_text(bytes).unwrap_or("").to_owned(),
                signature,
                fingerprint: exact_body.into_iter().collect(),
                body_structure: body.and_then(body_structure),
            });
        };
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_declarations(child, bytes, out);
    }
}
fn collect_calls(node: tree_sitter::Node<'_>, bytes: &[u8], out: &mut Vec<Call>) {
    if node.kind() == "call_expression" {
        let mut cursor = node.walk();
        if let Some(callee) = node.named_children(&mut cursor).next() {
            // Solo llamadas directas: los receptores y aliases requieren resolución semántica.
            if callee.kind() == "simple_identifier" {
                if let Ok(name) = callee.utf8_text(bytes) {
                    out.push(Call {
                        name: name.to_owned(),
                        line: callee.start_position().row + 1,
                    });
                }
            }
        };
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_calls(child, bytes, out);
    }
}
pub(super) fn parse(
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
    let parts: Vec<_> = path.split('/').collect();
    let source_set = parts
        .windows(3)
        .find(|p| {
            p[0] == "src"
                && (p[1].ends_with("Main") || p[1].ends_with("Test"))
                && matches!(p[2], "kotlin" | "java")
        })
        .map(|p| p[1].to_owned());
    let package = text.lines().map(str::trim).find_map(|line| {
        line.strip_prefix("package ")
            .map(|p| p.trim_end_matches(';').trim().to_owned())
    });
    let domain = path.split('/').any(|p| p == "domain")
        || package
            .as_deref()
            .is_some_and(|p| p.split('.').any(|part| part == "domain"));
    let mut declarations = Vec::new();
    let mut calls = Vec::new();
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
                collect_calls(tree.root_node(), bytes, &mut calls);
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
                if domain && t.starts_with("import kotlinx.serialization.") {
                    signals.push(Signal {
                        line: n + 1,
                        kind: "serializacion_en_domain_observada".into(),
                        evidence: t.chars().take(240).collect(),
                    });
                }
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
        let mut features: BTreeSet<String> = declarations[i].fingerprint.iter().cloned().collect();
        for line in &lines[start.saturating_add(1).min(end)..end] {
            let normalized = line.trim();
            if (if declarations[i].composable {
                normalized.len() >= 5 && !normalized.contains("fun ")
            } else {
                normalized.len() >= 18
            }) && !normalized.starts_with("//")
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
        package,
        declarations,
        calls,
        imports,
        dependencies,
        signals,
    }
}
