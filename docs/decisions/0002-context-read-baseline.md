# Lecturas de candidate-context: medición inicial

Antes de optimizar se midió `candidate-context` compilado en modo dev en el corpus sintético de la comparación anterior (cuatro módulos, siete archivos Kotlin), con auditoría previa y caché predeterminada. La consulta valida dos veces el inventario y contenido; no se cambiaron esas garantías.

En una ejecución local con `/usr/bin/time` y `strace -c -e trace=openat,read` se observaron 33 llamadas `openat`, 69 `read`, 0,01 segundos y 12 912 KiB de RSS máximo informado para el proceso instrumentado. Incluye bibliotecas, SQLite, Git y sobrecarga de trazado; no son lecturas exclusivas de archivos Kotlin ni resultados representativos de proyectos grandes. Una sola ejecución no permite comparar rendimiento o afirmar ahorro. Se requieren mediciones repetidas de proyectos representativos antes de optimizar.

## Lectura de blobs staged por lote

En un repositorio temporal con 150 archivos Kotlin y un build, `strace -f -c -e trace=process` sobre `audit --staged --limit 1` observó 156 llamadas `clone3` antes y 6 después de sustituir los procesos `git cat-file blob` por un solo `git cat-file --batch`. Ambas observaciones son una ejecución instrumentada en modo dev; incluyen procesos Git de inventario y materialización. No miden el tiempo real de un proyecto grande ni prueban mejoras de memoria. Los blobs se leen secuencialmente y se comprueban identificador, tipo y tamaño; se rechazan respuestas incompatibles.
