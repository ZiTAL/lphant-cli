# NEXT — cola atómica del autoloop R3

El agente build completa **una tarea por iteración**, marca `[x]` y hace commit.
Criterio global: `cargo fmt` + `cargo test` en `engine/` en verde.

## T1 — `.part.met` eDonkeyOld (0xE1/0xE2)

- [x] Leer/escribir los formatos antiguos (`0xE0 0x02` y `0xE1`) en
  `engine/crates/ed2k/src/part.rs`.
- Aceptación: test de parseo/round-trip con bytes sintéticos de ambos formatos.

## T2 — Web: página de descargas con formulario

- [x] Mejorar `/downloads` en `engine/crates/web/src/server.rs`: tabla con
  nombre/tamaño/progreso y formulario `addlink` integrado.
- Aceptación: test HTTP que vea el formulario y el listado.

## T3 — Web: config editable y uploads

- [x] `POST /config` para cambiar una clave y `/uploads` con estado de la
  cola de subidas.
- Aceptación: test de POST + render.

## T4 — Protocolo de subida: peticiones

- [x] `StartUploadRequest` (0x54), `AcceptUploadRequest` (0x55) y
  `CancelTransfer` (0x56) en `engine/crates/ed2k/src/client.rs`.
- Aceptación: round-trip de bytes para cada comando.

## T5 — Subida: `SendingPart` y créditos

- [x] Conectar `UploadQueue` con el envío de `SendingPart` (0x46) y registrar
  bytes en `CreditLedger`.
- Aceptación: test con peer mock que recibe un bloque y actualiza créditos.

## T6 — CLI: `uploads` y daemon/foreground

- [x] `uploads` en `Session` (cola de subidas) y modo `--daemon` con PID +
  socket de control en `engine/crates/cli`.
- Aceptación: `uploads` renderiza; daemon arranca/para en un test local.

## T7 — Persistencia de la cola de descargas

- [x] Guardar/cargar `DownloadQueue` en `.met` + `.part` al arrancar/parar.
- Aceptación: round-trip de cola con gaps y hashes.

## T8 — UDP real: reask/sources

- [x] Enviar `FileReask` (0xC5 0x90) por `UdpSocket` y parsear la respuesta;
  test con socket UDP local.
- Aceptación: petición/respuesta UDP contra un mock.

## T9 — Kad: mensajes y bootstrap

- [x] Codificar/decodificar PING/PONG/FIND_NODE y bootstrap desde una lista
  de nodos; test de bytes.
- Aceptación: round-trip de los mensajes.

## T10 — Kad: GET_PEERS/PUBLISH

- [x] Mensajes GET_PEERS/PUBLISH/STORE y modelo de valores.
- Aceptación: round-trip y lookup en la routing table.

## T11 — BitTorrent: tracker HTTP

- [x] `announce` HTTP (query URL-encoded) y parseo bencode de la respuesta.
- Aceptación: test contra un tracker HTTP mock.

## T12 — BitTorrent: peer wire y piezas

- [x] Handshake + mensajes (interested/choke/request/piece) y piece manager.
- Aceptación: test con peer mock que sirve una pieza y verifica SHA-1.

## T13 — Web: paridad amuleweb

- [x] Plantillas equivalentes a 1.09/3.51 (`login`, `welcome`, `downloads`,
  `servers`, `uploads`, `config`) con el estado real.
- Aceptación: tests de las páginas y del login.

## T14 — M9: retirada de Mono

- [ ] Solo si T1–T13 están completas y los tests diferenciales pasan:
  documentar/ejecutar la retirada del host Mono.
- Aceptación: build y tests sin Mono; si no hay paridad, marcar `TASK_BLOCKED`
  con el motivo.
- Estado tras T15–T18: Kad/BitTorrent/web arrancan desde `lphant-engine`, los
  comandos de sesión están conectados, hay servicio eDonkey persistente y
  `tests/differential.sh` valida `status`, ayuda, `setpass`, `.part.met` y
  mensajes vacíos. Sigue bloqueada por las transferencias automáticas en
  segundo plano y los diferenciales de red restantes.

## T15 — CLI: comandos de sesión reales

- [x] `setconfig`, `setpass`, `priority`, `stop`/`resume`, `cancel`, `sources`,
  `fileinfo`, `filenames`, `filecomments`, `shared`, `threads`, `memory` y
  `addlink` sobre `Session` (descargas/subidas/config), con respuestas reales.
- [x] `status` con datos reales y estado de Kad/BitTorrent.
- Aceptación: tests de cada comando y `status` con datos reales.

## T16 — Kad: búsqueda iterativa y firewall

- [x] Búsqueda iterativa de fuentes (`KADEMLIA2_SEARCH_SOURCE_REQ`): rondas
  sobre los contactos más cercanos y `kad search <hash>` en el CLI.
- [x] Refresco de buckets: expira nodos no vistos y hace ping al más antiguo
  de cada bucket cada 60 s; comando `kad refresh`.
- [ ] Búsqueda por keyword y firewall de Kad (resto de `CKademlia`).
- Aceptación: test con dos nodos locales que publican y encuentran una fuente;
  test de refresco que mantiene los nodos frescos.

## T17 — Tests diferenciales contra el oráculo 3.51

- [x] `tests/differential.sh`: `status`, ayuda, hash de `setpass`,
  `001.part.met` byte a byte (sin fecha) y mensajes de cola vacía.
- [ ] Comparar login/búsqueda y, cuando sea posible, mensajes Kad/BT y el
  ciclo de red con el kernel verificado.
- Aceptación: suite diferencial reproducible y documentada.

## T18 — Servicio eDonkey en segundo plano

- [x] `Ed2kService`: hilo propio con conexión persistente, login, `IDChange`,
  `ServerIdent`, búsquedas y reconexión con backoff.
- [x] CLI `--ed2k-server IP:PORT`; `connect`/`search`/`status` lo usan.
- [x] Descubrimiento de fuentes (`GetSources`/`FoundSources`) y caché por
  hash; `sources <n>` consulta al servidor.
- [x] Descargas en segundo plano: worker por fichero, `addlink` arranca la
  transferencia y publica progreso vía eventos al CLI.
- [x] Subidas compartidas: listener TCP, handshake cliente-cliente, registro
  de ficheros completados y servicio de `RequestParts` desde disco.
- [ ] Política de slots/prioridades y reintentos de fuentes más avanzada.
- Aceptación: tests con mocks de servidor/peer para conexión, búsqueda,
  descarga por `addlink` y subida de un fichero compartido.

## T19 — ciclo de vida de transferencias

- [x] Cancelación real por hash (`Ed2kService::cancel_transfer`), comprobada
  entre bloques y con evento `Cancelled`.
- [x] Reintentos por prioridad (High 2, VeryHigh 3, Auto 2) con backoff.
- [x] `stop` cancela el worker, `resume` lo relanza y `cancel` cancela y
  elimina; `fileinfo` muestra `Transfer : running|idle`.
- [ ] Refrescar fuentes contra el servidor en cada reintento y prioridades de
  subida.
