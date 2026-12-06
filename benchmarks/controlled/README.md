# Evaluación aislada

Este corpus contiene seis preguntas de referencia inicial y un proyecto con rutas KMP convencionales, composables, funciones distintas, serialización, expect/actual y archivos añadidos al índice Git. Es sintético y no es una aplicación compilable. Las etiquetas en `reference.json` requieren validación independiente; no son una referencia certificada.

El ejecutor `benchmark-run` es Rust y emplea Docker. Crea dos copias idénticas con todos sus archivos staged, monta solo `project` y `tasks.json` (nunca `reference.json`), desactiva red, monta archivos de solo lectura y limita cada contenedor a 1 CPU, 1 GiB de memoria y 128 procesos. Solo en la condición asistida monta Heimdall y define `HEIMDALL_CLI=/opt/heimdall`. Usa el mismo paquete y binario del revisor en ambas condiciones. Para construir la imagen se necesita red; las ejecuciones del revisor no la tienen:

```sh
docker build -t heimdall-eval:local benchmarks/controlled/image
cargo build -p kmp-review --release
./target/release/kmp-review benchmark-run --dataset benchmarks/controlled \
  --reviewer-dir /ruta/al/paquete --heimdall ./target/release/kmp-review > /tmp/heimdall-run.json
./target/release/kmp-review benchmark-prepare-evaluation --run /tmp/heimdall-run.json \
  --reference benchmarks/controlled/reference.json > /tmp/heimdall-evaluation.json
./target/release/kmp-review evaluate --input /tmp/heimdall-evaluation.json
```

El paquete debe contener un ejecutable `review` y todos los archivos de modelo necesarios. Se llama como `/reviewer/review /work /tasks.json`; debe leer las tareas y emitir exclusivamente JSON de la forma `{"answers":[{"id":"case_001","answer":true},...]}`. Cada id debe aparecer una vez con `true`, `false` o `null`; opcionalmente puede incluir `usage`, informado por el propio revisor. El binario y sus dependencias deben funcionar en la imagen Debian y dentro de los límites del contenedor. Un revisor que dependa de una API remota no puede funcionar con esta red desactivada. No hay un revisor/modelo local incluido en este repositorio.

La salida registra la identidad del árbol Git, imagen, ejecutables y preguntas; la huella del ejecutable no cubre otros archivos del paquete o modelo. Guarda respuestas y recursos declarados por condición, tiempo total con inicio de Docker y memoria máxima indicada por `/usr/bin/time`, que puede no incluir todos los procesos descendientes. Guarda además un informe independiente del detector, con hasta 100 elementos por lista y sin interpretar la referencia. Tokens y costes desconocidos permanecen nulos; el programa no los calcula. Orden fijo baseline/asistido, carga del equipo, tamaño limitado y etiquetas no validadas impiden generalizar. Para una evaluación rigurosa se necesitan validación independiente, más casos, repeticiones y registro de configuración exacta y versión del modelo.

Se usó un revisor de prueba que respondió `null` a todo para verificar la canalización y el aislamiento; no es una comparación entre agentes. Ver [resultado de integración](../results/2026-12-06-controlled-pipeline.md).
