# Evaluación aislada

Este corpus contiene seis preguntas de referencia inicial y un proyecto con rutas KMP convencionales, composables, funciones distintas, serialización, expect/actual y archivos añadidos al índice Git. Es sintético y no es una aplicación compilable. Las etiquetas en `reference.json` requieren validación independiente; no son una referencia certificada.

El ejecutor `benchmark-run` es Rust y emplea Docker. Crea dos copias idénticas con todos sus archivos staged, monta solo `project` y `tasks.json` (nunca `reference.json`), desactiva red, monta archivos de solo lectura y limita cada contenedor a 1 CPU, 1024 MiB de memoria por defecto y 128 procesos. Solo en la condición asistida monta Heimdall y define `HEIMDALL_CLI=/opt/heimdall`. Usa el mismo paquete y binario del revisor en ambas condiciones. Para construir la imagen se necesita red; las ejecuciones del revisor no la tienen:

```sh
docker build -t heimdall-eval:local benchmarks/controlled/image
cargo build -p kmp-review --release
./target/release/kmp-review benchmark-run --dataset benchmarks/controlled \
  --reviewer-dir /ruta/al/paquete --heimdall ./target/release/kmp-review > /tmp/heimdall-run.json
./target/release/kmp-review benchmark-prepare-evaluation --run /tmp/heimdall-run.json \
  --reference benchmarks/controlled/reference.json --dataset benchmarks/controlled > /tmp/heimdall-evaluation.json
./target/release/kmp-review evaluate --input /tmp/heimdall-evaluation.json
```

Para cambiar el límite de memoria de ambas condiciones y el detector, añade `--memory-mib N` (entre 256 y 65536); el valor aplicado queda en `memory_limit_mib` del informe. Ajustarlo no garantiza que el modelo quepa ni mide toda la memoria de procesos descendientes.

El paquete debe contener un ejecutable `review` y todos los archivos de modelo necesarios. Se llama como `/reviewer/review /work /tasks.json`; debe leer las tareas y emitir exclusivamente JSON de la forma `{"answers":[{"id":"case_001","answer":true},...]}`. Cada id debe aparecer una vez con `true`, `false` o `null`; opcionalmente puede incluir `usage`, informado por el propio revisor. El binario y sus dependencias deben funcionar en la imagen Debian y dentro de los límites del contenedor. Un revisor que dependa de una API remota no puede funcionar con esta red desactivada. No hay un revisor/modelo local incluido en este repositorio.

La salida registra la identidad del árbol Git, imagen, ejecutables y preguntas; la huella del ejecutable no cubre otros archivos del paquete o modelo. Guarda respuestas y recursos declarados por condición, tiempo total con inicio de Docker y memoria máxima indicada por `/usr/bin/time`, que puede no incluir todos los procesos descendientes. Guarda además un informe independiente del detector, con hasta 100 elementos por lista y sin interpretar la referencia. Tokens y costes desconocidos permanecen nulos; el programa no los calcula. Orden fijo baseline/asistido, carga del equipo, tamaño limitado y etiquetas no validadas impiden generalizar. Para una evaluación rigurosa se necesitan validación independiente, más casos, repeticiones y registro de configuración exacta y versión del modelo.

Se usó un revisor de prueba que respondió `null` a todo para verificar la canalización y el aislamiento; no es una comparación entre agentes. Ver [resultado de integración](../results/2026-12-06-controlled-pipeline.md).

## Revisión independiente de referencias

Genera un paquete en una carpeta nueva y entrega únicamente esa carpeta a la persona revisora:

```sh
kmp-review benchmark-export-review --dataset benchmarks/controlled --output /tmp/heimdall-revision-independiente
kmp-review benchmark-compare-review --reference benchmarks/controlled/reference.json --review /ruta/recibida/review.json
```

El paquete contiene proyecto, preguntas y plantilla con respuestas vacías; no incluye referencias ni resultados anteriores. El proyecto exportado tiene todos los archivos en staging, igual que en el benchmark. La persona revisora debe responder sin acceder al repositorio original ni a las etiquetas, y aportar rutas y líneas. La comparación muestra coincidencias, desacuerdos y pendientes sin alterar las etiquetas. La independencia y la validez de la evidencia requieren comprobación humana; este comando no las certifica. La exportación no reemplaza carpetas existentes y rechaza symlinks y metadatos Git previos del proyecto de entrada.

Al preparar métricas, `--dataset` contrasta el SHA-256 de las preguntas y el árbol Git del proyecto con ambas condiciones registradas. Un corpus diferente o una ejecución antigua sin esas huellas se rechaza. Si se omite la opción se mantiene compatibilidad, pero se advierte que el corpus no se verificó; esto tampoco autentica las etiquetas ni certifica la revisión independiente.
