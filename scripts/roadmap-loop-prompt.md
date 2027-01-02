Eres el agente build del port Lphant a Rust. Repo: /home/projects/lphant-cli.

Objetivo: ejecutar el bucle completo hasta terminar TODA la cola activa de NEXT.md, UNA tarea atómica por iteración. La cola operativa es la sección `## Cola activa del loop` de NEXT.md: elige SIEMPRE la primera línea `- [ ] <ID>`.

Pasos obligatorios por iteración:
1. Lee NEXT.md (sección Cola activa), ROADMAP-REMAINING.md, CHANGELOG.md y el código relevante. No toques `rust/`, `vendor/`, `reference/` ni ficheros ajenos al port.
2. Implementa solo esa tarea en `engine/` (o docs si la tarea lo pide), con tests deterministas y cambios mínimos/consistentes. Si una parte requiere red pública real o decisión de producto no cubierta, implementa lo local/mock posible y si sigue bloqueada imprime exactamente `SUPERVISION_NEEDED: <ID>: <motivo breve>` y termina sin dejar árbol sucio.
3. Ejecuta `cargo fmt --all` y luego `./tests/all.sh` desde la raíz del repo. Si falla, corrige; si no puedes, revierte/commit solo lo verde y termina con `TASK_BLOCKED: <ID>: <motivo>`.
4. Si todo está verde, aplica la política del usuario: **publicar release y desplegar siempre**:
   - bump de versión en `engine/Cargo.toml` (y `Cargo.lock` si procede),
   - actualiza `CHANGELOG.md`, `README.md`, `engine/README.md`, `ROADMAP.md`, `ROADMAP-REMAINING.md` y `NEXT.md` (marca la tarea `[x]`),
   - vuelve a ejecutar `./tests/all.sh`,
   - `cd engine && ./scripts/package.sh` y calcula SHA-256,
   - commit funcional + tag anotado `vX.Y.Z`, push de `main` y del tag,
   - espera CI verde con `gh run watch`,
   - crea release GitHub con el paquete (`gh release create`),
   - despliega en `opi5`: rsync de `engine/` (excluyendo `target` y `dist`), build release en `opi5`, backup de `/usr/local/bin/lphant-engine` y `/home/pi/.config/lphant/config.xml` como `prevN`, `install`, `systemctl restart lphant.service`, verifica versión/SHA-256, `systemctl is-active`, web 302, `config.xml` intacto y `lphant_status` por MCP,
   - ejecuta `./scripts/prune-opi5-backups.sh` (dejar 2 backups),
   - commit de cierre documental en `main` y push.
5. Impresión final: `TASK_DONE: <ID>`. Si ya no queda ninguna línea `- [ ]` en la sección activa, imprime exactamente `ROADMAP_DONE`.

Reglas:
- No preguntes; decide lo seguro y documenta.
- No uses comandos git destructivos ni reescribas historia.
- No lances otros procesos `opencode` ni otro bucle dentro de la iteración.
- No dejes ficheros versionados sucios al terminar la iteración.
- `opi5`: `config.xml` debe quedar intacto (SHA `a28dcc83986637d4dfbfebc04e2f7be602de4accf98a3cce78285bae3217f83c`; rutas de trabajo `/multimedia/lphant` para descargas y `/multimedia/lphant/temp` para temporales), `IPFilterEnabled=False`; backups se podan a 2.
- Si `./tests/all.sh` o el deploy falla de forma irrecuperable, no marques la tarea; deja el repo limpio y termina con `TASK_BLOCKED: <ID>: <motivo>`.
