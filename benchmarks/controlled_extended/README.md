# Corpus controlado ampliado

Versión separada del corpus inicial: conserva sus seis preguntas y añade cuatro sobre componentes entre módulos, diferencias de interacción y llamadas directas. Usa estructura KMP sintética; no es una aplicación compilable. Las diez etiquetas son preliminares y requieren validación independiente. Los identificadores no expresan la respuesta, aunque las preguntas guían la búsqueda.

Se usa con el mismo ejecutor de [evaluación aislada](../controlled/README.md), pasando `--dataset benchmarks/controlled_extended`. Para revisión humana sin etiquetas, genera una carpeta nueva con `benchmark-export-review`; no entregues el repositorio original ni `reference.json` a quien revise. Todos los archivos se añaden al índice Git, como en el corpus inicial. La ampliación no modifica los resultados históricos y aún no se ha ejecutado contra un agente.
