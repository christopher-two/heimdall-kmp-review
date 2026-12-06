# Plan de desarrollo

Heimdall ayuda a revisar arquitectura y código Kotlin Multiplatform. Las señales automáticas requieren confirmación con evidencia.

## Pendiente, en orden

1. [~] Grafo Gradle: consulta explícita del build raíz implementada; integración opcional en audit implementada; faltan builds incluidos, trazabilidad, transitivas y vinculación al snapshot.
2. [~] Crear casos reproducibles para medir cobertura, precisión y regresiones: comando de métricas sobre etiquetas añadido; faltan corpus representativo, ejecución comparativa de agentes y medición de recursos.
3. [ ] Mejorar análisis de Kotlin, Compose y candidatos de reutilización.
4. [~] Paquetes indican origen y páginas ausentes; consulta acotada por candidato del árbol de trabajo vinculada a la captura; faltan capturas Git, más contexto semántico y medición de eficiencia.
5. [~] Consolidar revisiones y cobertura declarada contra paquetes por módulo; faltan asignaciones, deduplicación y validación de evidencia.
6. [~] Auditoría experimental de commit mediante blobs Git e identidad vinculada al perfil; staging disponible; faltan submódulos, enlaces simbólicos, rangos y PR.

Cada cambio debe describir su alcance, verificación y limitaciones en `docs/` y `CHANGELOG.md`.

## Refactor del workspace

- [~] Separar CLI, núcleo y adaptadores: motor separado por responsabilidades; quedan mejoras de contratos, pruebas y separación de presentación.
- [ ] Capturas de commit usan el contrato común; ampliar a staging y árbol de trabajo. SQLite actualiza registros y Tree-sitter extrae declaraciones; faltan consultas selectivas y cobertura sintáctica.
- [ ] Implementar contratos JSON versionados, perfiles, coordinación y medición definidos en el plan.

- [~] Protocolo externo v1: paquetes y consolidación con inventarios implementados; faltan asignaciones, deduplicación y validación cruzada de evidencia.

## Interfaz de escritorio

- [~] Prototipo GPUI: visualiza métricas y módulos de un informe JSON.
- [ ] Gestión de proyectos y memorias, selección y ejecución de agentes externos.
- [ ] Catálogos de pantallas y componentes y grafo de inyección de dependencias sustentados por datos del analizador.
- [ ] Revisar accesibilidad, ventanas pequeñas y rendimiento en proyectos grandes.

## Gemini Decisions

- [~] Contratos, vista previa y transporte explícito de piloto; extracción limitada de pares desde índice incorporada; faltan interfaz gráfica, control de coste, caché y evaluación.
