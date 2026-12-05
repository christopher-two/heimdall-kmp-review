# Contribuir a Heimdall

Gracias por ayudar a mejorar Heimdall. El proyecto está en fase experimental; el [roadmap](docs/ROADMAP.md) y las [decisiones técnicas](docs/decisions/) describen el estado y los límites conocidos.

## Antes de empezar

Para cambios grandes, abre una incidencia que explique el problema y la solución propuesta. Para errores, incluye una reproducción pequeña sin código privado, credenciales ni información personal.

## Entorno local

Necesitas Git, Rust y Cargo. Clona el repositorio y ejecuta desde su raíz:

```bash
cargo fmt --check
cargo test --locked
cargo build --release --locked
```

Para probar la CLI, usa `cargo run -- --help`. Los ejemplos que ejerciten proyectos externos deben usar fixtures sintéticos o código que tengas autorización para compartir. Las funciones de análisis estático deben mantener visibles las incertidumbres y no presentar candidatos como infracciones confirmadas.

## Pull requests

1. Explica el problema, el comportamiento nuevo y cualquier límite o cambio de compatibilidad.
2. Añade pruebas significativas cuando cambies comportamiento; documenta cómo verificaste el cambio.
3. Actualiza la documentación, el roadmap y `CHANGELOG.md` cuando corresponda.
4. Mantén la PR enfocada y evita incluir datos, archivos o cambios ajenos.

Los cambios al comando que ejecuta Gradle deben conservar su carácter explícito y documentar sus efectos. No publiques código de proyectos privados como fixture ni como evidencia.
