# Guía de uso de Heimdall

Herramientas locales en Rust que proporcionan contexto a un agente de revisión de Kotlin Multiplatform y Compose. El ejecutable produce JSON para un agente capaz de ejecutar comandos. Las instrucciones están en `agent/AGENTS.md`.

```sh
cargo build --release
./target/release/kmp-review --repo /ruta/al/proyecto prepare
./target/release/kmp-review --repo /ruta/al/proyecto find Nombre
./target/release/kmp-review --repo /ruta/al/proyecto inspect ruta/Archivo.kt --line 30 --lines 40
```

`prepare` entrega el diff staged y candidatos con el mismo nombre; `find` busca declaraciones y `inspect` extrae líneas. Las búsquedas tienen límites; el diff se entrega completo. El análisis es heurístico y usa el árbol de trabajo, que puede diferir del contenido staged. No resuelve referencias Kotlin ni determina equivalencia funcional. La revisión semántica requiere un agente externo; esta versión no conecta modelos, no instala hooks ni bloquea commits. `find` y `prepare` escanean archivos en cada consulta; `audit` mantiene una caché propia.

## Perfil Jukskani

```sh
./target/release/kmp-review --repo /ruta/a/Jukskani-kmp prepare --profile jukskani
```

El perfil incorpora una selección inicial de reglas con referencias a los documentos de Jukskani. `prepare` selecciona reglas por ruta, identifica el módulo mediante el build file más cercano y extrae declaraciones de los archivos staged. El perfil es explícito y está compilado en el binario; vuelve a compilar tras modificarlo. Las reglas son guía para el revisor: no comprueban el grafo de dependencias ni identifican infracciones automáticamente. El emparejamiento por nombres no detecta equivalencia semántica; la búsqueda de módulos y candidatos usa el árbol de trabajo. El diff no está limitado y puede ser grande. Las comprobaciones propias del repositorio deben ejecutarse por separado según sus instrucciones.

## Auditoría del árbol completo

```sh
./target/release/kmp-review --repo /ruta/al/proyecto audit --profile jukskani
./target/release/kmp-review --repo /ruta/al/proyecto audit --profile jukskani --module feature/agency/domain --limit 20
```

El primer comando produce un resumen por módulo; el segundo devuelve archivos, reglas aplicables, dependencias y candidatos para esa unidad. El inventario abarca archivos `.kt`, `.kts` y `libs.versions.toml` rastreados por Git o no ignorados, incluidos los cambios locales. Se calcula SHA-256 por archivo y se reutiliza el análisis para archivos sin cambios. La caché regenerable se guarda por defecto en `/tmp/kmp-review-cache`; `--cache-dir` permite elegir otra ubicación. El identificador del snapshot se obtiene de rutas y hashes; se vuelve a leer cada archivo para señalar modificaciones durante la ejecución.

Las señales se limitan a imports sospechosos y serialización en `domain`, y varios casos de uso por archivo. Los candidatos de reutilización comparan nombres y similitud léxica. Los límites de salida se configuran con `--limit` (máximo 100); los totales indican si se truncó la lista. Las señales son heurísticas, no hallazgos. Las dependencias literales y accesores se agrupan por módulo; no se resuelven convenciones Gradle, aliases ni dependencias transitivas.

Los pares inversos se deduplican por ubicación dentro de cada módulo. En composables pequeños se exige la misma estructura sintáctica acotada y al menos dos rasgos compartidos: líneas normalizadas y, para cuerpos entre 20 y 2048 bytes, una huella del cuerpo textual exacto. `shared_lines` solo cuenta líneas; `matching_exact_body` indica esa huella; `match_reason` y `different_fingerprint_lines` describen la señal léxica, no equivalencia funcional. No se comparan semánticamente las llamadas ni se normalizan todas las variantes sintácticas. La versión 17 invalida cachés y capturas anteriores: vuelve a auditar antes de generar contexto o paquetes.

La cobertura informa archivos indexados, errores, archivos cambiados durante la lectura y unidades pendientes. Permite registrar avance declarado, pero no coordina agentes ni analiza semánticamente todos los archivos. La captura no es atómica y puede omitir archivos agregados durante el escaneo. El modo `audit` no ejecuta checks de Jukskani: el revisor debe seguir las instrucciones del repositorio. No usa el índice staged ni acepta rangos de commits.

### Paginación, similitud y avance

En la vista de un módulo usa `--offset 20 --limit 20` para continuar las listas; cada lista incluye su siguiente offset. Las anotaciones de serialización se agrupan por archivo. Las dependencias directas reconocen literales y accesores `projects.*`, con ruta y línea; su resolución es heurística y el grafo se etiqueta como parcial, pues no resuelve plugins, convenciones ni dependencias transitivas. Una lista vacía no demuestra ausencia de dependencias.

Las coincidencias del mismo nombre filtran tipos distintos y declaraciones `expect`/`actual` identificadas en la misma línea. La lista `similar_candidates` compara líneas de funciones incluso con nombres diferentes: es aproximada y puede contener falsos positivos o perder duplicados. La herramienta no analiza sintaxis Kotlin ni infiere equivalencia.

El informe incluye `snapshot_status`: `estable_no_atomico`, `inestable` o `incompleto`. Se relee el inventario Git y el contenido al finalizar; esto no hace que la captura sea atómica. Usa la huella `snapshot_sha256` para registrar el avance declarado de una unidad:

```sh
./target/release/kmp-review --repo /ruta/al/proyecto mark-reviewed \
  --snapshot HUELLA --module feature/agency/domain --reviewer nombre \
  --file feature/agency/domain/src/commonMain/kotlin/ruta/Archivo.kt
```

Repite `--file` por cada archivo revisado. El comando verifica el inventario y las huellas contra la caché antes de guardar el registro. La lista reemplaza el registro anterior del módulo; incluye todos los archivos revisados al actualizarla. El estado es una declaración del revisor, no prueba de revisión. Solo se muestra si la huella sigue coincidiendo. No coordina escritura concurrente de varios revisores: consolida sus listas antes de registrar. Los registros y la caché en `/tmp` son temporales; usa `--cache-dir` persistente para conservarlos.

## Desarrollo

Consulta el [plan de desarrollo](ROADMAP.md) y el [historial de cambios](../CHANGELOG.md).

## Grafo obtenido de Gradle

```sh
./target/release/kmp-review --repo /ruta/al/proyecto gradle-graph --offline
```

Consulta las dependencias de proyecto declaradas en configuraciones después de aplicar plugins en el build raíz. Es una operación separada de `audit`: **ejecuta el wrapper y los scripts del proyecto**, que pueden escribir archivos o acceder a red. `--offline` restringe las descargas de Gradle, no el código del build. El resultado no incluye automáticamente builds incluidos, resolución de artefactos, transitivas ni ubicaciones de origen. Véase [la decisión de diseño](decisions/0001-gradle-graph.md).

Para incorporar el resultado en una unidad, genera el JSON y entrégalo explícitamente:

```sh
./target/release/kmp-review --repo /ruta/al/proyecto gradle-graph --offline > /tmp/gradle-graph.json
./target/release/kmp-review --repo /ruta/al/proyecto audit --module composeApp --gradle-graph /tmp/gradle-graph.json
```

La auditoría verifica que el grafo provenga de la misma ruta de proyecto, pero no que se haya generado con la misma captura de archivos; vuelve a generarlo después de cambiar el build. El análisis estático y el evaluado se muestran por separado.

### Auditoría de un commit (experimental)

`kmp-review --repo /ruta/al/proyecto audit --commit HEAD` fija la referencia a un hash y analiza una copia temporal sin modificar el checkout. El JSON incluye `source_commit`. Esta primera implementación lee los blobs directamente desde Git y rechaza capturas con submódulos o enlaces simbólicos. Admite `audit --staged`; aún no admite PR ni rangos; la caché y el avance no se comparten entre capturas temporales. El identificador del análisis incorpora la versión interna del analizador y el perfil de reglas.


La caché de auditoría utiliza SQLite; la versión anterior en JSON no se migra y se vuelve a generar. Tree-sitter extrae declaraciones y señala archivos que no logra interpretar por completo; la similitud y otras comprobaciones siguen siendo heurísticas.


### Paquetes y resultados de revisión

```bash
kmp-review --repo /ruta/proyecto audit --staged --module feature/example/domain > /tmp/heimdall-audit.json
kmp-review review-package --audit /tmp/heimdall-audit.json --module feature/example/domain > /tmp/heimdall-package.json
kmp-review review-merge --result /tmp/revision-a.json --result /tmp/revision-b.json
```

`review-package` requiere el detalle de un módulo y una auditoría estable. El resultado del revisor es JSON con `version` (1), `snapshot`, `module`, `reviewer`, `reviewed_files` (rutas), `findings` y `limitations`. Cada hallazgo tiene `id`, `title`, `path`, `line` (mayor que cero), `evidence` y `severity`. `review-merge` rechaza capturas distintas y conserva las revisiones sin fusionar ni validar sus afirmaciones. No ejecuta agentes ni registra su progreso automáticamente. El contenido de los paquetes puede tener truncamientos: consulta los offsets del informe.

El paquete incluye `source` con el alcance de la auditoría, commit o índice cuando corresponda y perfil. En `context_coverage` indica, para señales y ambas listas de candidatos, cuántos elementos hay, cuáles se entregaron y los intervalos que faltan. Los intervalos son índices desde cero y el extremo `to_exclusive` no se incluye. Recupera las páginas faltantes con `audit --module ... --offset ...`, usando el mismo perfil, origen, versión de Heimdall y snapshot; no combines capturas diferentes. Los informes anteriores sin datos de paginación muestran cobertura `desconocido`. Estos campos describen las listas incluidas, no garantizan que el análisis detecte todas las posibles incidencias ni que el agente revise los archivos.

### Contexto acotado de un candidato

Con una auditoría reciente del árbol de trabajo, consulta un candidato por su índice absoluto (desde cero), tipo y `snapshot_sha256`:

```sh
kmp-review --repo /ruta/proyecto audit --module feature/example/domain > /tmp/heimdall-audit.json
kmp-review --repo /ruta/proyecto candidate-context --module feature/example/domain \
  --kind similar --index 0 --snapshot "$(jq -r .snapshot_sha256 /tmp/heimdall-audit.json)"
```

`--kind` acepta `signal`, `similar` y `same-name`; el índice corresponde a la lista completa, no a la posición relativa de una página con offset distinto de cero. La respuesta contiene el candidato, ubicación, módulo, source set, huella de archivo, firma cuando se encuentra, y hasta 20 líneas cercanas por ubicación, limitadas a 200 caracteres por línea y 2400 en total por ubicación. Indica los recortes y no envía datos fuera del equipo. Si cambian los archivos, el inventario, el perfil de la caché o la captura, rechaza la consulta y hay que auditar de nuevo. Comprueba el inventario y el contenido antes y después, lo que implica leer el proyecto y no garantiza atomicidad. Para una caché personalizada, usa el mismo `--cache-dir` que en `audit`. Incluye reglas del perfil seleccionadas por coincidencia de ruta y hasta diez coincidencias de usos sintácticos por nombre; no resuelve símbolos. Esta versión admite staging con `--staged` y el mismo `--profile` empleado al preparar; todavía no admite capturas de commit; el contexto es local y puede contener datos sensibles. No sustituye leer el código completo, verificar reglas ni confirmar las señales heurísticas.

Para contrastar los resultados con el inventario de cada módulo, proporciona todos los paquetes pertinentes al consolidar:

```sh
kmp-review review-merge --result /tmp/revision-a.json --result /tmp/revision-b.json \
  --package /tmp/paquete-a.json --package /tmp/paquete-b.json
```

Se requiere un paquete para cada módulo revisado, con la misma captura; también pueden incluirse paquetes sin revisión para mostrar su trabajo pendiente. Se rechazan archivos declarados o ubicaciones de hallazgos fuera del inventario del módulo, paquetes duplicados y recuentos de inventario incoherentes. La salida `coverage` cuenta rutas únicas declaradas entre revisores y enumera archivos pendientes para cada paquete. Sin `--package`, la cobertura es `null` y se conserva el comportamiento anterior. El inventario y la cobertura proceden de los documentos suministrados: esta comparación no verifica que el agente haya leído los archivos, que exista la línea citada ni que la evidencia demuestre el hallazgo; tampoco verifica la autenticidad del paquete. Los hallazgos cuyo lugar principal esté en otro módulo corresponden al paquete de ese módulo.

El análisis estático informa declaraciones literales `includeBuild` con archivo y línea. Identificar un build incluido no implica resolver los plugins ni dependencias que aporta.


El informe incluye `components_total`, `components` y `components_next_offset`: declaraciones identificadas mediante `@Composable`. La clasificación `screen`/`root` se basa en el sufijo del nombre; `preview` en la anotación. Se aplican `--limit` y `--offset`; los aliases de imports y las anotaciones indirectas no se resuelven.

El catálogo incluye `header` (firma sintáctica truncada) y `visibility` (modificador explícito, o null si no se identificó). No interpreta el alcance efectivo ni resuelve aliases.

`usage_matches` contiene hasta diez llamadas directas cuyo nombre coincide; `usage_matches_total` cuenta las coincidencias indexadas. No se resuelven símbolos, aliases ni llamadas con receptor; cero coincidencias no prueba ausencia de uso.


`audit --component-query TEXTO` filtra por nombre, ruta o módulo, y `--component-kind` acepta `component`, `screen`, `root` o `preview`. Los filtros se aplican antes de paginar; no alteran la identidad de la captura. La clasificación continúa siendo heurística.

### Revisión ligada al índice Git

`kmp-review --repo /ruta/proyecto prepare --staged-snapshot` genera un informe y un diff acotado a partir de blobs staged. La lista `changes` incluye archivos eliminados; las unidades incluyen señales y candidatos relacionados con archivos cambiados. Cada candidato conserva su `candidate_index` absoluto para consultar `candidate-context --staged --module MODULO --kind TIPO --index NUMERO --snapshot HUELLA`, pasando el mismo `--profile` cuando corresponda. No utiliza la caché de árbol de trabajo.

La selección trabaja por archivo, no por línea modificada; genera las coincidencias una sola vez, las filtra y limita la salida con `--limit`; los campos `*_changed_total` informan cuántas coincidencias existen antes de truncar. Los totales de unidad describen la auditoría completa, no las listas filtradas. El diff se trunca a 32 000 caracteres e informa `diff_truncated`. El índice se vuelve a comprobar antes de responder. Se rechazan conflictos, enlaces simbólicos y submódulos; no se resuelve semántica ni se ejecuta Gradle. `prepare` sin `--staged-snapshot` conserva su comportamiento anterior y mezcla búsquedas del árbol de trabajo, tal como indica su aviso.

El detalle de módulo incluye `expect_actual` y su paginación: empareja declaraciones con igual nombre, tipo y paquete y modificadores opuestos; es una inferencia sintáctica, no resolución de símbolos o configuraciones Gradle. Los source sets se reconocen en `src/<nombre>Main|Test/kotlin|java`. Los imports de `kotlinx.serialization` en rutas o paquetes con segmento `domain` se registran como `serializacion_en_domain_observada`: es un hecho detectado, no una infracción sin una regla aplicable. Aliases, paquetes calculados y otras estructuras pueden no detectarse.

`prepare --staged-snapshot` también entrega `changed_declarations`: declaraciones cuyas líneas sintácticas intersecan líneas añadidas o modificadas en el diff staged, sus rangos y cobertura por archivo. Los borrados puros se cuentan aparte y no se atribuyen a declaraciones; los cambios fuera de declaraciones y errores de parser requieren inspeccionar el diff. Las declaraciones anidadas pueden aparecer juntas. La lista se trunca con `--limit`; su total y `truncated` lo indican. Las coincidencias siguen filtrándose por archivo, no por declaración.

En `prepare --staged-snapshot`, cada señal o candidato filtrado incluye `change_relation`: `declaracion_o_linea_modificada` si una ubicación interseca una línea añadida o modificada, `mismo_archivo` si no interseca pero está en un archivo cambiado, o `desconocido` cuando hay borrados puros o análisis incompleto. Las coincidencias directas se priorizan antes de aplicar `--limit`; `candidate_index` conserva el índice original para consultar contexto. La clasificación es sintáctica y no demuestra impacto ni ausencia de impacto.

El informe staged incluye `base_commit`, el commit usado como base del diff (`null` si el repositorio aún no tiene commits). Heimdall fija esa base al consultar cambios y comprueba al finalizar que tanto `HEAD` como el índice sigan coincidiendo. Estas comprobaciones detectan cambios persistentes durante la consulta, pero no hacen atómica la lectura.

En el informe staged, `pagination.kind` es `filtrado_priorizado`: los índices originales de candidatos se conservan en `candidate_index`, pero el orden de presentación prioriza la relación con el cambio y no corresponde a una página ordinaria de `audit`.

Los candidatos de igual nombre excluyen solo pares `expect`/`actual` convencionales inferidos con el mismo paquete y módulo, `commonMain` y otro source set `*Main`. Los homónimos fuera de esa situación siguen apareciendo como candidatos. Incluso una pareja inferida puede requerir comprobar la configuración real de KMP.
