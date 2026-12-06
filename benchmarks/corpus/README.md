# Corpus sintético inicial

Cuatro casos mínimos, escritos para este proyecto, cubren duplicación evidente de componentes, nombres iguales con responsabilidades distintas, serialización en `domain` y la pareja KMP `expect`/`actual`. Son fragmentos de lectura: no forman una aplicación compilable y no incluyen dependencias. Las etiquetas y su justificación están en `reference.json`; `evaluation.json` es una plantilla compatible con `kmp-review evaluate`.

La pregunta exacta forma parte de cada etiqueta. Por ejemplo, detectar serialización en domain no demuestra incumplimiento arquitectónico sin una regla aplicable. Estas son referencias iniciales construidas junto al corpus, todavía no validadas de forma independiente ni representativas de proyectos reales. No se han ejecutado agentes y las predicciones son `null`.

Para una comparación posterior, prepara un entorno aislado por condición con los mismos archivos y preguntas, sin exponer `reference.json`, `evaluation.json` ni las etiquetas al revisor. Ejecuta el mismo modelo, configuración y tarea una vez sin herramientas Heimdall y otra con ellas; registra versión, captura, tiempo, uso y limitaciones. Asigna por separado cada respuesta a `baseline` o `heimdall` en una copia de la plantilla y calcula:

```sh
cargo run -p kmp-review -- evaluate --input /ruta/privada/resultados.json
```

No reutilices esta plantilla con predicciones inventadas. Evita dar acceso al repositorio original durante la revisión si se pretende ocultar las etiquetas. El evaluador no automatiza el aislamiento, la ejecución, la medición de recursos ni verifica las respuestas. Cuatro casos sirven para comprobar el flujo, no para inferir precisión general o ahorro de tokens.
