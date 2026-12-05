# Plan de desarrollo

Heimdall ayuda a revisar arquitectura y código Kotlin Multiplatform. Las señales automáticas requieren confirmación con evidencia.

## Pendiente, en orden

1. [~] Grafo Gradle: consulta explícita del build raíz implementada; integración opcional en audit implementada; faltan builds incluidos, trazabilidad, transitivas y vinculación al snapshot.
2. [~] Crear casos reproducibles para medir cobertura, precisión y regresiones: primeros casos de señales y dependencias añadidos; falta batería de duplicados y medición.
3. [ ] Mejorar análisis de Kotlin, Compose y candidatos de reutilización.
4. [ ] Entregar contexto relevante y limitado con cada candidato.
5. [ ] Coordinar revisiones y consolidar hallazgos y cobertura.
6. [~] Auditoría experimental de commit mediante git archive; faltan captura completa, staging, rangos, PR e identidad vinculada a reglas.

Cada cambio debe describir su alcance, verificación y limitaciones en `docs/` y `CHANGELOG.md`.
