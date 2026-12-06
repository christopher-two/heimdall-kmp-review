# Evaluación del revisor

`kmp-review evaluate --input /ruta/casos.json` calcula precisión, recall sobre casos revisados y matriz de confusión para dos grupos de resultados etiquetados manualmente. El archivo es una lista de casos con identificador único, `expected` (etiqueta de referencia), `baseline` y `heimdall` (decisiones booleanas o `null` si no se revisaron). Un `null` cuenta como pendiente, nunca como negativo.

El resultado incluye métricas de cada grupo y una comparación `paired_*` limitada a los casos revisados por ambos. `precision` o `recall_reviewed` son `null` cuando no existe denominador. Comparar cifras sobre conjuntos distintos puede ser engañoso; usa el grupo pareado y revisa cuántos casos quedaron pendientes. El comando no ejecuta agentes, no verifica etiquetas ni mide tokens, coste o tiempo.

Para una evaluación real, prepara cambios sintéticos y una referencia revisada por personas. Usa el mismo modelo y la misma tarea en dos condiciones: con las herramientas locales de Heimdall y sin ellas. Registra cada decisión y el tiempo, tokens y coste por separado; conserva versiones y captura para repetir el experimento. No extraigas datos privados para compartirlos. El [ejemplo](examples/evaluation.json) es una plantilla sin predicciones y no demuestra precisión.

Hay un [corpus sintético inicial](../benchmarks/corpus/README.md) con cuatro casos y una plantilla ejecutable. Sus etiquetas son propuestas iniciales sin validación independiente, y todas las predicciones están pendientes. Es útil para preparar y comprobar el flujo; su tamaño no permite estimar la precisión o eficiencia de Heimdall. La comparación y el aislamiento de etiquetas todavía deben hacerse por separado.

Se documentó una [primera comparación exploratoria](../benchmarks/results/2026-12-06-first-agent-comparison.md), con limitaciones de cegamiento y sin medición de recursos. También se inspeccionó por separado la salida del detector.

La [evaluación aislada](../benchmarks/controlled/README.md) incluye un ejecutor Rust con contenedores sin red, corpus separado y referencias no montadas. Se verificó con un revisor simulado; sigue pendiente una ejecución con modelo local y la validación independiente de etiquetas.

Se realizó un [ensayo local exploratorio con modelo pequeño](../benchmarks/results/2026-12-06-local-model-run.md); el adaptador no es un agente autónomo y las etiquetas no están validadas.

Un [segundo ensayo exploratorio](../benchmarks/results/2026-12-06-compact-model-run.md) usa informes compactos y un contexto limitado; no demuestra causalidad ni sustituye la evaluación con un agente autónomo.

Un [ensayo de selección limitada](../benchmarks/results/2026-12-06-tool-choice-run.md) registra si el modelo decide llamar a `audit`; no constituye una evaluación de un agente general ni usa etiquetas validadas.

El [ensayo de selección con modelo 1,5B](../benchmarks/results/2026-12-06-tool-choice-1.5b.md) conserva respuestas desconocidas y documenta que el revisor no llamó la herramienta.

El [corpus ampliado](../benchmarks/controlled_extended/README.md) agrega cuatro casos entre módulos sin alterar los ensayos históricos; sus etiquetas siguen pendientes de revisión independiente.

El [ensayo ampliado](../benchmarks/results/2026-12-06-discovery-extended.md) registra diez preguntas y muestra que el revisor no consultó `audit`; no permite atribuir cambios a Heimdall.

El [control con auditoría añadida](../benchmarks/results/2026-12-06-forced-context.md) muestra resultados pareados y diferencias de cobertura; no evalúa selección autónoma ni usa etiquetas verificadas independientemente.
