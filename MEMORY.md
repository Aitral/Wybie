# Memoria de Sesiones — Wybie

Archivo de contexto persistente entre sesiones. Contiene el resumen de lo realizado en sesiones anteriores para que cualquier agente recupere rápidamente el estado del proyecto al iniciar.

> **Regla de uso:** Este archivo **solo se actualiza cuando el usuario lo indique explícitamente** (al cerrar o resumir una sesión).

---

## Formato de cada entrada

- **Fecha / Sesión:** Fecha aproximada o identificador de la sesión.
- **Resumen de lo realizado:** Tareas completadas y cambios principales.
- **Archivos clave creados o modificados:** Rutas relevantes.
- **Decisiones y estado actual:** Contratos, estado de compilación/pruebas y bloqueos si existen.
- **Próximos pasos:** Siguiente tarea o fase pendiente.

---

<!-- Registra aquí el resumen de cada sesión únicamente cuando el usuario lo solicite. -->.
