# Ensayo local con informe compacto — 6 de diciembre de 2026

Se repitieron las seis preguntas sintéticas con el mismo modelo Qwen2.5-Coder-0.5B-Instruct Q4_K_M, imagen, límites de CPU y memoria y orden de condiciones del ensayo anterior. El adaptador `qwen_compact` conservó los archivos completos en ambas condiciones y añadió solo señales y candidatos de las dos unidades a la condición asistida. Además, fijó el contexto del modelo a 4096 tokens. Sigue sin ser un agente autónomo y recarga el modelo para cada pregunta.

Ambas condiciones respondieron sí a todas las preguntas: frente a las etiquetas preliminares son tres aciertos y tres falsos positivos por condición. Tiempo total con Docker: 36,723 s y 66,296 s; RSS máximo declarado por `time`: 672 608 y 672 800 KiB, respectivamente. Los datos están en [JSON](2026-12-06-compact-model-run.json). No se midieron tokens ni costes.

El ensayo anterior usó informes completos y un contexto no fijado, por lo que no se puede atribuir la diferencia de tiempo o memoria exclusivamente a la compactación. Es una sola ejecución, las etiquetas no tienen validación independiente y el revisor no decide qué herramientas consultar. No demuestra una ventaja general ni sustituye una evaluación de un agente real con herramientas selectivas.
