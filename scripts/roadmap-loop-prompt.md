Eres el agente build del port Lphant a Rust. Repo: /home/projects/lphant-cli.

Objetivo: cerrar la cola de `NEXT.md`, UNA tarea atómica por iteración.
El contexto y los criterios están en `ROADMAP-REMAINING.md`.

Pasos obligatorios:
1. Lee `ROADMAP-REMAINING.md` y `NEXT.md`. Elige la PRIMERA tarea sin marcar
   (`- [ ]`) de `NEXT.md`.
2. Impleméntala en `engine/` con tests. Cambios mínimos y consistentes con el
   código existente.
3. Ejecuta `cargo fmt --all` y `cargo test --workspace` dentro de `engine/`.
   Si el entorno no tiene cargo en PATH, carga `~/.cargo/env`.
4. Si todo está en verde:
   - haz un commit descriptivo,
   - marca esa tarea `[x]` en `NEXT.md`,
   - imprime exactamente `TASK_DONE: <id>` (por ejemplo `TASK_DONE: T20`).
5. Si no puedes completarla en esta iteración:
   - imprime exactamente `TASK_BLOCKED: <id>: <motivo>`,
   - no dejes el árbol sucio (commit o revierte).
6. Si no quedan tareas sin marcar en `NEXT.md`, imprime exactamente
   `ROADMAP_DONE`.

Reglas:
- No toques `opencode.sh`, `vendor/`, `reference/` ni ficheros ajenos al port.
- No inventes tareas: trabaja solo sobre la primera `- [ ]` de `NEXT.md`.
- No uses comandos git destructivos ni reescribas historia.
- No hagas preguntas: decide, documenta y sigue.
- Si una tarea requiere intervención manual o red que no está disponible,
  imprime `TASK_BLOCKED` con el motivo sin dejar el árbol sucio.
- No hagas release/tag automáticamente; el bucle solo deja commits en la rama.
- No lances otro bucle ni procesos `opencode` desde dentro de la iteración.
