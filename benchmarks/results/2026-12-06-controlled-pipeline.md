# Verificación técnica de evaluación aislada — 6 de diciembre de 2026

Se construyó la imagen local `heimdall-eval:local` y se ejecutaron las dos condiciones con un revisor de prueba que verificó ausencia de referencias, interfaz de red limitada a loopback y presencia de Heimdall solo en la condición asistida. El revisor devolvió `null` para las seis preguntas: no es un agente ni produce una medición de precisión.

Ambas condiciones indicaron el mismo árbol Git. La evaluación convirtió correctamente seis respuestas pendientes por condición y cero casos pareados. En la ejecución separada del detector, `core/domain` mostró una señal de serialización y una relación expect/actual; `ui` mostró un candidato de similitud y uno de nombre igual. Estos son recuentos del detector para un corpus sintético, no una evaluación independiente de cobertura o calidad.

No se ejecutó una comparación real de agentes: se necesita un paquete de revisor compatible que funcione sin red. Las etiquetas también siguen pendientes de validación independiente. Los tiempos de esta prueba de infraestructura no se utilizan como medida de rendimiento del modelo.
