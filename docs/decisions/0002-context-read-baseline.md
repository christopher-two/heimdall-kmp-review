# Lecturas de candidate-context: medición inicial

Antes de optimizar se midió `candidate-context` compilado en modo dev en el corpus sintético de la comparación anterior (cuatro módulos, siete archivos Kotlin), con auditoría previa y caché predeterminada. La consulta valida dos veces el inventario y contenido; no se cambiaron esas garantías.

En una ejecución local con `/usr/bin/time` y `strace -c -e trace=openat,read` se observaron 33 llamadas `openat`, 69 `read`, 0,01 segundos y 12 912 KiB de RSS máximo informado para el proceso instrumentado. Incluye bibliotecas, SQLite, Git y sobrecarga de trazado; no son lecturas exclusivas de archivos Kotlin ni resultados representativos de proyectos grandes. Una sola ejecución no permite comparar rendimiento o afirmar ahorro. Se requieren mediciones repetidas de proyectos representativos antes de optimizar.
