# Piloto Gemini Decisions

El piloto de CLI es experimental y no forma parte de `audit`. Un archivo de entrada preparado manualmente contiene proyecto, snapshot y hasta 20 candidatos de las categorías `duplicate`, `component` o `architecture`. Cada `context` es texto enviado literalmente; revisa y elimina datos sensibles antes de usarlo. Ejemplo: [entrada sintética](examples/decisions.json).

```bash
cargo run -p kmp-review -- decisions-preview --input /ruta/entrada.json
```

La salida incluye el cuerpo exacto y `payload_sha256` (huella que también incluye la entrada completa, proyecto y snapshot). Para ejecutar una solicitud explícita, define `GEMINI_API_KEY` y `HEIMDALL_GEMINI_PROJECT` en el entorno y pasa esa huella con `--confirm` a `decisions-run --input /ruta/entrada.json`. El proyecto de entrada, el proyecto autorizado y `--repo` deben resolver a la misma ruta. La clave nunca debe escribirse en archivos del proyecto ni mostrarse en comandos compartidos.

La respuesta contiene puntuaciones `si`, `no` e `insuficiente`, confianza, uso comunicado por el proveedor y latencia. No se aplica un umbral, no se suprimen candidatos y no se genera un hallazgo. El contenido del archivo es no confiable y no puede garantizarse que el modelo ignore instrucciones incluidas en él.

**Limitaciones actuales:** las entradas manuales no se validan contra el índice; la extracción automática solo cubre similitudes del árbol de trabajo; no se detectan todos los secretos; no hay clasificación automática de pantalla, integración GPUI, límites de coste por tokens, persistencia, caché, calibración o medición comparativa. La interfaz no evita que un usuario envíe accidentalmente contenido sensible: inspecciona la vista previa completa. Google recibe el texto de los candidatos y lo trata según el plan contratado. No se ha realizado una llamada real durante el desarrollo.


## Candidatos de una auditoría local

```sh
cargo run -p kmp-review -- --repo /ruta/absoluta/proyecto audit --module core/ui
umask 077
cargo run -p kmp-review -- --repo /ruta/absoluta/proyecto decisions-candidates --module core/ui --limit 3 > /tmp/heimdall-candidatos.json
cargo run -p kmp-review -- decisions-preview --input /tmp/heimdall-candidatos.json
```

`decisions-candidates` usa la caché predeterminada de la última auditoría, comprueba sus huellas y prepara hasta diez pares de `similar_candidates`. Incluye hasta 30 líneas y 800 caracteres de cada declaración; puede no contener suficiente contexto. No envía datos. El archivo de entrada contiene fragmentos de código: guárdalo en una ubicación privada y elimínalo cuando ya no lo necesites.

Para excluir archivos o directorios de la extracción automática, crea `.heimdall/decisions-exclude` en el proyecto auditado. Cada línea contiene una ruta relativa a la raíz; una ruta también excluye su contenido, y las líneas vacías o iniciadas por `#` se ignoran. No se admiten comodines ni rutas absolutas o con `..`. Ejemplo:

```text
# Código que no debe enviarse
shared/src/commonMain/kotlin/privado/
shared/src/commonMain/kotlin/Config.kt
```

La extracción revisa los archivos Kotlin completos en busca de algunos patrones de credenciales y rechaza toda la preparación si encuentra uno o una ruta excluida. Los candidatos automáticos incluyen sus rutas de origen; antes de enviar, se vuelven a comprobar el snapshot, las exclusiones actuales y los patrones. Las entradas automáticas anteriores sin rutas deben generarse de nuevo. Esta detección es heurística y no identifica todos los secretos, puede producir falsos positivos y no garantiza que un contexto editado corresponda a sus rutas. Las entradas manuales no se someten a estas comprobaciones. Revisa siempre la vista previa completa antes de autorizar cualquier envío; las lecturas tampoco son atómicas.
