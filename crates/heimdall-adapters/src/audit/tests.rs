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

#[test]
fn compose_catalog_identifies_annotated_functions_and_previews() {
    let modules = BTreeSet::from(["feature/example".to_string()]);
    let decl = Regex::new(
        r"\b(class|interface|object|fun|typealias)\s+(?:<[^>]+>\s*)?([A-Za-z_][A-Za-z0-9_]*)",
    )
    .unwrap();
    let dep = Regex::new(r#"project\s*\(\s*["'](:[^"']+)["']\s*\)"#).unwrap();
    let accessor = Regex::new(r"\bprojects\.([A-Za-z_][A-Za-z0-9_.]*)").unwrap();
    let source = b"@Composable\nprivate fun ExampleScreen(name: String) { println(name) }\n@Preview\n@Composable\nfun ExamplePreview() {}\nfun Utility() {}\n";
    let record = parse(
        "feature/example/Example.kt",
        source,
        &modules,
        &decl,
        &dep,
        &accessor,
    );
    let screen = record
        .declarations
        .iter()
        .find(|d| d.name == "ExampleScreen")
        .unwrap();
    let preview = record
        .declarations
        .iter()
        .find(|d| d.name == "ExamplePreview")
        .unwrap();
    let utility = record
        .declarations
        .iter()
        .find(|d| d.name == "Utility")
        .unwrap();
    assert!(screen.composable && !screen.preview);
    assert_eq!(screen.visibility.as_deref(), Some("private"));
    assert!(screen.header.contains("name: String"));
    assert!(!screen.header.contains("println"));
    assert!(preview.composable && preview.preview);
    assert!(!utility.composable);
}

#[test]
fn direct_calls_are_indexed_but_comments_are_not() {
    let modules = BTreeSet::from(["feature/example".to_string()]);
    let decl = Regex::new(
        r"\b(class|interface|object|fun|typealias)\s+(?:<[^>]+>\s*)?([A-Za-z_][A-Za-z0-9_]*)",
    )
    .unwrap();
    let dep = Regex::new(r#"project\s*\(\s*["'](:[^"']+)["']\s*\)"#).unwrap();
    let accessor = Regex::new(r"\bprojects\.([A-Za-z_][A-Za-z0-9_.]*)").unwrap();
    let source = b"@Composable\nfun Page() {\n  FancyCard()\n  // FakeCard()\n}\n";
    let record = parse(
        "feature/example/Page.kt",
        source,
        &modules,
        &decl,
        &dep,
        &accessor,
    );
    assert!(record
        .calls
        .iter()
        .any(|c| c.name == "FancyCard" && c.line == 3));
    assert!(!record.calls.iter().any(|c| c.name == "FakeCard"));
}
