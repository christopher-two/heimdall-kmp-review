# 0001: Grafo de dependencias Gradle

Estado: implementado como consulta explícita y entrada opcional de audit; falta vincularlo a una captura inmutable.

El análisis estático de `audit` no ve las dependencias aplicadas por plugins de convenciones. `gradle-graph` ejecuta el wrapper del repositorio con un init script, desactiva la configuration cache y recopila declaraciones `ProjectDependency` después de evaluar los proyectos del build raíz. No resuelve artefactos ni identifica la línea fuente, y no incluye automáticamente los builds incluidos. Las configuraciones pueden repetir la misma relación; deben conservarse para saber dónde se declaró. Las dependencias condicionales solo reflejan la configuración ejecutada.

Se separó este comando del análisis estático: Gradle ejecuta código del proyecto, puede escribir archivos, iniciar procesos o acceder a la red. `--offline` impide que Gradle descargue dependencias, pero no restringe el código arbitrario del build. Emplearlo solo en proyectos de confianza.

Validación: ejecución offline en Jukskani con Gradle ya configurado; se observaron 70 proyectos y 50 declaraciones en composeApp. El init script también se ejecutó en un build incluido, por lo que la herramienta selecciona el resultado cuya raíz coincide con el repositorio objetivo. Esta comprobación no cubre todas las versiones de Gradle ni todos los plugins.

`audit --gradle-graph ARCHIVO` valida la raíz del proyecto y expone las dependencias evaluadas junto a las referencias estáticas. El archivo no está vinculado criptográficamente al snapshot del audit, por lo que puede quedar obsoleto. En Jukskani la unidad composeApp mostró 50 declaraciones evaluadas y seis referencias directas estáticas.
