# Corpus controlado ampliado

Versión separada del corpus inicial: conserva sus seis preguntas y añade cuatro sobre componentes entre módulos, diferencias de interacción y llamadas directas. Usa estructura KMP sintética; no es una aplicación compilable. Las diez etiquetas son preliminares y requieren validación independiente. Los identificadores no expresan la respuesta, aunque las preguntas guían la búsqueda.

Se usa con el mismo ejecutor de [evaluación aislada](../controlled/README.md), pasando `--dataset benchmarks/controlled_extended`. Para revisión humana sin etiquetas, genera una carpeta nueva con `benchmark-export-review`; no entregues el repositorio original ni `reference.json` a quien revise. Todos los archivos se añaden al índice Git, como en el corpus inicial. La ampliación no modifica los resultados históricos y aún no se ha ejecutado contra un agente.

Una prueba automatizada comprueba que el detector presente `ProfileStatus` y `StatusPill` como candidatos, no agrupe `StatusEditor` con ellos y registre la coincidencia sintáctica de su llamada desde `ProfileScreen`. Esta verificación cubre esos ejemplos concretos; no valida las diez etiquetas ni demuestra precisión general.

El adaptador experimental `reviewers/qwen_discovery` descubre los módulos mediante una auditoría general cuando el modelo elige `AUDIT`, consulta hasta diez elementos por lista para cada módulo y reutiliza el resultado durante esa ejecución. Rechaza un inventario de módulos truncado o capturas distintas. La selección sigue siendo binaria y la salida resumida puede estar truncada; no es un agente general. Se comprobó la ruta de descubrimiento con un revisor simulado que pidió `AUDIT` para todos los casos; esa verificación no mide calidad del modelo.

`reviewers/qwen_forced` es un control experimental que siempre añade la auditoría resumida en la condición asistida. No simula una elección autónoma: sirve para estudiar el efecto de entregar ese contexto cuando el revisor de elección binaria decide no usarlo. Sus límites de módulos y listas son los mismos que en `qwen_discovery`.
