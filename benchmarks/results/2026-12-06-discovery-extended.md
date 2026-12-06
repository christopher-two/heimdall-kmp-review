# Ensayo exploratorio con corpus ampliado — 6 de diciembre de 2026

Se ejecutaron las diez preguntas del corpus ampliado con Qwen2.5-Coder-1.5B-Instruct Q4_K_M, sin red, una CPU y límite de 3072 MiB. El adaptador `qwen_discovery` permite elegir `AUDIT` o `SKIP`; si se elige auditoría descubre los módulos, limita sus listas y reutiliza los informes. No es un agente general y el revisor recibe todos los archivos en ambas condiciones.

El modelo eligió `SKIP` en los diez casos. Las respuestas fueron idénticas en las dos condiciones: cinco `true` y cinco `null`. Frente a etiquetas preliminares sin validación independiente, cuatro respuestas coinciden y una discrepa (`case_008`); las cinco restantes están pendientes. El valor de recall sobre casos revisados no mide cobertura del corpus completo. La auditoría del detector que el harness ejecuta por separado no fue enviada al modelo que eligió SKIP.

Los tiempos con arranque de Docker fueron 184,590 s y 223,568 s; el RSS máximo comunicado por `time` fue 1 962 368 y 1 962 448 KiB. Se ejecutó primero la condición base, cada pregunta recarga el modelo y la condición asistida realiza inferencias adicionales para decidir si llamar la herramienta. No se midieron tokens ni costes. Son resultados de una sola ejecución, no una medición general de ahorro ni una comparación estadística.

La [salida JSON](2026-12-06-discovery-extended.json) conserva respuestas, selección de herramienta, cobertura del detector y huellas; la [entrada de evaluación](2026-12-06-discovery-extended-evaluation.json) conserva las respuestas pendientes. Pesos y versión de llama.cpp son los del [ensayo 1,5B anterior](2026-12-06-tool-choice-1.5b.md). Las etiquetas y el corpus siguen pendientes de revisión independiente.
