# 0002: Workspace Rust

Estado: primera etapa, estructura incompleta.

Se separan `kmp-review` (interfaz de comandos), `heimdall-core` (tipos y contratos independientes de infraestructura) y `heimdall-adapters` (Git, archivos y análisis actual). La dependencia apunta desde la CLI hacia adaptadores y desde adaptadores hacia el núcleo. El binario sigue llamándose `kmp-review`.

La auditoría separa almacenamiento, análisis, construcción de unidades, progreso y consulta Gradle. Las capturas de commit y staging usan el contrato `Snapshot`; el árbol de trabajo aún utiliza el flujo anterior. La división física no proporciona por sí sola el análisis sintáctico de declaraciones, ni los contratos JSON nuevos. Se conservará esta distinción en el roadmap hasta implementar y verificar cada parte.

La caché de auditoría guarda registros serializados en SQLite dentro de una transacción. La ejecución aún carga los registros para construir el informe; actualiza únicamente los registros que cambiaron y elimina los ausentes. Tree-sitter extrae declaraciones y señala errores de parseo; la similitud todavía compara líneas y los imports y dependencias usan heurísticas.

La CLI mantiene el despacho en `main` y separa argumentos, búsquedas y revisión. La construcción de unidades delega la búsqueda de candidatos por nombre y similitud a funciones específicas. Las salidas y las reglas de clasificación se conservan.
