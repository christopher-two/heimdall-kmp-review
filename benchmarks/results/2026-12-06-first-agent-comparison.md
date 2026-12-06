# Comparación exploratoria de revisores — 6 de diciembre de 2026

## Diseño

Dos subagentes independientes, con el mismo modelo heredado, recibieron las mismas cuatro preguntas y copias de los fragmentos del corpus. Uno usó lectura de archivos sin Heimdall; el otro empleó `kmp-review find` y lectura directa. Los archivos de respuestas no se copiaron a esos directorios. Se registraron las respuestas iniciales antes de pedir una investigación adicional con `audit` y `candidate-context`.

Esta prueba **no fue ciega rigurosamente**: los nombres de algunos directorios daban pistas sobre la respuesta y los procesos podían acceder al mismo sistema de archivos; el aislamiento se basó en instrucciones, no en permisos. Las referencias fueron preparadas junto al corpus y no validadas por evaluadores independientes. Los ejemplos no forman un proyecto compilable y no imitan los source sets de un proyecto KMP real. El tamaño es demasiado pequeño para generalizar. No se midieron tokens, coste ni tiempo total; no se puede concluir que Heimdall ahorre recursos ni que mejore la precisión. Los dos revisores conocían de antemano los archivos y las preguntas.

## Resultados iniciales

Ambos respondieron las cuatro preguntas conforme a la referencia: tarjeta duplicada, sí; responsabilidades de cuenta y conectividad, distintas; dependencia de serialización en el paquete domain, sí; par expect/actual como duplicación accidental, no. Los datos están en [resultados en JSON](2026-12-06-first-agent-comparison.json), compatibles con `kmp-review evaluate`. No debe interpretarse 4/4 como una medición de precisión general.

En esta fase el revisor con Heimdall usó `find` para localizar símbolos y `rg` para contrastar cuerpos e imports; no había usado `audit` ni `candidate-context` al dar sus respuestas. Por tanto el acierto del revisor no demuestra que las señales automáticas hayan detectado los casos.

## Inspección posterior de la herramienta

Se consultó `audit --module` para cada módulo; los resultados se contrastaron de nuevo con la CLI:

- `duplicate_card`: inventarió ambos componentes, pero produjo cero candidatos de similitud o de nombre igual. Una oportunidad obvia de reutilización no apareció como candidato.
- `distinct_responsibilities`: produjo dos candidatos de nombre igual, A→B y B→A, para el mismo par, aunque sus responsabilidades son distintas. Son candidatos, no hallazgos; el contexto permite distinguirlos.
- `domain_wire_dto`: cero señales de serialización. La estructura sintética usa un módulo `domain_wire_dto` y un paquete `sample.domain`, no un módulo Gradle literalmente llamado `domain`; esto no prueba que falle en todas las estructuras reales de domain.
- `expect_actual`: cero candidatos; en este caso evitó señalar el par como duplicación, pero no mostró una relación expect/actual explícita. Los source sets aparecen como `null`, coherente con que los fragmentos no usan directorios KMP convencionales.

El revisor solicitó contexto para uno de los pares `same-name`: los fragmentos permitieron comparar paquetes y condiciones. Primero falló porque había auditado con `--cache-dir` y `candidate-context` requiere la caché predeterminada; repetir la auditoría con esa caché resolvió el problema. `XDG_CACHE_HOME` no modifica la ubicación predeterminada actual.

## Prioridades sugeridas

1. Mejorar la detección de componentes pequeños equivalentes, manteniendo la salida como candidatos y midiendo falsos positivos.
2. Deduplicar pares inversos por ubicaciones y distinguir semejanza sintáctica de responsabilidad funcional.
3. Probar convenciones reales de domain y hacer explícita la procedencia de las señales; detectar serialización no implica una infracción sin una regla aplicable.
4. Incorporar metadatos de source sets y relaciones expect/actual en proyectos estructurados de forma realista, sin suponer que ausencia de candidato equivale a una clasificación.
5. Permitir elegir la misma caché en `candidate-context` y `audit`, y documentar su ubicación.
6. Crear más casos neutrales sin nombres reveladores, con etiquetas verificadas independientemente, aislamiento real de referencias y mediciones observables. Registrar por separado la comparación de revisores y la cobertura del detector.
