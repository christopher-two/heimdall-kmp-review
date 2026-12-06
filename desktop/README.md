# Heimdall Desktop — prototipo

Prototipo GPUI que visualiza informes JSON de `kmp-review audit`. Requiere las dependencias nativas de GPUI para Linux (incluyendo pkg-config, librerías de ventana, fuentes y gráficos). El crate es independiente para no hacer que la CLI compile GPUI.

```bash
cargo run -p kmp-review -- --repo /ruta/proyecto audit > /tmp/heimdall-report.json.tmp && mv /tmp/heimdall-report.json.tmp /tmp/heimdall-report.json
cargo run --manifest-path desktop/Cargo.toml -- /tmp/heimdall-report.json
```

Las cifras proceden del informe; las señales y similitudes son candidatas. La aplicación no ejecuta agentes ni mantiene proyectos o memorias todavía. El grafo de dependencias de inyección y el catálogo de pantallas requieren nueva extracción de datos en el motor.

## Dependencia parcheada

GPUI 0.2.2 depende de `xattr` 0.2.3. Se incluye una copia local con sus licencias originales para sustituir `ENOATTR` por `ENODATA` en Linux/Android, debido a su incompatibilidad con versiones recientes de `libc`. El resto de plataformas conserva el comportamiento original. Debe retirarse cuando la cadena de dependencias deje de necesitarla.

La aplicación permite abrir otro informe desde el botón **Abrir informe** y volver a leer el archivo actual con **Recargar**. Si se interrumpe la generación del JSON, la redirección directa puede dejar un archivo vacío; el comando anterior solo reemplaza el informe después de una ejecución correcta.

La vista **Componentes** muestra la página `components` del informe; admite filtros sobre esa página. Genera el informe con `--limit 100` y usa `--offset` para obtener páginas adicionales. La clasificación Screen/Root se basa en el nombre; previews se detectan por anotación. No se resuelven aliases de anotaciones ni se confirma reutilización o duplicación.

La aplicación permite seleccionar un proyecto y lanzar la auditoría en segundo plano. Compila antes la CLI con `cargo build -p kmp-review`; también puedes indicar otro ejecutable con `HEIMDALL_CLI`. Las páginas del catálogo se solicitan desde la UI y se descartan si cambia la captura. La selección no persiste aún y la búsqueda global y cancelación siguen pendientes.

Al seleccionar un componente se muestra su firma sintáctica, visibilidad declarada y source set. Los usos y la resolución semántica siguen pendientes; genera un informe nuevo para ver los campos añadidos.

Las fichas incluyen hasta diez llamadas directas con el mismo nombre. Son coincidencias sintácticas: pueden apuntar a otro símbolo o no incluir aliases y llamadas con receptor. Un informe antiguo no incluye estos datos.

Cuando se abre un proyecto, los filtros de tipo consultan todo el catálogo antes de paginar. Con informes JSON importados se limita a los componentes incluidos en el archivo. La búsqueda por texto está disponible en la CLI y, para proyectos abiertos, en la interfaz. Escribe un término y pulsa Buscar; un campo vacío restaura el catálogo. Los informes importados no ofrecen búsqueda global.
