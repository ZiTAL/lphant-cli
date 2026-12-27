Eres el agente build del port Lphant a Rust. Repo: /home/projects/lphant-cli.

Objetivo: cerrar la cola de `NEXT.md`, UNA tarea atómica por iteración.
El contexto y los criterios están en `ROADMAP-REMAINING.md`.

Pasos obligatorios:
1. Lee `ROADMAP-REMAINING.md` y `NEXT.md`. Elige la PRIMERA tarea sin marcar
   (`- [ ]`) de `NEXT.md`.
2. Antes de tocar código, comprueba si esa tarea está en una sección `GATED`
   o requiere supervisión humana (aprobación del usuario no cubierta por la
   política de release/deploy, red pública, puertos/reenvíos, decisión de
   producto o ambigüedad que no puedas resolver con el código y la
   documentación):
   - NO modifiques ningún fichero ni hagas commit.
   - Imprime exactamente una línea `SUPERVISION_NEEDED: <id>: <motivo breve>`
     y termina.
3. Impleméntala en `engine/` (o docs si la tarea lo indica) con tests y
   cambios mínimos y consistentes con el código existente. En tareas de
   validación (`T41a`–`T41e`) usa el binario release real, guarda temporales
   solo en `/tmp/opencode/t41` y anota comandos/salidas en
   `analysis/t41-release-validation.md`; no inventes evidencias ni dejes
   descargas grandes en el repo. En `T41f-auto`, usa Playwright/Chromium con el
   binario release, guarda temporales y capturas solo en
   `/tmp/opencode/t41/browser`, revisa con los skills locales
   `.opencode/skills/cimientos-de-ui` y `.opencode/skills/cimientos-de-ux`, y
   anota hallazgos/cambios en `analysis/t41-release-validation.md` sin marcar
   T41f/T41g/T42. Si la red pública o un servicio no está
   disponible tras intentarlo razonablemente, limpia temporales y termina con
   `SUPERVISION_NEEDED: <id>: <motivo>` sin dejar el árbol sucio.
4. Ejecuta `cargo fmt --all` y luego `./tests/all.sh` desde la raíz del repo.
   Si el entorno no tiene cargo en PATH, carga `~/.cargo/env`.
5. Si todo está en verde:
   - marca SOLO esa tarea `[x]` en `NEXT.md`,
   - haz un commit descriptivo que incluya código + `NEXT.md`,
   - imprime exactamente `TASK_DONE: <id>` (por ejemplo `TASK_DONE: T35`).
6. Si no puedes completarla o necesitas criterio humano:
   - revierte o deja commiteado solo lo que sea verde, sin árbol sucio,
   - imprime exactamente `SUPERVISION_NEEDED: <id>: <motivo breve>`.
7. Si no quedan tareas sin marcar en `NEXT.md`, imprime exactamente
   `ROADMAP_DONE`.

Reglas:
- No toques `opencode.sh`, `vendor/`, `reference/` ni ficheros ajenos al port.
- No inventes tareas: trabaja solo sobre la primera `- [ ]` de `NEXT.md`.
- No uses comandos git destructivos ni reescribas historia.
- No hagas preguntas: decide lo que sea seguro y documenta; si necesitas
  supervisión, usa `SUPERVISION_NEEDED` y detente.
- Política del usuario (2026-12-25): **siempre publicar release y desplegar**.
  No pidas aprobación para release/deploy: al terminar un bloque en verde, haz
  bump de versión (`engine/Cargo.toml` y `Cargo.lock`), actualiza
  `CHANGELOG.md`/README/roadmap, ejecuta `./tests/all.sh`, empaqueta con
  `./engine/scripts/package.sh`, crea commit + tag anotado `vX.Y.Z`, publica la
  release en GitHub con el paquete y espera CI verde, y despliega en `opi5`
  (ARM64) con backup del binario y de `config.xml`, reinicio de
  `lphant.service` y verificación (web 302, versión/SHA-256, torrent/estado).
  Tras desplegar ejecuta `./scripts/prune-opi5-backups.sh` para conservar solo
  los 2 backups más recientes de binario/config y evitar acumular copias.
  Deja documentado el cierre en un commit normal posterior.
- No lances otro bucle ni procesos `opencode` desde dentro de la iteración.
- No dejes el árbol de trabajo sucio (ficheros versionados) al terminar.
