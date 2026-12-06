# Changelog

## Sin publicar

- Documentado el estado verificable del plan de revisión, sus pruebas y las limitaciones de evaluación.

- La exclusión de parejas expect/actual en candidatos de nombre igual se limita a casos convencionales inferidos; la versión de captura pasa a 17.

- La preparación de métricas puede verificar preguntas y árbol Git contra ambas condiciones del benchmark.

- Registrado un control experimental con auditoría añadida, incluyendo métricas pareadas y casos pendientes.

- Añadido control experimental que entrega resultados de auditoría obligatoriamente al revisor local.

- Registrado un ensayo exploratorio del corpus ampliado con selección de auditoría y respuestas pendientes.

- Añadido adaptador experimental que descubre módulos de auditoría en lugar de fijar sus nombres.

- Añadida comprobación del corpus ampliado para candidatos entre módulos, variantes editables y usos sintácticos directos.

- Composables de una línea con cuerpo exacto y estructura igual pueden aparecer como candidatos entre módulos; la captura pasa a versión 16.

- Añadido corpus sintético ampliado para evaluar reutilización entre módulos, contratos y llamadas directas, con etiquetas pendientes.

- Registrado un ensayo local de selección de herramienta con modelo 1,5B y casos pendientes explícitos.

- La evaluación aislada admite un límite de memoria configurable y lo registra en sus resultados.

- La revisión staged calcula candidatos una vez por módulo antes de filtrar y priorizar, sin reconstruirlos por página.

- Las capturas de commit y staging leen blobs mediante un proceso Git por lote, con comprobación de integridad del protocolo.

- La revisión staged fija y registra el commit base del diff y comprueba si HEAD cambia durante la consulta.

- La revisión staged prioriza candidatos relacionados con declaraciones modificadas y señala incertidumbre ante borrados o análisis incompleto.

- La revisión staged identifica declaraciones que intersecan líneas añadidas o modificadas; la versión de captura pasa a 15.

- Añadida exportación sin etiquetas y comparación de revisión independiente para el corpus de evaluación.

- Documentado un ensayo de selección limitada de herramienta por un modelo local, con sus decisiones por caso.

- Registrado un segundo ensayo local con informes compactos y contexto acotado, manteniendo explícitas sus limitaciones.

- Documentado un ensayo exploratorio local con modelo pequeño, incluyendo resultados y límites metodológicos.

- Verificada la recuperación de candidatos staged situados después de los primeros cien resultados.

- La revisión staged filtra todas las páginas antes de limitar resultados y comunica cuántos candidatos cambiados existen.

- Los candidatos Compose pequeños combinan estructura sintáctica y líneas del cuerpo; la versión de captura pasa a 14.

- Añadido ejecutor Rust de evaluación en contenedores sin red y corpus KMP sintético con etiquetas independientes aún pendientes.

- Indexados source sets convencionales, relaciones expect/actual inferidas y serialización observada en domain; la versión de captura pasa a 13.

- Añadidas revisión y consulta de candidatos desde blobs staged, con detección de índice obsoleto y aviso de truncamientos.

- `candidate-context` admite caché personalizada e incluye reglas por ruta y usos sintácticos acotados.

- Deduplicados pares inversos y añadida detección léxica de composables pequeños con motivo de coincidencia; la versión de captura cambia a 12.

- Documentada una comparación exploratoria de dos revisores y las limitaciones observadas en las señales automáticas.

- Añadido corpus sintético inicial de cuatro casos y plantilla de evaluación sin predicciones; aún no constituye una medición comparativa.

- Añadido `candidate-context` para obtener fragmentos locales acotados de señales y candidatos por módulo y captura, con verificación de cambios antes y después.

- Los paquetes indican origen y páginas ausentes de señales y candidatos; el orden de similitudes desempata por ubicación y la versión de captura pasa a 11, por lo que hay que regenerar cachés y paquetes anteriores.

- La consolidación de revisiones puede contrastar paquetes por módulo, rechazar rutas ajenas y calcular cobertura declarada y archivos pendientes.

- La extracción automática para Gemini admite exclusiones por proyecto y rechaza patrones de posibles credenciales; vuelve a comprobar la política antes del envío.

- Añadido comando de evaluación para comparar resultados etiquetados, incluyendo cobertura y casos pareados.

- GPUI incluye búsqueda global de componentes por nombre, módulo o ruta para proyectos abiertos.

- Añadidos filtros globales de componentes por nombre/ruta y tipo; GPUI filtra por tipo antes de paginar en proyectos abiertos.

- El catálogo muestra coincidencias de llamadas directas por nombre, con ubicaciones y límites explícitos.

- El catálogo Compose incluye firma sintáctica y visibilidad declarada; GPUI muestra una ficha al seleccionar un componente.

- GPUI permite seleccionar un proyecto, ejecutar la auditoría en segundo plano y paginar componentes con comprobación de captura.

- Gemini Decisions puede preparar candidatos de similitud desde una auditoría local y rechaza capturas desactualizadas antes del envío.

- Añadido piloto experimental CLI de Gemini Decisions con vista previa, autorización explícita y sugerencias sin calibrar.

- Añadido catálogo paginado de declaraciones Compose y filtros de componentes en el prototipo GPUI.

- La interfaz permite abrir y recargar informes, y explica cuándo el archivo está vacío o incompleto.

- Añadido prototipo GPUI independiente para visualizar informes de auditoría y módulos.

- Separados los comandos de paquetes y consolidación, y las búsquedas de candidatos por nombre y similitud.

- Separados los módulos de análisis, caché, unidades, progreso y Gradle; la CLI separa argumentos y búsquedas.

- El análisis estático identifica declaraciones literales de builds incluidos sin ejecutar Gradle.

- Añadida captura de staging y protocolo inicial versionado para paquetes y resultados de revisión.

- Las capturas de commit leen blobs Git y la identidad del análisis incluye perfil y versión del analizador.
- Tree-sitter extrae declaraciones Kotlin y SQLite evita reemplazar registros sin cambios.

- La caché de auditoría usa SQLite transaccional y actualizaciones por registro; Tree-sitter Kotlin extrae declaraciones y señala errores de análisis.

- Iniciada la separación en un workspace Rust con crates de CLI, núcleo y adaptadores; el motor existente permanece en el adaptador.

- Añadidas guía de contribución, plantillas para incidencias y pull requests, configuración de editor y CI para Rust.

- Rediseñada la portada del repositorio y añadida una guía de uso independiente.

- Añadida auditoría experimental de un commit mediante una captura temporal de `git archive`, con limitaciones documentadas.

- Añadida integración opcional de un grafo Gradle en `audit`, con comprobación de la raíz.
- Añadido `gradle-graph` para consultar dependencias declaradas después de evaluar plugins y builds Gradle; comando explícito con opción offline.
- Añadidos casos de regresión para agrupar señales y reconocer referencias Gradle directas.
- Documentados límites, efectos y comprobación en Jukskani.

- Publicación inicial de Heimdall: herramientas Rust para preparar revisiones, buscar declaraciones e inventariar proyectos KMP por módulo.
- Auditoría incremental con señales heurísticas, candidatos de similitud, perfil de ejemplo y seguimiento de cobertura declarada.
- Limitaciones: el grafo Gradle es parcial, la revisión semántica requiere un agente externo y las capturas del árbol de trabajo no son atómicas.
