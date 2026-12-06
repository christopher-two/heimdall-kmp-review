<p align="center">
  <img src="assets/heimdall-banner.svg" alt="Heimdall: herramientas para una revisión con contexto" width="100%">
</p>

<p align="center">
  <strong>Una mirada a la arquitectura antes de integrar el código.</strong><br>
  Herramientas locales en Rust para preparar revisiones de Kotlin Multiplatform y Compose.
</p>

<p align="center">
  <a href="https://github.com/christopher-two/heimdall-kmp-review/actions/workflows/ci.yml"><img src="https://github.com/christopher-two/heimdall-kmp-review/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/status-experimental-b892ff?style=flat-square" alt="Estado: experimental">
  <img src="https://img.shields.io/badge/built%20with-Rust-e1a36f?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Desarrollado con Rust">
  <img src="https://img.shields.io/badge/focus-Kotlin%20Multiplatform-9b8aff?style=flat-square&amp;logo=kotlin&amp;logoColor=white" alt="Kotlin Multiplatform">
  <img src="https://img.shields.io/badge/output-JSON-66cddb?style=flat-square" alt="Salida JSON">
</p>

<p align="center">
  <a href="#empezar">Empezar</a> ·
  <a href="#herramientas">Herramientas</a> ·
  <a href="#límites-actuales">Límites</a> ·
  <a href="docs/GUIA.md">Guía completa</a> ·
  <a href="docs/ROADMAP.md">Roadmap</a>
</p>

---

Un proyecto puede compilar y aun así introducir componentes duplicados, dependencias entre capas o decisiones que se apartan de su arquitectura. Heimdall reúne señales y contexto del repositorio para que un agente o una persona puedan investigar esas situaciones.

**Heimdall prepara evidencia; un revisor interpreta los resultados.** No invoca un modelo por sí mismo ni garantiza que un proyecto cumpla sus reglas.

## El flujo

```text
Repositorio KMP        Heimdall en Rust             Revisor
────────────────       ─────────────────────        ───────────────────
Código y reglas   ───▶  Índice + señales       ───▶  Contrasta evidencia
Módulos Gradle         Paquetes por módulo           Explica hallazgos
Cambios staged         Contexto en JSON               Decide qué corregir
```

El índice de `audit` reutiliza el análisis de archivos sin cambios. Las salidas se pueden paginar y consultar por módulo para mantener acotado el contexto del revisor.

## Empezar

**Necesitas:** Git, Rust y Cargo. El repositorio que vayas a analizar debe ser un repositorio Git.

```bash
git clone https://github.com/christopher-two/heimdall-kmp-review.git
cd heimdall-kmp-review
cargo build --release
```

Audita el árbol de trabajo de un proyecto:

```bash
./target/release/kmp-review --repo /ruta/a/tu-proyecto audit
```

Pide el detalle de un módulo o busca una declaración:

```bash
./target/release/kmp-review --repo /ruta/a/tu-proyecto \
  audit --module feature/example/domain --limit 20

./target/release/kmp-review --repo /ruta/a/tu-proyecto find NombreDelComponente
```

La salida es JSON y puede redirigirse a un archivo o procesarse con herramientas como `jq`. Consulta las opciones disponibles con `--help` o revisa la [guía completa](docs/GUIA.md).

## Herramientas

| Comando | Para qué sirve |
| --- | --- |
| `audit` | Inventaria Kotlin y Gradle Kotlin, agrupa por módulo y presenta reglas y candidatos. |
| `prepare` | Obtiene el diff staged de Kotlin y Gradle junto con contexto inicial. |
| `find` | Busca declaraciones Kotlin por nombre o texto de su firma. |
| `inspect` | Devuelve un fragmento de archivo con números de línea. |
| `mark-reviewed` | Registra archivos que un revisor declara haber examinado para una captura. |
| `gradle-graph` | Consulta las dependencias declaradas tras evaluar el build con Gradle, de forma opcional. |

### Revisión por agente

Las instrucciones de [agent/AGENTS.md](agent/AGENTS.md) describen cómo usar estas herramientas para revisar con evidencia. Un entorno compatible puede asignar módulos a revisores externos; Heimdall todavía no crea ni coordina esos agentes.

El perfil `jukskani` es una selección inicial de reglas para ese proyecto y se activa explícitamente con `--profile jukskani`. Otros repositorios pueden usarse sin perfil; el sistema general de perfiles aún está en evolución.

## Límites actuales

- Las señales de arquitectura y similitud son **heurísticas**: pueden producir falsos positivos y omitir problemas. Los nombres iguales o fragmentos parecidos no prueban duplicación.
- El grafo estático de Gradle es parcial. No resuelve completamente plugins, configuración dinámica ni dependencias transitivas.
- `audit` analiza el árbol de trabajo; `audit --commit` y `audit --staged` son experimentales y lee blobs de Git y todavía rechaza submódulos y enlaces simbólicos. La captura del árbol de trabajo no es atómica.
- `prepare` lee el diff staged, pero parte del contexto procede del árbol de trabajo y puede diferir de staging.
- **Gradle es opcional.** `gradle-graph` ejecuta el wrapper y los scripts del proyecto; pueden consumir memoria, escribir archivos o acceder a la red. `--offline` no restringe el código del build.

La [guía completa](docs/GUIA.md) detalla caché, paginación, progreso y el grafo Gradle. El [roadmap](docs/ROADMAP.md) recoge el trabajo pendiente.

## Desarrollo

```bash
cargo test
cargo build --release
```

Para colaborar, consulta la [guía de contribución](CONTRIBUTING.md). Consulta el [changelog](CHANGELOG.md) para conocer los cambios y las [decisiones técnicas](docs/decisions/0001-gradle-graph.md) para entender sus límites.

## Prototipo de escritorio

Hay una primera interfaz GPUI para abrir informes de auditoría y explorar módulos. Consulta [desktop/README.md](desktop/README.md) para compilarla y conocer sus limitaciones.
