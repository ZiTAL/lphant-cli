## 0.5.96 — 2027-01-02

Release que congela el diagnóstico de arranque de `SharedFolders` tras la
primera pasada y elimina el spam de `shared cache:` en journal cuando no hay
cambios.

### Changed
- `Startup diag` congela `shared_cache_exact/grace/miss/deferred` y
  `shared_hash_bytes/nanos` tras la primera pasada de escaneo/hash de
  `SharedFolders`; los ticks y rescans periódicos posteriores ya no acumulan
  el diagnóstico de arranque. Los contadores de actividad posteriores se
  mantienen aparte en `SharedCacheRuntimeStats`.
- El log `shared cache: exact=... grace=... miss=... deferred=...` solo se
  emite en la primera pasada o cuando cambia el resumen de decisiones; los
  escaneos repetidos con las mismas decisiones se suprimen. `status`,
  `/metrics` y `/api/status` conservan los contadores de arranque (con ayuda
  actualizada a "startup/first pass").
- Tests: **625** (+2: `shared_cache_log_state_suppresses_unchanged_scans` y
  `later_shared_folder_ticks_do_not_grow_startup_diag_or_repeat_logs`; tests
  de diagnóstico existentes adaptados al congelado y contadores runtime);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.

- Release: `v0.5.96` publicada en GitHub (commit `a3c2fd4`, tag anotado,
  CI verde `53296848121`) con paquete `lphant-engine-20270102.tar.gz`
  (SHA-256
  `d30f6e0a1f89df7cbbe3e26aaeca1e0bc6d4ed882efbc5c7982287b6f3e7c7df`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `5b93dc0d15eabf855e264518ab2e146f85d60141ed77f0890fdab86478006184`,
  backups binario prev105 y config prev103/prev102, podados a 2), servicio
  activo, web 302 `/login` (IPv4/IPv6), `config.xml` intacto
  (`IPFilterEnabled=False`, SHA-256
  `a28dcc83986637d4dfbfebc04e2f7be602de4accf98a3cce78285bae3217f83c`, rutas
  `/multimedia/lphant` y `/multimedia/lphant/temp`), `lphant_status` por MCP
  OK (`HighID: True`, `Shared offered: 18`, `Kad shared: 17 source(s), 118
  keyword(s)`, `Startup diag: shared cache exact=18 grace=0 miss=0
  deferred=0; hashed 0 in 0 ns; bt restore 33.3 ms (0 torrent(s), state none,
  settled 33.3 ms)`) y un único `shared cache: ...` en journal del proceso
  nuevo tras ticks posteriores (sin repeticiones).

## 0.5.95 — 2027-01-01

Release de verificación final de la cola de optimización `OPT-*` tras
`OPT-HASHSET-CACHE`, `OPT-OPEN-FILES-PREAD`, `OPT-UPLOAD-STATS-DEBOUNCE`,
`OPT-MD4-FAST`, `OPT-WEB-SSE-POLL` y `OPT-WATCH-INOTIFY`, con cierre
documental de la cola activa de `NEXT.md` (sin tareas `- [ ]`).

### Changed
- Medición final en `opi5` (ARM64, `v0.5.94`, mismo código que `v0.5.95`) con
  seeding BitTorrent activo (~1,0 MB/s): CPU 1,12 s/5 s (0,50 s/5 s en reposo
  de la ronda anterior), VmRSS 23.648 kB (VmHWM 32.844 kB), 17 hilos (8
  `lphant-bt`, 2 `lphant-engine`, 1 `futures-timer`, 1
  `lphant-control-`, 1 `lphant-ed2k`, 1 `lphant-ed2k-upl`, 1 `lphant-kad`, 1
  `lphant-web`, 1 `lphant-web-refr`), `MemoryCurrent` 239.214.592 B (anon
  14.987.264 B; 219.480.064 B de page cache por la lectura de seeding),
  `read_bytes` 7.249.920 B/5 s durante la subida activa y `Startup diag:
  shared cache exact=8 grace=1 miss=1 deferred=0; hashed 82 in 109.4 us; bt
  restore 34.5 ms (1 torrent(s), state initializing=1, settled 245.8 ms)`.
- `status`/MCP: `HighID: True`, `Downloaded:206358904832` (BT),
  `Uploaded:191434752` (EDK 184.320 + BT 191.250.432), `Upload Speed:1039895
  B/s` (BT), `Port mapping: NAT-PMP` activo, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Disk free: 397.33 GB`,
  `Write limit: unlimited`; `lphant_status` por MCP OK con 22 herramientas.
- Hashset eDonkey verificado contra el listener TCP `4662`: `HashSetRequest`
  para el ZIP de 143.010.883 B (`4548b7b3…d5bd06a`) devuelve 15 partes
  (258 B de payload) con MD4 raíz correcto; el EPUB de 4.673.817 B
  (`9326537c…2d116356`) devuelve una parte (count 0), ambos servidos desde la
  caché sin miss adicional (el único miss/hash de 82 B fue `uploaded.stats`
  tras la prueba de subida).
- Subida eDonkey verificada con `SetRequestFileID`/`StartUploadRequest`/
  `RequestParts` del bloque `0..184320` del EPUB: `SendingPart` idéntico byte a
  byte al fichero compartido, `Uploaded` EDK +184.320 y `uploaded.stats`
  volcado con debounce (~1 s) como `9326537c…2d116356 184320`.
- Web/API: `/metrics` autenticado 200 (38 líneas `lphant_*`),
  `/api/v1/status` 200 JSON (`version` `0.5.94`, `downloads`/`bittorrent`/
  `shared`/`servers`/`startup_diag`), SSE `/api/v1/events` 200 con evento
  `status` incremental `id: 1`; sin sesión `/metrics`, `/api/v1/status` y `/`
  redirigen 302 a `/login` en IPv4 e IPv6.
- `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  backups de binario y config podados a 2 por tipo.
- Tests: **623** (sin cambios de código de producción; bump de versión y
  documentación/analysis); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.95` publicada en GitHub (commit `bfeb935`, tag anotado, CI
  verde `53207933901`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `e0be54eb7764d09815f32fa0af8c855eae8726600d22c2722c564f55e594ce93`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `1b8da37372371b0e5310fc190dfb0a6eae2bc5a6e130eb9bf91fc86d672cf7e5`,
  backups binario `prev103`/`prev104` y config `prev101`/`prev102`, podados
  a 2), `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `/metrics`
  autenticado 200 (38 líneas `lphant_*`), `/api/v1/status` 200
  (`version` `0.5.95`, `shared: 5`, `bittorrent: 1`), `config.xml` intacto
  (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`) y
  `lphant_status` por MCP OK (`HighID: True`, `Uploaded:16023552`,
  `Upload Speed:1038853`, `Shared offered: 5`, `Kad shared: 5 source(s), 29
  keyword(s)`, `Startup diag: shared cache exact=4 grace=1 miss=0 deferred=0;
  hashed 0 in 0 ns; bt restore 35.0 ms (1 torrent(s), state initializing=1,
  settled 247.2 ms)`); tras reiniciar CPU 1,38 s/5 s con seeding activo,
  VmRSS 22.264 kB, 17 hilos (8 `lphant-bt`), `MemoryCurrent` 70.926.336 B
  (anon 11.153.408 B; page cache 58.269.696 B) y `read_bytes` 57.995.264 B.

## 0.5.94 — 2027-01-01

Release que añade backoff adaptativo de sondeo para `SharedFolders` y
`BTWatchDir` (2 s → 30 s sin cambios) manteniendo la detección de altas,
borrados, renombrados y modificaciones.

### Changed
- Nuevo `WatchBackoff` en `Session`: intervalo inicial de 2 s que se duplica
  hasta un tope de 30 s mientras no cambian las entradas y vuelve a 2 s en
  cuanto se detecta un alta, borrado, renombrado o cambio de metadata, o al
  cambiar la configuración relacionada (`SharedFolders`, `BTWatchDir`,
  `BTAutoaddTorrents`). Un directorio de vigilancia ilegible o ausente
  conserva el sondeo rápido para detectarlo en cuanto aparezca.
- `refresh_shared_folders_if_changed` y `poll_bt_watch_dir` usan el backoff
  adaptativo como fallback de polling (sin dependencias nuevas ni inotify),
  manteniendo el escaneo y la sincronización de compartidos existentes.
- Tests: **623** (+3: `watch_backoff_grows_to_cap_and_resets`,
  `shared_folders_watch_backs_off_and_resets_on_changes` y
  `bt_watch_dir_backoff_detects_add_change_rename_and_remove`); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.

- Release: `v0.5.94` publicada en GitHub (commit `d6d1891`, tag anotado,
  CI verde `53206490790`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `0da5c038ebc353a9c74759df9d306cea8aa3361ecc2117cecf51bbfa062a2de3`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `4d687da209b5735b71f123effdb679ce8c38cfdccba612892039c84d1a6143fd`,
  backups binario prev102/prev103 y config prev100/prev101, podados a 2),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `config.xml`
  intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.31
  GB`, `Write limit: unlimited`).

## 0.5.93 — 2027-01-01

Release que elimina el polling periódico de la web en Home y Files usando el
stream SSE `/api/v1/events` con actualización incremental del DOM.

### Changed
- Home (`HOME_SCRIPT`) sustituye `setInterval(refreshStatus, 1000)` y el
  `fetch('/api/status')` completo por un `EventSource('/api/v1/events')`: cada
  evento `status` aplica la misma actualización incremental de descargas,
  torrents, subidas, velocidades, peers, botones de control y firma de
  `auto_matches` (con recarga solo si cambia la lista o su identidad).
- Files (`FILES_SCRIPT`) deja de recargar la página cada 5 s (`<meta
  http-equiv="Refresh">` eliminado) y escucha el mismo SSE para actualizar en
  sitio el `uploaded` de cada compartido (con desglose eDonkey/BitTorrent), el
  total, el contador y la prioridad si otro cliente la cambia, recargando solo
  si cambian la lista/identidad de ficheros. El JSON de `shared` añade
  `edk_uploaded` y `bt_uploaded` de forma aditiva.
- `refreshStatus`/`refreshFiles` conservan la lógica incremental existente y
  reaplican el último estado al volver a la pestaña; `EventSource` reconecta
  automáticamente si se corta el stream.
- Tests: **620** (+1: `sse_events_push_incremental_home_and_files_updates`
  verifica el segundo evento `status` con `id` incremental y los datos
  actualizados de descargas y compartidos; actualizadas las aserciones de
  scripts Home/Files sin polling); `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` verdes.

- Release: `v0.5.93` publicada en GitHub (commit `cd48692`, tag anotado,
  CI verde `53205481090`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `312cfb96dae78777b1d03daeba6036bfe78a8f3215a0453815e8c6842ab68f10`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `15117f7afc4da40d9d28bc64413ccfa6d89f1bc03641b0be0c2669e2eb0b572c`,
  backups binario prev101/prev102 y config prev100/prev101, podados a 2),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `config.xml`
  intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.35
  GB`, `Write limit: unlimited`).

## 0.5.92 — 2027-01-01

Release que optimiza el compresor MD4 de `lphant-core` para el hashing de
ficheros grandes eDonkey/Kad e híbridos sin cambiar el digest resultante.

### Changed
- `lphant_core::md4` comprime directamente cada bloque de 64 bytes desde la
  entrada (sin copiar a un buffer intermedio en `update`), carga las palabras
  little-endian directamente del bloque y desenrolla las tres rondas del
  compresor con funciones booleanas simplificadas (`F = d ^ (b & (c ^ d))`,
  `G = (b & c) | (d & (b | c))`), manteniendo los vectores RFC 1320.
- Tests: **619** (+3: igualdad frente a la implementación de referencia en
  longitudes 0–200 y casos límite, fronteras de `update` incremental y
  comparación de rendimiento con mínimo de 5 muestras sobre 512 KiB);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.

- Release: `v0.5.92` publicada en GitHub (commit `6988c3d`, tag anotado,
  CI verde `53204339449`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `18a86e023471eee19313f5c7c623ec6db7a0771a13af69bd2389a28e3f93de2b`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `3ecdd8c7922d65a47ec3265d918b762b995f3d741e1f25df8e4c53f085a0419a`,
  backups binario prev100/prev101 y config prev99/prev100, podados a 2),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `config.xml`
  intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.38
  GB`, `Write limit: unlimited`).

## 0.5.91 — 2027-01-01

Release que difiere en memoria la persistencia de los contadores
`uploaded.stats` de subida eDonkey y los vuelca cada segundo o al detener el
servicio, sin escribir el fichero tras cada bloque.

### Changed
- `Ed2kService` agrupa los contadores por fichero en `UploadStats`: cada
  bloque de subida solo suma bytes bajo lock y marca el estado como sucio; el
  listener de subidas (bucle de 50 ms) y el propio bloque vuelcan
  `uploaded.stats` con escritura temporal + rename como máximo una vez por
  `upload_stats_flush_interval` (1 s por defecto), y `Drop` fuerza el volcado
  final para no perder contadores al parar el servicio.
- Nuevo campo interno `Ed2kConfig::upload_stats_flush_interval` (default 1 s)
  para tests deterministas; `uploaded_for_file` consulta la caché en memoria.
- Tests: **616** (+2: debounce/volcado al vencer el intervalo, recarga sin
  duplicar contadores y volcado periódico con el servicio en marcha;
  `serves_shared_files` verifica que no se escribe por bloque y que al parar
  se persiste); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.

- Release: `v0.5.91` publicada en GitHub (commit `eb99680`, tag anotado,
  CI verde `53203308061`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `7c5c5f8aeb67d5e2b6595edd6ca89776813c8995684b3097ce931d411056d4af`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `08f61bba70355f9051ba6be093f8224574f6e4e529f48e753df3a65fd125d1ea`,
  backups binario prev99/prev100 y config prev98/prev99, podados a 2),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `config.xml`
  intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:3031040`,
  `Disk free: 397.43 GB`, `Write limit: unlimited`).

## 0.5.90 — 2027-01-01

Release que mantiene abiertos en caché LRU los ficheros compartidos eDonkey
para servir cada bloque de subida con `pread`/`read_at` sin reabrir el fichero.

### Added
- Nuevo `lphant_ed2k::open_files::SharedOpenFileCache` (LRU de 16 ficheros por
  defecto) integrado en `Ed2kService`: reutiliza descriptores por hash,
  valida tamaño/mtime en cada uso, se invalida al descompartir o re-registrar
  un fichero y expone `open_count`/`hit_count`/`len` para diagnóstico y
  tests.
- `SharedOpenFile::read_exact_at` usa `FileExt::read_at` en Unix (con fallback
  portable) para lecturas posicionales concurrentes sin carreras de cursor;
  `upload_block_to_peer_cached` reutiliza un buffer de lectura por conexión y
  construye el paquete `SendingPart`/`SendingPartI64` directamente.

### Changed
- El bucle de subida de `Ed2kService` ya no clona `SharedFile` ni llama a
  `File::open` por cada bloque de 184 KiB: obtiene el descriptor de la caché
  LRU y lo comparte entre peers concurrentes; el buffer de lectura se reutiliza
  entre bloques.
- Tests: **614** (+8: 4 de caché LRU/lectura concurrente/EOF y 4 de servicio
  de reutilización sin reapertura, fichero modificado y cambio de path,
  descompartir e invalidación, y dos peers concurrentes); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.

- Release: `v0.5.90` publicada en GitHub (commit `9a27b66`, tag anotado,
  CI verde `53202126751`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `8e6b7d00b1fcbc73fb7b82b303c6e4696465c2c90714cfa314a96aa9d1e6069f`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `63654d9f1d1bb527b9d4dad63b469ab51a27f53653ed3dc2088cd866b57dda54`,
  backups binario prev98/prev99 y config prev97/prev98, podados a 2),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `config.xml`
  intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.47
  GB`, `Write limit: unlimited`, `Startup diag: shared cache exact=4 grace=1
  miss=0 deferred=0; hashed 0 in 0 ns; bt restore 37.5 ms (1 torrent(s), state
  initializing=1, settled 258.2 ms)`).

## 0.5.89 — 2027-01-01

Release que cachea los MD4 de partes eDonkey de los ficheros compartidos para
responder `OP_HASHSETREQUEST` sin releer el fichero completo.

### Added
- `lphant_core::ed2k::FileHashes` y `hash_file_parts(path)`: `hash_file`
  reutiliza esta API y devuelve además los MD4 de cada parte calculados con un
  único buffer reutilizable (sin asignar `PART_SIZE` por parte).
- `SharedFolders` persiste los MD4 de partes en `shared_hashes.state`
  (`LPHFSH2`, con lectura retrocompatible de `LPHFSH1` sin partes) y los
  propaga a `Ed2kService::share_file_with_hashes`; `share_download` reutiliza
  `Download.chunk_hashes` cuando están completos.
- Caché por fichero compartido en `SharedFile` (path, tamaño registrado,
  tamaño real y mtime) con `Arc<[[u8; 16]]>`: `hashset_answer_packet` responde
  desde caché sin abrir ni leer el fichero, calcula una sola vez en el primer
  miss y se invalida al cambiar path/size/mtime; el servicio guarda la caché
  calculada tras el primer `HashSetRequest`.

### Changed
- Tests: **606** (+3: caché/invalidación y `OP_HASHSETREQUEST` en servicio,
  decodificación legacy `LPHFSH1`; ampliados hash por partes, hashset
  multi-parte y persistencia de partes de `SharedFolders`);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.

- Release: `v0.5.89` publicada en GitHub (commit `42d8364`, tag anotado,
  CI verde `53200824539`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `1353c293787be6cb74db1324dca2b09c2f34747495b1d56062d06724eb4ce0b4`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `21dc6ff8ac8a0a377ddf2b285a91d0785ef0086be76f0cdc9cdec401bc8573f5`,
  backups binario prev97/prev98 y config prev96/prev97, podados a 2),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `config.xml`
  intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:327680`,
  `Startup diag: shared cache exact=4 grace=1 miss=0 deferred=0; hashed 0 in
  0 ns; bt restore 44.7 ms (1 torrent(s), state initializing=1, settled
  249.1 ms)`).

## 0.5.88 — 2027-01-01

Release de verificación final de la cola de optimización OPT-* y cierre
documental (publicada en GitHub el 2027-01-01).

### Changed
- Verificación final en `opi5` (solo lectura + reinicio de medición) de CPU,
  RSS, `MemoryCurrent`, `read_bytes` tras reinicio, `/metrics`, `status`,
  API v1, MCP y backups, con actualización de
  `analysis/amule-transmission-study.md` y cierre de la cola activa de
  `NEXT.md` (sin tareas `- [ ]`).
- Medición final sobre `v0.5.87` en `opi5`: 12 hilos tras asentarse (4
  `lphant-bt`; antes 21-23), VmRSS 20,064 kB, `MemoryCurrent` 38,895,616 B a
  10 s, CPU 0.50 s/5 s, `read_bytes` 26,329,088 B plano tras el arranque,
  seeding activo (`Uploaded:458752`, `Upload Speed:97178 B/s`), `HighID:
  True`, `Shared offered: 4` y `Kad shared: 4 source(s), 21 keyword(s)`.
- Verificación autenticada local de `/metrics` (200, 38 métricas `lphant_*`),
  `/api/v1/status` (200 JSON) y `/api/v1/config/MaxConnections` (200); sin
  sesión `/metrics` y `/api/v1/status` redirigen 302 a `/login`; `config.xml`
  intacto y backups podados a 2 (`prev95`/`prev96`).
- Tests: **603** (sin cambios de código de producción; solo bump de versión y
  documentación/analysis); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.88` publicada en GitHub (commit `93116dd`, tag anotado,
  CI verde `53153341579`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `7fe18f80bb200bd4c7a43fd43ff6b5bc2bc3a6bd5fdbeb7b773efb943fe50a1e`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `c3908438ce8b4371cf773921a5c35805d752487a9809d7b4811174390f50f038`,
  backups prev96/prev97), `lphant.service` activo, web 302 `/login`
  (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`, seeding activo `Uploaded:1376256`/
  `Upload Speed:226851`). Reinicio verificado: `MemoryCurrent` 13,991,936 B a
  1 s y 21,291,008 B a 10 s, VmRSS 20,420 kB, 16 hilos (8 `lphant-bt`; 4 tras
  asentarse), CPU 0.44 s/5 s, `read_bytes` 5,386,240 B a 1 s y 8,220,672 B a
  10 s; backups podados prev96/prev97.

## 0.5.87 — 2027-01-01

Release que acota los hilos del runtime Tokio/librqbit a un rango razonable
(publicada en GitHub el 2027-01-01).

### Added
- Nueva propiedad `BTWorkerThreads` (`int`, default `4`, rango `2..=4`,
  grupo **BitTorrent** en la web, esquema de configs nuevas pasa a 54 claves);
  las configs existentes sin la clave usan el valor por defecto sin
  reescribirse.
- `lphant_bittorrent::resolve_worker_threads(Option<usize>)`,
  `MIN_WORKER_THREADS=2`, `MAX_WORKER_THREADS=4` y
  `DEFAULT_WORKER_THREADS=4` normalizan el valor al rango `2..=4`;
  `BtConfig::worker_threads` y `BtSession::worker_threads()` exponen la
  configuración y el valor resuelto.

### Changed
- `BtSession::new` construye el runtime Tokio con `.worker_threads(n)`,
  `.max_blocking_threads(n)` y nombre de hilo `lphant-bt`, y pasa
  `SessionOptions::runtime_worker_threads = Some(n)` a librqbit para acotar
  también sus tareas `block_in_place`; `Session::start_services` lee
  `BTWorkerThreads` de `config.xml`.
- Tests: **603** (+1: normalización del rango `2..=4` y runtime de
  `BtSession` con 2 workers); `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` verdes.
- Release: `v0.5.87` publicada en GitHub (commit `b4e9aaf`, tag anotado,
  CI verde `53152431294`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `ebb7c44cc899032340e1d9eb9a68cf7f89f3475a138d84b6234561c1d096f4e9`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `044c6d59e7ca3784ceaab856dad4dbcf040b22a681d3f89ee7a36b4e08d2e5fe`,
  backups prev95/prev96), `lphant.service` activo, web 302 `/login`
  (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`, sin
  `BTWorkerThreads` -> default 4, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`, seeding activo con
  `Uploaded:458752`/`Upload Speed:97178`). Hilos `23 -> 16` tras asentarse
  (`14 -> 8` `lphant-bt`/`tokio-rt-worker`; 4 workers + 4 blocking), VmRSS
  23,040 kB -> 17,220 kB a 2 s (20,500 kB a ~8 s), `MemoryCurrent`
  544,890,880 B antes -> 41,750,528 B a 2 s (47,980,544 B a ~8 s), CPU
  1.23 s/5 s, `read_bytes` delta 1,884,160 B/5 s.

## 0.5.86 — 2027-01-01

Release que hace resiliente el socket de control/MCP cuando el proceso está
ocupado (publicada en GitHub el 2027-01-01).

### Added
- Nuevo módulo `lphant_core::control` con cliente de socket Unix compartido
  por CLI, MCP y web: `connect_with_retry`, `request`, `is_retryable`,
  `RETRY_INTERVAL` (25 ms) e `IO_POLL_INTERVAL` (100 ms). Las lecturas y
  escrituras reintentan `WouldBlock`/`Interrupted`/`TimedOut` en slices
  breves hasta el deadline del llamante y agotan con un error `TimedOut`
  limpio (`control socket timed out after N ms`) en lugar de exponer
  `Resource temporarily unavailable (os error 11)`.
- `daemon::serve` usa un hilo aceptador dedicado que drena el backlog sin
  bloquearse y un hilo lector/escritor por conexión que entrega las órdenes a
  la cola del bucle principal (`mpsc`), de modo que un cliente lento o sin
  datos no bloquea el `tick` ni a otros clientes de control/MCP.
- `ensure_not_running` usa el reintento de conexión y trata un daemon ocupado
  como `AddrInUse` sin borrar el socket/pid file.

### Changed
- `daemon::request_with_timeout` y
  `web::forward_control_command_with_timeout` delegan en
  `lphant_core::control::request`; `shutdown`/`Exit` esperan el flush de
  `bye` antes de cerrar el daemon.
- Tests: **602** (+6: 3 core de clasificación de errores reintentables,
  reintentos por slices y timeout limpio; 2 CLI de 16 clientes concurrentes y
  cliente inactivo que no bloquea el bucle principal; 1 web de 8 reenvíos
  concurrentes con respuestas lentas); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- Release: `v0.5.86` publicada en GitHub (commit `030cb78`, tag anotado,
  CI verde `53151356126`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `1cb561c2dada0de0abce2d27fcfaf9127dbb0c89606bee300a78ade9338a9242`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `c0875f7e4960d318d47d70adfb55ae985bd739daf26def29336236fc899a6f4d`,
  backups prev94/prev95), `lphant.service` activo, web 302 `/login`
  (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`). `MemoryCurrent` 995,680,256 B
  antes del despliegue y 35,749,888 B a 2 s tras reiniciar (VmRSS 22,428 kB,
  16 hilos, `read_bytes` 22,466,560 B).

## 0.5.85 — 2027-01-01

Release que reduce los recorridos y bloqueos repetidos de BitTorrent durante
cada `tick` usando una única instantánea de `BtSession::list()` (publicada en
GitHub el 2027-01-01).

### Added
- `BtSession::list_calls()` expone el número de instantáneas `list()` tomadas
  (diagnóstico/test) y `BtTorrent::downloaded_and_checked_bytes` conserva el
  denominador del ratio de siembra.
- `BtSession::enforce_seed_ratio_from(&[BtTorrent], ratio)` y
  `BtSession::transfer_activity_from(&[BtTorrent])` permiten aplicar políticas
  y calcular actividad sobre una vista ya capturada sin bloquear de nuevo
  librqbit.

### Changed
- `Session::tick` captura una sola instantánea de `BtSession::list()` y la
  reutiliza en ratio de siembra, timeout de siembra inactiva, copia a
  incoming, script de finalización, totales de subida, límites de velocidad,
  emparejamiento automático y snapshot web (`bt_rows`, trackers y shared
  uploads), además de las comprobaciones de restauración/attachments/faneo.
- El refresco de fondo de la web ya no consulta BitTorrent cada segundo; el
  snapshot BT se actualiza desde el `tick` con la misma vista. `BtSession::pause`
  comprueba el estado por handle sin volver a recorrer `list()`.
- Tests: **596** (+1 CLI: un `tick` con todos los subsistemas activos toma
  exactamente una instantánea y el snapshot web usa la vista inyectada;
  cobertura de `enforce_seed_ratio_from` sin `list()` adicional);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.85` publicada en GitHub (commit `ab694f4`, tag anotado,
  CI verde `53149541642`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `2b95f1b36c2cf0b10ebb7b3ff2d759ae0b1cf77c71b967a66b9219667193a037`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `8611dd18630b5167e7db34675027a185fb0f2087788303fd5ca3d7a1ab18cbb5`,
  backups prev93/prev94), `lphant.service` activo, web 302 `/login`
  (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK. `MemoryCurrent` 985,407,488 B antes del
  despliegue y 49,811,456 B a 1 s tras reiniciar (VmRSS 19,624 kB, 21 hilos),
  `Startup diag: shared cache exact=3 grace=1 miss=0 deferred=0; hashed 0 in
  0 ns; bt restore 49.2 ms (1 torrent(s), state initializing=1, settled
  252.8 ms)`, `Shared offered: 4` y `Kad shared: 4 source(s), 21 keyword(s)`.

## 0.5.84 — 2027-01-01

Release que libera la page cache tras hashes secuenciales de ficheros grandes
(publicada en GitHub el 2027-01-01).

### Added
- Nuevo módulo `lphant_core::page_cache` con avisos `posix_fadvise`:
  `advise_sequential` (`POSIX_FADV_SEQUENTIAL`) antes de leer y
  `advise_dontneed` (`POSIX_FADV_DONTNEED`) tras hashear ficheros de al menos
  `CACHE_ADVISE_MIN_BYTES` (16 MiB); `cfg(unix)` usa la llamada POSIX y el
  resto de plataformas compila con no-op seguro.
- `lphant_core::ed2k::hash_file` aplica ambos avisos al hashing secuencial de
  ficheros grandes (`SharedFolders` y trabajos en segundo plano de la CLI),
  descartando páginas limpias de caché sin modificar el fichero ni los
  descriptores abiertos, por lo que seeding y descargas no se ven afectados.

### Changed
- Tests: **595** (+4: umbral de 16 MiB, avisos sobre fichero real sin alterar
  su contenido, mapeo de errores POSIX y hash de fichero grande por la ruta
  con avisos); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.84` publicada en GitHub (commit `69edf59`, tag anotado,
  CI verde `53147881383`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `5555f97b636683ee88c633202c6088bef4158aa79e7a28ef4ff87cfbd335abce`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `323cb27f3c0f8096814bd16f48a511595530b1026ce23af0e6e09739a18ad481`,
  backups prev92/prev93), `lphant.service` activo, web 302 `/login`
  (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf34...c234d7b3e`), `lphant_status` por MCP OK. `MemoryCurrent`
  medido en `opi5`: 804,921,344 B antes del despliegue y 91,758,592 B a 30 s
  tras reiniciar (pico 95,207,424 B; 112,021,504 B tras la poda), con
  `read_bytes` 76,541,952 B, `Startup diag: shared cache exact=3 grace=1
  miss=0 deferred=0; hashed 0 in 0 ns; bt restore 64.9 ms ... settled 269.1
  ms`, `Shared offered: 4` y `Kad shared: 4 source(s), 21 keyword(s)`.

## 0.5.83 — 2027-01-01

Release que evita rehashes/relecturas completas de ficheros compartidos
enormes al reiniciar (publicada en GitHub el 2027-01-01).

### Added
- `lphant_bittorrent::inspect_fastresume_bitv` valida antes de restaurar que
  cada `.bitv` persistido de librqbit tiene la longitud exacta de piezas de su
  `.torrent` hermano y avisa de los inválidos; `BtSession::fastresume_report()`
  expone el resumen y el log `bt restore:` incluye `fastresume bitv valid=...
  invalid=...`.
- La ventana de gracia de `mtime` de `SharedFolders` cubre también el toque
  de `mtime` que hace librqbit (`ensure_file_length`) al terminar una
  restauración lenta/full check (mientras está activa y durante 120 s tras
  asentarse), evitando rehashear el ISO de 193 GiB si el restore tardó más de
  los 120 s originales; cambios de tamaño o ediciones posteriores siguen
  invalidando la caché.

### Changed
- Tests: **591** (+4: validez de `.bitv` frente a metadatos, fastresume tras
  toque de `mtime` con bitfield intacto, gracia de `SharedFolders` con restore
  lento y matriz de ventanas de gracia); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- Release: `v0.5.83` publicada en GitHub (commit `fced791`, tag anotado,
  CI verde `53146356526`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `208489fd7f4e8ef6b7f2eac5d7e75b16e5b3617d5136237026b7d6b531563b82`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `5753a267fef0a041e7dd1db714999a0b2fe0a3eea893fc3751107c281fd73721`,
  backups prev91/prev92), `lphant.service` activo, web 302 `/login`
  (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf34...c234d7b3e`), `lphant_status` por MCP OK. Reinicio verificado:
  `read_bytes` 48,357,376 B a 1 s y 55,451,648 B a 5 s (< 2 GB), CPU 1 s a
  5 s, `bt restore: 69 ms ... fastresume bitv valid=1 invalid=0` (settled
  293.9 ms), `shared cache exact=3 grace=1 miss=0 deferred=0; hashed 0 in
  0 ns`, `Shared offered: 4` y `Kad shared: 4 source(s), 21 keyword(s)`.

## 0.5.82 — 2027-01-01

Release de instrumentación de arranque para diagnosticar rehashes grandes de
`SharedFolders` y la restauración de torrents BitTorrent (publicada en GitHub
el 2027-01-01).

### Added
- `Session` mantiene diagnósticos de arranque con decisiones de caché de
  `SharedFolders` (`exact`, `grace` por `mtime` de arranque, `miss`/hash y
  `deferred`), bytes y tiempo acumulados de hashing, y tiempo/estado inicial
  de restauración de torrents BitTorrent (incluido el tiempo hasta dejar de
  estar `initializing`).
- `status` muestra la línea `Startup diag:` con esos contadores; `/metrics`
  expone `lphant_shared_hash_cache_hits_total{kind="exact|grace"}`,
  `lphant_shared_hash_misses_total`, `lphant_shared_hash_deferred_total`,
  `lphant_shared_hash_bytes_total`,
  `lphant_shared_hash_duration_seconds_total`,
  `lphant_bittorrent_restore_duration_seconds`,
  `lphant_bittorrent_restore_settled_seconds`,
  `lphant_bittorrent_restored_torrents` y
  `lphant_bittorrent_restore_state_info`; `/api/status` añade `startup_diag`.
- Logs `shared cache:`, `shared hash:` y `bt restore:` para localizar qué
  fichero se hashea y cuánto tarda el arranque en `opi5`.

### Changed
- Tests: **587** (+2: decisiones de caché/gracia y bytes/tiempo hasheados;
  restauración BitTorrent con tiempo y estado inicial); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.82` publicada en GitHub (commit `207df90`, tag anotado,
  CI verde `53144003680`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `1de7270d454b3627d9e90ee52021af6a9546fd47c2cb32a30e03fbd3801ef2a5`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `5b0cbec0b402878827295e48cfa158d77a18afd00419d6939edf34806c12b1a9`,
  backups prev90/prev91), `lphant.service` activo, web 302 `/login`
  (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf34...c234d7b3e`) y `lphant_status` por MCP OK. `Startup diag`
  observado en `opi5`: `exact=3 grace=1 miss=0 deferred=0`, `hashed 0 in
  0 ns`; BT restore 290.3 ms (`initializing=1`, settled 495.0 ms).

## 0.5.81 — 2027-01-01

Release de auditoría final del roadmap y cierre documental (publicada en
GitHub el 2027-01-01).

### Changed
- Auditoría final: cola activa de `NEXT.md` vacía, README/engine README/
  ROADMAP/ROADMAP-REMAINING/NEXT/CHANGELOG coherentes en versión `0.5.81` y
  **585 tests**, `analysis/amule-transmission-study.md` actualizado con el
  estado implementado y el backlog opcional restante, y verificado que
  `rust/` no está trackeado.
- Verificación de `opi5` (solo lectura): `v0.5.80` activo, `config.xml`
  intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  listeners `*:4662`/`*:4711` dual-stack, web 302 `/login` por IPv4/IPv6,
  `lphant_status` por MCP OK y backups `prev88`/`prev89` (2 de cada tipo).
- Verificación local autenticada de web/API: `/metrics` 200 Prometheus,
  `/api/v1/status` 200 JSON, `POST /api/v1/config/MaxConnections` 200 con
  valor válido y 409 con valor rechazado; sin sesión todas las rutas redirigen
  302 a `/login`.
- Tests: **585** (sin cambios de código de producción); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.81` publicada en GitHub (commit `79741fa`, tag anotado,
  CI verde `53135749826`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `165e4a0f0294da7a0dae07bc19e1ef6a12c1720bfd96008205bb8b775eb1c021`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `8c7205b61f88951f63cd1393b57ff90de9258bc8b8f6df28770d617f52be8d70`,
  backups prev89/prev90), `lphant.service` activo, web 302 `/login`,
  `config.xml` intacto (`IPFilterEnabled=False`) y `lphant_status` por MCP OK.

## 0.5.80 — 2027-01-01

Release que añade A4AF mínimo (reutilización de un peer encolado para otro
fichero pendiente) en eDonkey (publicada en GitHub el 2027-01-01).

### Added
- Nuevo módulo `lphant_ed2k::a4af` con planificador determinista A4AF:
  cuando un peer encolado no tiene bloque/parte útil (sin chunk local sin
  reclamar o `FileStatus` del peer sin piezas necesarias) o el fichero queda
  sin fuentes activas conectadas, elige otro fichero pendiente con fuente
  común y bloques útiles, con presupuesto compartido de **2 swaps por peer**
  (`A4afPeerLimit`).
- `prepare_peer_download_with_queue_callback` y
  `switch_peer_download_with_queue_callback` en `lphant-ed2k::downloader`
  permiten diferir la espera de `QueueRanking` y reutilizar la misma conexión
  TCP enviando `SetRequestFileId`/`StartUploadRequest` del nuevo fichero,
  validando `FileState`/hashset y esperando su slot de subida.
- `Ed2kService` registra los objetivos de transferencia activos y comparte
  fuentes/notificaciones entre ficheros; la descarga A4AF escribe en el
  `.part` del fichero destino, emite progreso/completado una sola vez y
  aplica cuarentena/reputación al peer según el resultado real.
- Alcance: A4AF mínimo secuencial sobre conexiones ya encoladas; no hay
  descarga simultánea de varios ficheros por conexión ni transferencia de
  cola en servidor, el fichero original sigue su política normal de reintento
  y la `UploadFairQueue` de subida no se modifica.

### Changed
- Tests: **585** (+6: planificador A4AF/triggers/fuente común/límite por peer,
  conmutación de conexión encolada en `downloader` y prueba de servicio con
  dos peers mock que completa el fichero destino reutilizando la conexión);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.80` publicada en GitHub (commit `f297df0`, tag anotado,
  CI verde `53134977242`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `66f11a158314f52458cc9c718ace4cba9495c56b2796d7c14a2ba6219af8fa1f`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `10990047927d58798f5d02a367e3ff06592f66926a396ce4461983a0d670e59a`,
  backups prev88/prev89), `lphant.service` activo, web 302 `/login`,
  `config.xml` intacto (`IPFilterEnabled=False`) y `lphant_status` por MCP OK.

## 0.5.79 — 2027-01-01

Release que añade listener TCP de subida eDonkey dual-stack IPv6/IPv4 con
normalización de peers IPv4-mapped (publicada en GitHub el 2027-01-01).

### Added
- El listener TCP de subida eDonkey intenta enlazar un socket dual-stack
  `[::]:puerto` (`IPV6_V6ONLY=0` y `SO_REUSEADDR` mediante `socket2`) y cae a
  `0.0.0.0:puerto` si IPv6 no está disponible o no puede ser dual-stack,
  exponiendo la dirección real enlazada en `listen_addr()`/`status`.
- Normalización de direcciones IPv4-mapped (`::ffff:a.b.c.d`) a IPv4 para
  aplicar `IpFilter` y la reputación de peers a conexiones IPv4 aceptadas por
  el socket dual-stack; se mantiene intacta la compatibilidad de `Hello` y
  subidas IPv4.
- Alcance: el protocolo eDonkey transporta direcciones/IDs IPv4 (Hello,
  fuentes, callback y SourceExchange); los peers nativos IPv6 pueden conectar
  por TCP y quedan sujetos al IP filter IPv6, pero no hay enrutado/callback
  IPv6 global ni entrada de reputación IPv6.

### Changed
- Tests: **579** (+5: normalización IPv4-mapped, conexión local IPv4/IPv6 por
  el listener dual-stack, IP filter y reputación sobre peer IPv4-mapped y
  fallback IPv4 cuando el dual-stack no está disponible);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.79` publicada en GitHub (commit `4b559ab`, tag anotado,
  CI verde `53133636612`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `d9b04a1f5878e884fe3f40d09da5b6f476a52864df057d618f0c928c84ed6ca5`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `32d682f371b1edb3ebfae0fd761df6211f59d822037517cd2d1226e92a53ed60`,
  backups prev87/prev88), `lphant.service` activo, listener TCP de subida
  eDonkey en `*:4662` dual-stack, web 302 `/login`, `config.xml` intacto
  (`IPFilterEnabled=False`) y `lphant_status` por MCP OK.

## 0.5.78 — 2027-01-01

Release que expone el callback LowID existente en CLI y API REST (publicada en GitHub el 2027-01-01).

### Added
- Comando CLI `callback <client-id-u32|hex>` (decimal, `0x...` o hex sin
  prefijo) que solicita `CallBackRequest` (0x1C) al servidor conectado
  (servicio eDonkey en segundo plano o conexión directa foreground), valida
  `CallBackRequested` (0x35, 6 bytes, IP/puerto no nulos), muestra
  `<ip>:<puerto>` y registra el error (`callback: ...`/`callback_error`)
  cuando no hay servidor o la respuesta es inválida; timeout de 5 s.
- `Connection::request_callback_response` y `Session::request_callback` como
  API/servicio auxiliar reutilizable; `POST /api/v1/callback/{client-id}`
  autenticada reutiliza la allow-list/reenvío de `/control` con respuesta
  JSON consistente.
- `CallbackResponse::parse` rechaza respuestas con IP o puerto cero además de
  payloads de longitud distinta a 6 bytes.
- Alcance: NAT-T completo (agujeros UDP/buddy) queda fuera de esta tarea y no
  se valida contra red real.

### Changed
- Tests: **574** (+5: parser de `callback` decimal/hex/errores, callback
  directo con servidor mock, respuesta malformada/sin servidor, callback vía
  servicio eDonkey y API v1 web); `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` verdes.
- Release: `v0.5.78` publicada en GitHub (commit `0f2165f`, tag anotado,
  CI verde `53132528031`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `03c994288bd461a56ffa263bd321d35d7aebf9d984c24a8a2e43517beff94d41`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `a53cd7dddc1fede79ee827ec0abdc65f6ecd1ff7cf2fc73d66939916361ab7f4`,
  backups prev86/prev87), `lphant.service` activo, web 302 `/login`,
  `config.xml` intacto (`IPFilterEnabled=False`) y `lphant_status` por MCP OK.

## 0.5.77 — 2027-01-01

Release que añade la preasignación opcional de `.part` y ficheros híbridos
con `PreallocateFiles` (publicada en GitHub el 2027-01-01).

### Added
- Nueva propiedad booleana `PreallocateFiles` (default `False`; esquema de
  configs nuevas pasa a 53 claves), grupo **Files** en la web.
- `PartFileStore::open_with_preallocate` y `HybridFile::open_with_preallocate`
  reservan el rango completo con `posix_fallocate` al crear un `.part` o
  fichero híbrido nuevo cuando la opción está activa; si el sistema o
  filesystem no lo soporta (o falta espacio) se cae de forma segura a un
  `set_len` sparse. Las configs existentes sin la clave no se reescriben y
  conservan el comportamiento sparse.
- La preasignación se aplica a la persistencia de cola eDonkey
  (`save_to_dir`/`save_pending_to_dir` con variante `_with_preallocate`),
  descargas directas, `Ed2kConfig.preallocate_files` y el `.part` híbrido
  (eDonkey/BitTorrent); nunca reasigna ni trunca ficheros reanudados, preserva
  fastresume, cancelación/borrado y las comprobaciones de espacio en disco.

### Changed
- Tests: **569** (+6: preasignación/fallback y reanudación en core,
  persistencia de cola eDonkey, ciclo creación/reanudación/borrado híbrido,
  ciclo de vida `.part` con guard de disco y config legada sin reescribir);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.77` publicada en GitHub (commit `f39a933`, tag anotado,
  CI verde `53131425476`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `3e21ed9276bd327d9ac02366ddb7fa2983948fd95f7e6ec0cf356fc06e163eb2`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `fbc9010d21678979939c7911c2c1978a1df2c596d86b5965c515c39e69cd4318`,
  backups prev85/prev86), `lphant.service` activo, web 302 `/login`,
  `config.xml` intacto y `lphant_status` por MCP OK.

## 0.5.76 — 2027-01-01

Release que añade el límite de escritura compartido `MaxWriteRate` para
descargas (publicada en GitHub el 2027-01-01).

### Added
- Nueva propiedad `MaxWriteRate` (`float`, KB/s, `0` = ilimitado, default
  `0`; esquema de configs nuevas pasa a 52 claves), grupo **Network** y
  unidad `KB/s` en la web. Las configs existentes sin la clave no se
  reescriben y se comportan como ilimitadas.
- Limitador `TokenBucket` compartido de escritura aplicado a escrituras de
  payload eDonkey (`WriteLimitedStore` sobre `PartFileStore`) e híbridas
  eDonkey/BitTorrent (`HybridFile`, ambas redes), recalculado en `tick` y
  `setconfig` (cambios en caliente).
- `status` muestra `Write limit: <N> KB/s` o `Write limit: unlimited`;
  `/metrics` expone `lphant_write_limit_bytes_per_second` y
  `lphant_write_bytes_total`, y `/api/status` incluye
  `write_limit_bytes_per_second` y `write_bytes`.
- Alcance: las escrituras internas de torrents nativos gestionadas por
  librqbit no interceptan el limitador; el presupuesto cubre descargas
  eDonkey y el `.part` compartido híbrido (eDonkey y BitTorrent).

### Changed
- Tests: **563** (+5: cálculo de `MaxWriteRate`, token bucket compartido,
  integración eDonkey/híbrido y defaults/migración/config web);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.76` publicada en GitHub (commit `d3e0ad6`, tag anotado,
  CI verde `53130023686`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `fc2ab4ef9ad7cd42ceeb8ca0acba1137581005c7bd89d3bc264092aeedc95e56`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `35d7ae3866e2de5c0e2a4f7b62ec204ab2b92b2562729c637066de646c37877c`,
  backups prev84/prev85), `lphant.service` activo, web 302 `/login`,
  `config.xml` intacto y `lphant_status` por MCP OK.

## 0.5.75 — 2027-01-01

Release que añade listener UDP dual-stack IPv6/IPv4 a Kad con fallback IPv4 y
normalización de direcciones IPv4-mapped (publicada en GitHub el 2027-01-01).

### Added
- `KadNode::bind` (y `KadService::start`) intenta enlazar UDP dual-stack
  `[::]:puerto` con `IPV6_V6ONLY=0` mediante `socket2` para direcciones
  comodín y cae a `0.0.0.0:puerto` si IPv6 no está disponible o no puede ser
  dual-stack.
- Normalización de direcciones IPv4-mapped (`::ffff:a.b.c.d`) a IPv4 `u32` en
  `ip_from_addr` para fuentes, contactos y respuestas firewall, y envío a
  contactos IPv4 mapeados desde el socket dual-stack.

### Changed
- Tests: **558** (+3: recepción IPv4 por socket dual-stack con normalización,
  fallback IPv4 con IPv6 bloqueado y recepción IPv4 en `KadService`);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.75` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256 `74d5d81f9df805634f2a84df9be4f39957371ef7ccc41b735279af348e1e8172`).

## 0.5.74 — 2027-01-01

Release correctiva del listener dual-stack web: activa `SO_REUSEADDR` en el
socket IPv6 para que un reinicio del servicio no caiga a IPv4 por sockets en
`TIME_WAIT` (publicada en GitHub el 2027-01-01).

### Fixed
- `WebServer::bind_dual_stack` configura `set_reuse_address(true)` antes de
  enlazar `[::]:port`, manteniendo el listener dual-stack IPv6/IPv4 tras
  reinicios con conexiones web recientes; sigue cayendo a `0.0.0.0:port` si
  IPv6 no está disponible.

### Changed
- Tests: **555**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.74` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256 `349cfa2364f54059f96208d09d1ef54ff70143b50473772041acb4088cf083a9`).

## 0.5.73 — 2027-01-01

Release que añade listener dual-stack IPv6/IPv4 al front-end web con fallback
IPv4 (publicada en GitHub el 2027-01-01).

### Added
- `WebServer::bind_dual_stack(port)` intenta enlazar `[::]:port` con
  `IPV6_V6ONLY` desactivado para aceptar IPv4 e IPv6; si IPv6 no está
  disponible o no puede ser dual-stack, cae a `0.0.0.0:port`.
- `Session::start_web` usa el bind dual-stack y expone la dirección real
  enlazada en `web_addr`/`web: http://...`.

### Changed
- Tests: **555** (+1 web: conexión IPv4 e IPv6 cuando está disponible sobre el
  listener dual-stack, manteniendo los tests web existentes);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.73` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256 `ee98792670d85fedc227d8e6cceec2aed3aff69411569a75dc0c3a451d154719`).

## 0.5.72 — 2027-01-01

Release que amplía la API REST `/api/v1` autenticada con prioridad de
compartidos, recarga/carga de servidores y configuración (publicada en GitHub
el 2027-01-01).

### Added
- `POST /api/v1/shared/{hash}/priority` con body JSON `{"priority":0|1|2|3|5}`
  (hash MD4 de 32 hex; reutiliza la allow-list de `sharedpriority`).
- `POST /api/v1/servers/refresh` y `POST /api/v1/servers/load`: carga desde
  JSON `{"url":"http://..."}` o multipart/body `server.met`, reutilizando la
  validación, descarga y el import `servers import` existentes.
- `POST /api/v1/config/{key}` con body JSON `{"value":"..."}` limitado a claves
  existentes no readonly (`ID`/`KadID`/`KadIP`) y sin `RemotePassword`.
- Auth por la sesión/cookie web existente; respuestas JSON consistentes
  `{ok,command,result}` con códigos 200/202 en éxito, 400 en validación o
  claves no escribibles, 404 en índice/clave inexistente, 405 en método
  incorrecto, 409 en rechazo del daemon/socket y 502 en fallo de descarga URL.

### Changed
- Tests: **554** (+3 HTTP: auth, validación y foreground de shared/servers/
  config; carga por URL con mock HTTP; reenvío y conflictos por socket daemon);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.72` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256 `f7c8431f8865695bfd29f45f5bbcbbe8d577f69432ed41c7d10b899a8bbe420d`).

## 0.5.71 — 2027-01-01

Release que añade la API REST `/api/v1` autenticada de control de descargas,
torrents y conexión de servidor (publicada en GitHub el 2027-01-01).

### Added
- API REST `/api/v1` autenticada con la misma sesión de la web:
  `POST /api/v1/downloads/{index}/{stop|resume|cancel}`,
  `POST /api/v1/bittorrent/{id}/{pause|resume|remove}` (body JSON opcional
  `{"delete_files":bool}`), `POST /api/v1/connect/{index}` y
  `POST /api/v1/disconnect`.
- Respuestas JSON consistentes `{"ok":bool,"command":string|null,"result":string}`
  con códigos `200` (ejecutado en daemon), `202` (encolado en foreground),
  `400` (petición/JSON/acción inválida), `404` (índice/torrent/servidor
  inexistente), `405` (método no POST) y `409` (rechazo del daemon o error del
  socket de control).
- Los endpoints reutilizan la allow-list de `/control` y su reenvío al socket
  del daemon o cola de comandos foreground, sin abrir comandos nuevos.

### Changed
- Tests: **551** (+3 HTTP: auth/validación/errores, acciones válidas en
  foreground y reenvío/conflictos en daemon); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- Release: `v0.5.71` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256 `6bf33518d140461dbc4aa34b22f38171be7a22540e560034ecc5625bd2151c7f`).

## 0.5.70 — 2026-12-30

Release con listener BitTorrent dual-stack IPv4/IPv6 (publicada en GitHub el
2026-12-30).

### Added
- `BtSession::new` intenta bind dual-stack `[::]:BTListenPort` (IPv6 wildcard
  con dual-stack de librqbit) y cae a `0.0.0.0` si IPv6 no está disponible;
  `BtSession::listen_addr()` expone la dirección real enlazada.

### Changed
- Tests: **548** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.70` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `588cc2b6f1366ebe366124fab2205e9f15ee8d3066e130cf73510c572e8b7b1d`).

## 0.5.69 — 2026-12-30

Release que añade script de finalización de torrents y respeta
`BTAutostartTorrents` al añadir manualmente (publicada en GitHub el
2026-12-30).

### Added
- Nueva propiedad `BTCompletedScript` (ruta de ejecutable, vacía = desactivada;
  esquema pasa a 51 claves; grupo BitTorrent en la web): al completarse un
  torrent se ejecuta una vez por info-hash con argumentos `ruta`, `hash` y
  `directorio`, en hilo propio y sin bloquear `tick`.
- `BtSession::add_url_paused` y `bt add` pausado cuando
  `BTAutostartTorrents=False`.

### Changed
- Tests: **547** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.69` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `081d7e97eee16ab3f7bcd2c3931445fdb3e7422284d46fd60b504d479456a69f`).

## 0.5.68 — 2026-12-30

Release que añade límite de siembra inactiva en BitTorrent (publicada en
GitHub el 2026-12-30).

### Added
- Nueva propiedad `BTSeedIdleTimeout` (minutos, `0` desactiva; esquema pasa a
  50 claves), agrupada en BitTorrent en la web con unidad `min`.
- `Session::enforce_bt_seed_idle` en `tick`: pausa torrents completados en
  estado `live` tras N minutos sin subida (sin cambios en `uploaded_bytes`
  ni velocidad de subida), reinicia el contador con actividad y lo limpia al
  desactivar o dejar de sembrar.

### Changed
- Tests: **546** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.68` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `7247128fc053dff475baf8d376d568e504733c38fa3e9c9e037f8064e06a5629`).

## 0.5.67 — 2026-12-30

Release que implementa `BTCopyToIncoming` para copiar torrents completados a
la carpeta de compartidos (publicada en GitHub el 2026-12-30).

### Added
- `Session::poll_bt_copy_to_incoming` en `tick`: cuando
  `BTCopyToIncoming=True`, copia cada torrent completado (fichero o árbol de
  directorios, sin sobrescribir existentes) desde el directorio BitTorrent a
  `SharedFolders[0]`, registra `bt_copied` por info-hash y reintenta fallos
  cada 60 s.

### Changed
- Tests: **545** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.67` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `dca5ae485fe9c9a3cf5f3556d45f274a945c52b77e667199f8af63cf0923b8a2`).

## 0.5.66 — 2026-12-30

Release que añade PCP (RFC 6887) como backend de port forwarding entre
NAT-PMP y UPnP (publicada en GitHub el 2026-12-30).

### Added
- Nuevo `crates/portmap/src/pcp.rs`: codificación/parseo de MAP (60 bytes,
  IPv4-mapped), códigos de resultado, nonce aleatorio de 12 bytes y cliente
  UDP/5351 con reintentos.
- `MappingBackend::Pcp`, backend `Pcp` con leases/nonces para renovar y
  borrar mappings (`lifetime=0`, mismo nonce), integrado en
  `PortForwardService` como fallback tras NAT-PMP y antes de UPnP IGD.

### Changed
- Tests: **544** (+2); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.66` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `beba19d2ab38d29ae664fbe4fae19b2a384ff363418e0710f785dbbf97f63e4d`).

## 0.5.65 — 2026-12-30

Release que persiste los comentarios/valoraciones locales y aprendidos de
peers en `file_notes.state` (publicada en GitHub el 2026-12-30).

### Added
- Sidecar `file_notes.state` (magic `LPHNOTE1`) junto a `config.xml` con
  hash, comentario y rating por fichero; carga tolerante a ficheros ausentes
  o corruptos y escritura ordenada determinista.
- `Session` aplica las notas guardadas a descargas restauradas y a ficheros
  compartidos (`sync_shared_folders`), recuerda notas recibidas de peers vía
  `OP_FILEDESC` en eventos de transferencia y elimina la entrada al limpiar
  comentario y rating.

### Changed
- Tests: **542** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.65` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `b807fa596c8b1289c7f0277cd72e9fd2f5071e8a6416230b2d9f951509abc44b`).

## 0.5.64 — 2026-12-30

Release de notas Kad (comentarios/valoraciones distribuidas) para ficheros
compartidos (publicada en GitHub el 2026-12-30).

### Added
- Soporte Kad2 de notas: `KADEMLIA2_SEARCH_NOTES_REQ` (`0x35`) y
  `KADEMLIA2_PUBLISH_NOTES_REQ` (`0x45`), `KadNote`/`KadValue::Note` con
  tags `TAG_FILENAME`, `TAG_FILESIZE`, `TAG_FILERATING` (`0xF7`) y
  `TAG_DESCRIPTION` (`0x0B`), reemplazo por `source_id` en `ValueStore`.
- `KadService::publish_note` / `lookup_notes` (búsqueda iterativa como
  fuentes/keywords) y `KadSharedPublisher` publica notas de compartidos con
  TTL de 5 h/reintento 60 s, retirándolas al borrar comentario/rating.
- Comando `kad notes <key-hex>` con salida de nombre, rating, comentario y
  `source_id`.

### Changed
- Tests: **541** (+2); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.64` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `a9cd67d73774693f94baba6a2135a661fc3e1b226c5696af1cded3c5d3ee079a`).

## 0.5.63 — 2026-12-30

Release de comentarios, valoraciones y nombres alternativos de ficheros
eDonkey (publicada en GitHub el 2026-12-30).

### Added
- Intercambio eMule `OP_FILEDESC`: el downloader adjunta al `Download`
  comentario/rating recibidos de peers; el uploader envía comentario/rating
  de `SharedFile` si el peer anuncia `comments_version >= 1` (hello `0xFA`).
- `Download.comment`/`Download.rating` persistidos como tags nombrados
  `lphantComment`/`lphantRating` en `.part.met`, con parser tolerante a
  UTF-8/Latin-1 y rating limitado a `0..=5`.
- Rating de resultados de búsqueda eDonkey (`0xF7`, byte bajo / 51) visible
  en `displaysearch`.
- Comandos `setcomment <n> <texto>` y `setrating <n> <0-5>`; `filecomments`
  muestra rating/comentario y `filenames` incluye nombres alternativos de
  resultados eDonkey/Kad para el mismo hash.
- `Ed2kService::set_shared_note` sincroniza notas con ficheros compartidos
  (incluido el refresco de `SharedFolders`).

### Changed
- Tests: **539** (+6); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.63` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `615747c2e88ee9d8c76789be9b48d415a04957c8eaa3e6ff96cc7845f20e9ec2`).

## 0.5.62 — 2026-12-30

Release que sirve contenido de ficheros compartidos por HTTP con `Range`
(publicada en GitHub el 2026-12-30).

### Added
- `GET /api/v1/shared/{hash}/content` autenticado: descarga completa
  (`200 OK`) o parcial (`206 Partial Content`) con `Accept-Ranges`,
  `Content-Length`, `Content-Range` y streaming por bloques sin cargar el
  fichero en memoria.
- Soporte de `bytes=inicio-fin`, `bytes=inicio-` y sufijo `bytes=-N`;
  rangos inválidos/múltiples responden `416 Range Not Satisfiable` con
  `Content-Range: bytes */tamaño`.

### Changed
- Tests: **533** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.62` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `a07bb46038b163709089c881bb42ed43669c18df724a50754c757ee69b4dbf27`).

## 0.5.61 — 2026-12-30

Release de API web versionada y eventos en tiempo real (publicada en GitHub
el 2026-12-30).

### Added
- Alias `GET /api/v1/status` con el mismo JSON de estado que `/api/status`.
- `GET /api/v1/events` (SSE autenticado): evento inicial `status`, nuevos
  eventos cuando cambia el JSON, `id` incremental, `retry: 5000` y
  keepalive cada 2 s mientras el cliente siga conectado.

### Changed
- Tests: **532** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.61` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `6f5e79527a9c045f276d0a23ef243d9c17fbc0b7bbebb30461b77a61f585a037`).

## 0.5.60 — 2026-12-30

Release que añade límites alternativos con horario semanal al estilo
Transmission (publicada en GitHub el 2026-12-30).

### Added
- Seis propiedades de configuración (esquema pasa a 49 claves):
  `AltSpeedEnabled`, `AltDownloadRate`, `AltUploadRate`,
  `AltScheduleStart`, `AltScheduleEnd` y `AltScheduleDays`.
- Scheduler local (`localtime_r`, `HH:MM`, días `Mon..Sun`/`weekdays`/
  `weekends`) con ventanas diurnas y nocturnas que cruzan medianoche.
- `RateControl` recalcula los límites efectivos en `tick` y al cambiar
  configuración, aplicándolos a eDonkey y BitTorrent; `status` muestra
  `Alt speeds: active|inactive (inicio–fin, días)`.

### Changed
- Tests: **531** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.60` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `f040e86ca3bcbd1c3fef169ebe31587f34aa7e3d54a74f385a7da9cf4d99e58f`).

## 0.5.59 — 2026-12-30

Release que añade carpeta vigilada de torrents (`BTWatchDir`) al estilo
Transmission (publicada en GitHub el 2026-12-30).

### Added
- Nueva propiedad por defecto `BTWatchDir` (string vacío = desactivada;
  el esquema pasa a 43 claves), agrupada en BitTorrent en la web.
- `Session::poll_bt_watch_dir` en `tick` (cada 2 s): importa `.torrent`
  nuevos/modificados de `BTWatchDir`, respeta `BTAutoaddTorrents` y
  `BTAutostartTorrents` (si es `false` los añade pausados), no duplica
  ficheros ya procesados sin cambios y registra errores por ruta.

### Changed
- Tests: **530** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.59` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `3ee21b9523ab48a7378560f194f61b81c575b31543daed3e16ffe1218342db93`).

## 0.5.58 — 2026-12-30

Release que aplica el límite de ratio de siembra de BitTorrent (publicada en
GitHub el 2026-12-30).

### Added
- `BtSession::enforce_seed_ratio(percent)` pausa torrents completados en
  estado `live` cuando `uploaded / downloaded` alcanza `BTSeedRatio`
  (porcentaje; `0` desactiva la comprobación); los torrents sin bytes
  descargados/comprobados siguen sembrando.
- `Session::tick` aplica `BTSeedRatio` en cada ciclo (config por defecto
  `200` = 2.0) y registra `bt: paused torrent N after reaching R% seed ratio`.

### Changed
- Tests: **529** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.58` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `efd5b72cc5403af66f11eb64ea6d046811371a4337976539ed3d731f4f7c5e49`).

## 0.5.57 — 2026-12-30

Release de observabilidad web: endpoint Prometheus `/metrics`, estado de
disco/reputación en la API/UI y copia completa de telemetría al snapshot web
(publicada en GitHub el 2026-12-30).

### Added
- `GET /metrics` autenticado (misma sesión que la web) con formato de texto
  Prometheus 0.0.4: build, conexión eDonkey/HighID, descargas/uploads por
  estado, velocidades, bytes, compartidos, BitTorrent, Kad, disco libre,
  reputación por corrupción y port forwarding.
- `WebState` expone `disk_free_bytes` y `reputation` (`ReputationRow`);
  `render_json` añade `disk_free_bytes` y `reputation`; la página de estado
  muestra `Disk free` y `Peer reputation` (i18n es/eu/fr).

### Fixed
- `copy_snapshot` conserva `port_forward`, `ip_filter`, `disk_free_bytes` y
  `reputation` al refrescar el estado web (antes se perdían en cada refresco).

### Changed
- Tests: **528** (+2); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.57` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `7a62cf3b95d090818777a2ae7bae782dfcbe7eabd27ed12cbb6af5bb9e643668`).

## 0.5.56 — 2026-12-30

Release que protege el disco con comprobación de espacio libre antes de
iniciar/reanudar descargas (publicada en GitHub el 2026-12-30).

### Added
- Nuevo módulo `disk` en CLI: sonda `statvfs` del directorio temporal con
  reserva de seguridad de 16 MiB y error explícito `insufficient disk space`
  indicando bytes necesarios/disponibles.
- `start_transfer`, `start_transfer_with_sources` y el arranque de descargas
  híbridas comprueban el espacio restante (`size - progress`) antes de lanzar
  workers; muestreo cacheado cada 30 s en `tick` y línea `Disk free` en
  `status`.

### Changed
- Tests: **526** (+2); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.56` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `e49af1e4fa30f360d0f264dc1bcb869f4e24051a1b1c08dad4dba46dd02bef87`).

## 0.5.55 — 2026-12-30

Release que añade reputación de peers por corrupción y bans temporales
(publicada en GitHub el 2026-12-30).

### Added
- Nuevo `lphant_ed2k::PeerReputation` (umbral 32% de bytes corruptos al estilo
  `CorruptionBlackBox` de aMule): suma bytes buenos/corruptos por IP, banea
  1 h al superar el umbral, ignora bytes buenos durante el ban, resetea
  contadores al expirar y purga registros caducados.
- Integración en descargas eDonkey: el hash MD4 incorrecto de un chunk
  atribuye bytes corruptos a la fuente, el éxito suma bytes buenos, las
  fuentes baneadas se filtran de listas/cache/refrescos y los uploads
  entrantes de peers baneados se rechazan.
- `status` muestra `Peer reputation: N banned, X corrupt bytes (M tracked)`
  cuando hay actividad.

### Changed
- Tests: **524** (+4: 3 de reputación y 1 de integración); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.55` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `16aecea8a9c8a1a7b992ff37dc8e6ec19a8a711311a07aa2c472b3d7fc581713`).

## 0.5.54 — 2026-12-30

Release que limita y espacia las consultas UDP globales de fuentes
(`GlobalGetSources`) para no saturar ni ser bloqueado por servidores públicos
(publicada en GitHub el 2026-12-30).

### Added
- Nuevo `lphant_ed2k::GlobalSourceScheduler` inspirado en `GlobalSourceQueue`
  de aMule: presupuesto por servidor de 35 hashes/1300 s y 5 paquetes/min con
  recarga gradual, gap de 15 s para hashes nuevos y 60 s para antiguos,
  supresión del mismo hash durante 1300 s y round-robin de servidores por
  tick; los servidores conectados se excluyen del UDP global.
- Estado de tests: **520** (+5: 4 del scheduler y 1 del TTL global).

### Changed
- TTL de re-consulta de fuentes: 30 min para Kad y 15 min para UDP global
  (antes 60 s para ambos), evitando reasks agresivos.
- Tests: `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.54` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `c1b23a5322a1487a600da41a7668af17d17b9deda0e25b9f7966ecdb8dd53152`).

## 0.5.53 — 2026-12-30

Release que publica los ficheros compartidos en eDonkey/Kad y activa el
filtro de IPs/bloqueo de pares (publicada en GitHub el 2026-12-30).

### Added
- Publicación eDonkey `OP_OFFERFILES` (0x15): anuncia los ficheros
  compartidos con nombre, tamaño, `FileSizeHi` para >4 GiB y tipo; respeta
  `SRV_TCPFLG_LARGEFILES`, usa marcadores de fichero completo con
  `SRV_TCPFLG_COMPRESSION` y limita los lotes a 200 ficheros con pacing de
  60 s; se envía tras `IDChange` y al cambiar la lista compartida.
- Publicador Kad automático de ficheros compartidos: publica fuentes
  (`KadValue::Source`) y hasta 8 keywords del nombre por fichero, con
  intervalo de 5 h y reintento de 60 s si no hay nodos.
- Nuevo crate `lphant-ipfilter`: parser de `ipfilter.dat`/`ipfilter_static.dat`
  (eMule DAT IPv4/IPv6 con niveles, P2P plaintext, CIDR y `.gz`), reglas
  “la última gana” con umbral de nivel, `IpFilterHandle` para recarga en
  caliente y bloqueo en servidor eDonkey, fuentes/peers eDonkey, listener de
  subida y fuentes/objetivos UDP de sesión.
- CLI `ipfilter [status|reload]`; `IPFilterEnabled` recarga el filtro desde el
  directorio de `config.xml`; estado en `status` y en **Status** web
  (i18n es/eu/fr). `status` muestra `Shared offered`, `Kad shared` e
  `IP filter` cuando aplica.

### Changed
- `UserName` se usa como nick real en `ClientHello`/login eDonkey (antes se
  enviaba siempre `lphant-engine`).
- Tests: **515** (+13: 6 de `ipfilter`, 4 de eDonkey, 2 de sesión y 1 de UI);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.53` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256 `b0c96a7acd9da12726cf8330a4947e69b50c246b239aa275633225a183548ebd`).

## 0.5.52 — 2026-12-30

Release que activa el **port forwarding NAT-PMP/UPnP IGD** para eDonkey, Kad
y BitTorrent (publicada en GitHub el 2026-12-30).

### Added
- Nuevo crate `lphant-portmap`: cliente NAT-PMP (RFC 6886: dirección externa,
  mapeo TCP/UDP, renovación y borrado con reintentos) y UPnP IGD (SSDP,
  descripción XML, WANIPConnection/WANPPPConnection, AddPortMapping con
  reintento en conflicto 718, DeletePortMapping y GetExternalIPAddress, HTTP
  con chunked).
- `UPNPEnabled` (activo por defecto) arranca el mapeo en segundo plano de los
  listeners activos: eDonkey TCP/UDP, Kad UDP, BitTorrent TCP/UDP e híbrido
  TCP; renueva leases, reintenta tras fallos y elimina los mapeos al parar.
- `status` CLI y **Status** web muestran backend, gateway, IP local/externa,
  puertos mapeados y último error; etiquetas traducidas en es/eu/fr.

### Changed
- `ServiceConfig::enable_port_forwarding` activa el servicio desde el binario;
  los tests con `ServiceConfig::default()` no lanzan descubrimientos de red.
- Tests: **502** (+17: 13 de `portmap`, 3 de sesión/estado y 1 de UI);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.52` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `c860d291d3c09e64d228dd38153615909cff2fe7b2c445e69d98956724ae9f61`).

## 0.5.51 — 2026-12-28

Release que revierte la página BitTorrent dedicada y deja `/bittorrent` como
alias de **Home** (publicada en GitHub el 2026-12-28).

### Changed
- `/bittorrent` (y alias legacy) vuelve a renderizar `render_home` como antes;
  eliminada `render_bittorrent_page` y revertidos el guard `data-home-downloads`
  y el `successUrl` específico de BitTorrent.
- Se mantienen las mejoras de `v0.5.48` (HighID) y `v0.5.49` (MCP 22
  herramientas).
- Tests: **485**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.51` publicada en GitHub con paquete
  `lphant-engine-20261228.tar.gz` (SHA-256
  `d8850d2989dc2f7d8d3a7283f15f215aa42651e09a0dde7ddc11de26795c3ca2`).

## 0.5.50 — 2026-12-28

Release que da a `/bittorrent` una página **BitTorrent** dedicada en lugar de
reutilizar Home (publicada en GitHub el 2026-12-28).

### Added
- Nueva `render_bittorrent_page`: `<h1>BitTorrent</h1>`, formularios de alta
  unificados (magnet/URL `.torrent` y subida de `.torrent`), tabla **Torrents**
  (Info, Name, Network, Size, Progress, Speed, Peers, Controls) con detalle de
  cada torrent (peers, DHT, trackers, matches, attach) y tabla **Uploads** con
  filas solo de torrents. Vacío: `Empty — add a magnet link, torrent URL or
  .torrent file above.`.
- `HOME_SCRIPT` con guard `data-home-downloads` para no recargar la página
  BitTorrent por descargas eDonkey; en `/bittorrent` los `successUrl` de alta
  apuntan a `/bittorrent`.
- Tests: **485** (actualizados Home/alias y nueva página); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.50` publicada en GitHub con paquete
  `lphant-engine-20261228.tar.gz` (SHA-256
  `88ba66f691cec999c024fa6d43b6dc4897fdc264b43cb773c421cc0060fe1d0a`).

## 0.5.49 — 2026-12-28

Release que amplía el **MCP** a 22 herramientas con matching y BitTorrent
(publicada en GitHub el 2026-12-28).

### Added
- Nuevas herramientas MCP: `lphant_match` (candidatos cross-network de un
  torrent, con query opcional), `lphant_match_attach`, `lphant_bt_add`
  (magnet/URL/ruta local), `lphant_bt_trackers`, `lphant_bt_probe` y
  `lphant_bt_dht`; validación y prefijos de error (`bt add:`, `attach:`,
  `match-*`).
- Tests: **485** (+1 MCP con socket mock para las 6 nuevas); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.49` publicada en GitHub con paquete
  `lphant-engine-20261228.tar.gz` (SHA-256
  `bd995aaa12f64266361ca8352e2438b6ca6bcc6ac64399a92943023ebe3ff508`).

## 0.5.48 — 2026-12-28

Release que hace que una sesión nueva reintente un LowID transitorio si hay
puerto TCP anunciado (publicada en GitHub el 2026-12-28).

### Fixed
- `LowIdRetryHelper::new`: cuando el `ID` persistido es 0 pero se anuncia un
  `TCPPort` distinto de 0, se conceden los 3 reintentos de LowID (antes
  `remaining=0` aceptaba el primer LowID para siempre, dejando `opi5` en
  `HighID: False` hasta reconectar a mano). Con puerto 0 se sigue aceptando
  LowID a la primera.
- Test `reports_low_id_at_the_limit` con mock de 4 conexiones
  (LowID + 3 reintentos) y helper actualizado.
- Tests: **484**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.48` publicada en GitHub con paquete
  `lphant-engine-20261228.tar.gz` (SHA-256
  `f065ff5c3cbe86b2d8337f1a40019634d465674cbe75ef3e7815ed7474f0f80b`).

## 0.5.47 — 2026-12-28

Release que añade **Download all** en **Search** para encolar todos los
resultados encontrados (publicada en GitHub el 2026-12-28).

### Added
- Search: botón **Download all** (form `POST /search-download-all`) visible
  cuando hay resultados; encola todos los resultados eDonkey (`download 0..N`)
  y Kad (`kad download 0..M`). En modo daemon los comandos se envían en
  segundo plano por el socket de control para responder rápido; en foreground
  se añaden a `pending_commands`. `SEARCH_SCRIPT` lo mejora con toast
  `Added` y vuelve a `/search`.
- Traducción `Download all` (es/eu/fr); endpoint devuelve 400 si no hay
  resultados que descargar.
- Tests: **484** (actualizados foreground y daemon para download-all);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.47` publicada en GitHub con paquete
  `lphant-engine-20261228.tar.gz` (SHA-256
  `ada3036b334690c3012e78690e3e1126969b945e6cfe89cfcb5c40224fa45563`).

## 0.5.46 — 2026-12-27

Release que pule **Status** (publicada en GitHub el 2026-12-27).

### Changed
- Status: eliminado el kicker redundante `Server connection` sobre el título
  de estado y su clave i18n sin uso; refresco automático de 20 s a **5 s**.
- Tests: **484** actualizados; `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` verdes.
- Release: `v0.5.46` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `a9f740fd31d09a014566133971b1b23a3b7b960f7aa20c8dd430762ff1f954d4`).

## 0.5.45 — 2026-12-27

Release que simplifica la tabla de **Servers** quitando columnas de poco valor
(publicada en GitHub el 2026-12-27).

### Changed
- Servers: eliminadas las columnas **Ping** y **Description** de la tabla de
  servidores (el detalle de ping/descripción sigue en `/api/status`), y el
  ancho mínimo de la tabla baja de 960px a 760px.
- Tests: **484** (asserts de página actualizados); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.45` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `692e2ede3f13b9d7270b7390f37a0e4d18989f6de90068c6449e5b15838c238d`).

## 0.5.44 — 2026-12-27

Release que mantiene la conexión en la cola de subida de un peer eDonkey en
lugar de desconectar al recibir `QueueRanking` (publicada en GitHub el
2026-12-27).

### Fixed
- `wait_for_upload_slot`: al recibir `QueueRanking` guarda la posición y sigue
  esperando `AcceptUploadRequest` hasta **300 s** (antes devolvía error
  `peer queued at position N` y cerraba la conexión, perdiendo el turno de
  cola). Si el peer cierra o expira el tiempo, devuelve el error con la última
  posición para cuarentena/reintento; respeta `should_stop`/cancelación.
- Test de handshake con peer mock que envía `QueueRanking 42` y luego
  `AcceptUploadRequest`.
- Tests: **484** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.44` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `d03261120c708717c013805cf84b65382570191c0bdd3ed496b0216dab7071ba`).

## 0.5.43 — 2026-12-27

Release que sube el límite de subida por defecto a 1 MB/s y añade limpieza de
backups de despliegue (publicada en GitHub el 2026-12-27).

### Changed
- Default de `MaxUploadRate` en `config.xml` nuevo: **10 → 1024 KB/s** (1 MB/s);
  `MaxDownloadRate` sigue en 55 KB/s. Afecta solo a configuraciones nuevas o
  claves ausentes; `config.xml` existente de `opi5` mantiene su valor 1024.
- Nuevo `scripts/prune-opi5-backups.sh`: en cada despliegue conserva los **2
  backups más recientes** de `/home/pi/lphant-engine.bak*` y
  `/home/pi/.config/lphant/config.xml.bak-*` y borra los antiguos;
  documentado en `scripts/roadmap-loop-prompt.md`.
- Tests: **483** (asserts de defaults actualizados a 1024 KB/s); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.43` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `b8429b2a6e0ed11a3fb51a5d5906d0b2d3c52930824288f5517ea1ab587cda03`).

## 0.5.42 — 2026-12-27

Release que amplía el servidor **MCP** con herramientas de diagnóstico y
control de cola/config (publicada en GitHub el 2026-12-27).

### Added
- Nuevas herramientas MCP (16 en total): `lphant_sources` (incl.
  `only_downloading`), `lphant_fileinfo`, `lphant_uploads`, `lphant_config`
  (leer todo, leer una clave o `setconfig` validando clave/valor),
  `lphant_kad`, `lphant_stop`, `lphant_resume` (índice o `all`) y
  `lphant_cancel`.
- Tests: **483** (+1 MCP que despacha las nuevas herramientas con socket
  mock); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.42` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `c599fd73e40898e62425008200bf330b3feb2d74dd0f80a51b9c6554ea360eed`).

## 0.5.41 — 2026-12-27

Release que añade búsqueda global de fuentes por UDP a todos los servidores
conocidos cuando el servidor conectado no devuelve fuentes (publicada en
GitHub el 2026-12-27).

### Added
- `lphant_ed2k::global_sources_udp`: envía `GlobalGetSources` (`0x9A`) a todos
  los servidores de `server.met` (UDP = TCP+4) y recolecta/parsea respuestas
  `GlobalFoundSources` (`0x9B`) para el hash pedido, deduplicando fuentes.
- `Session`: nuevas colas/caché de fuentes UDP (`global_source_queries`,
  `global_lookup_done`, `global_source_cache`) con TTL de 60 s. Al agotarse las
  fuentes (incluidos los 7 ficheros de “mitologia vasca” bloqueados con
  `no sources yet`), se lanza la búsqueda UDP en segundo plano; al obtener
  fuentes se reintenta la transferencia combinando caché Kad + UDP.
- Verificado en `opi5`: el servidor conectado (`ed2k-rust`) devolvía
  `FoundSources` con 0 fuentes para los hashes; `GlobalGetSources` a todos los
  servidores devuelve fuentes para ellos.
- Tests: **482** (+2: UDP mock de `global_sources_udp` y test de sesión que
  cachea fuentes UDP y reprograma el pending transfer); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.41` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `481edc8ae8a5d3549be65c1d17595ebd445dd9b07184eb291e7b33dbbbe14cc3`).

## 0.5.40 — 2026-12-27

Release que añade un servidor **MCP real** (stdio JSON-RPC) a `lphant-engine`
(publicada en GitHub el 2026-12-27).

### Added
- `lphant-engine --mcp [--daemon-dir PATH | --socket PATH]`: servidor MCP por
  stdio (JSON-RPC 2.0 por líneas) que reenvía al socket de control del daemon.
  Implementa `initialize`, `notifications/initialized`, `ping`, `tools/list`,
  `tools/call`, `resources/list`, `prompts/list` y errores JSON-RPC estándar.
- Herramientas MCP: `lphant_status`, `lphant_files` (filtros all/downloading/
  started/stopped), `lphant_shared`, `lphant_search(query, download_all?)`
  (eDonkey + Kad keyword con `kad_keyword_key`, y encola todo si
  `download_all=true`), `lphant_download(index, engine)`, `lphant_add_link`,
  `lphant_bittorrent_list` y `lphant_bittorrent_action` (pause/resume/remove
  con `delete_files` opcional). Validación contra saltos de línea/inyección.
- `daemon::request_with_timeout` para búsquedas MCP (timeout 15 s); dependencia
  `serde_json` en el crate CLI.
- Tests: **480** (+5 MCP: initialize/tools, status por socket mock, búsqueda
  combinada con `download_all` encolando ambos motores, rechazo de inyección y
  códigos JSON-RPC); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.40` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `06339895352e643273a51dc25634139cb77c287aa092531cf566d81b4c4917a6`).

## 0.5.39 — 2026-12-26

Release que mantiene sincronizada la velocidad **Uploading** entre la fila de
**Home → Uploads** y su panel **Detalles** (publicada en GitHub el
2026-12-26).

### Fixed
- Home: el valor **Uploading** del panel **Detalles** se actualiza cada segundo
  junto con la celda de la fila principal; antes el detalle se quedaba con el
  valor inicial (`0 B/s`) aunque la subida ya fuera a ~1 MB/s.
- `render_upload_detail` marca la velocidad con `.detail-upload-speed` y
  `HOME_SCRIPT` usa `updateUploadSpeed(row, bytesPerSec)` para actualizar
  fila y detalle enlazado por `aria-controls` (eDonkey/Kad y torrents).
- Tests: **475** (render del detalle y helper JS); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.39` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `3a1187ac4a7c9d7799cc5a9a86b8e21e8feba95f04f95be974caa3ca5f9b7446`).

## 0.5.38 — 2026-12-26

Release que saca el error de descarga de la fila principal de **Home** y lo
deja solo en **Detalles** (publicada en GitHub el 2026-12-26).

### Changed
- Home → Downloads: eliminado `.download-error` de la celda **Progress** para
  no romper la estructura de la fila; el error (`Error: no sources yet`, etc.)
  se muestra únicamente dentro del panel **Detalles** (`detail-error`).
- Eliminados el CSS `.download-error` y la actualización JS de esa celda en
  `HOME_SCRIPT`; `/api/status` sigue exponiendo `error`.
- Tests: **475** (test de error actualizado para exigir que solo aparezca en
  Detalles); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.38` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `a67528024ae648150dd6f6dc213063a292f0e58a7883e431077daa6ec88eecf0`).

## 0.5.37 — 2026-12-26

Release que mejora el alta de descargas eDonkey desde **Search** y los
mensajes/reintentos cuando una fuente falla (publicada en GitHub el
2026-12-26).

### Fixed
- Al pulsar **Download** en un resultado de búsqueda eDonkey se consultan
  inmediatamente las fuentes al servidor (`GetSources`) además de usar la
  fuente incluida en el resultado, en lugar de esperar a un primer fallo o a
  que no hubiera fuente inicial.
- Si todas las fuentes conocidas están en cuarentena temporal, el error ya no
  se sobrescribe con `no sources yet`: se conserva el fallo concreto del peer
  (p. ej. `… connection timed out`) o se informa
  `all known sources are temporarily quarantined (retrying in Ns)`, y el
  reintento espera al menos hasta que expire la cuarentena.
- Tests: **475** (+1 de sesión con mock de servidor que verifica `GetSources`
  inmediato al descargar un resultado de búsqueda); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.37` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `0eb6407038811627413db61f435672d32980e4381373a349bb6b0414e49e1fb5`).

## 0.5.36 — 2026-12-26

Release que acelera la actualización en vivo de **Home** a 1 segundo
(publicada en GitHub el 2026-12-26).

### Changed
- Home: `refreshStatus` consulta `/api/status` cada **1 s** (antes 5 s), con
  guard `refreshInFlight` para no solapar peticiones si el servidor tarda;
  se mantiene `cache: 'no-store'` y el refresco inmediato al volver a la
  pestaña.
- La columna **Uploading** ahora se actualiza en vivo: `/api/status` incluye
  `speed` en `uploads` y `HOME_SCRIPT` actualiza las celdas `.upload-speed`
  de eDonkey/Kad (por índice) y de torrents (por `data-torrent-upload-id`).
- Tests: **474** (actualizados JSON/render de Home y asserts del script);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes; Playwright verifica
  ~3 peticiones a `/api/status` en 3,3 s sin errores.
- Release: `v0.5.36` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `abbeee33100581e1efb18404e3f9501ebd601a2bdc22a8bea8d641061a127435`).

## 0.5.35 — 2026-12-26

Release que muestra la velocidad de subida en **Home → Uploads** en lugar de
los bytes acumulados (publicada en GitHub el 2026-12-26).

### Changed
- Home → Uploads: la columna **Uploaded** pasa a **Uploading** y muestra la
  velocidad actual (`0 B/s`, `12.3 KB/s`…) con `title="N bytes/s"`, en lugar
  del total subido; el acumulado por fichero sigue en **Files**.
- El detalle desplegable de cada subida también muestra **Uploading** con la
  velocidad en vez de `Uploaded`.
- `UploadRow` añade `speed` (bytes/s): los torrents usan
  `upload_bytes_per_sec`; en eDonkey/Kad, `Session::tick` muestrea el delta de
  `UploadSlot.granted` por peer (`upload_speeds`) para calcular B/s y los
  peers en espera muestran `0 B/s`. Nueva traducción de
  `Current upload speed` (en/es/eu/fr).
- Tests: **474** (+1 de sesión para el muestreo de velocidad por peer y
  actualizados los de render de Home/Uploads); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes; Playwright Home escritorio/móvil sin overflow
  ni errores.
- Release: `v0.5.35` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `558aaa4325f2e08bb3d34f6f9fe827021321c907fa6fc55c51fe0de3395d068e`).

## 0.5.34 — 2026-12-25

Release que evita rehashear ficheros grandes compartidos cuando un torrent
toca su `mtime` al reiniciar el servicio (publicada en GitHub el 2026-12-25).

### Fixed
- `SharedFolders`: si un fichero tiene la misma ruta y tamaño que una entrada
  de caché pero el `mtime` cambió dentro de una ventana de gracia alrededor del
  arranque de la sesión (p. ej. librqbit tocando el ISO GTA de 206 GB al
  reiniciar), se reutiliza el hash cacheado y se actualiza el `mtime` en la
  caché en lugar de volver a hashear cientos de GB. Cambios de `mtime` fuera
  de esa ventana o de tamaño siguen invalidando la caché.
- Test de persistencia de caché ampliado simulando ese toque de `mtime` con
  el mismo tamaño tras reiniciar.
- Tests: **473**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.34` publicada en GitHub (commit `f14709f`, CI verde run
  `51860473526`) con paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `5d9afe958311bc6851398f6477872f6226e8cdbb80476acd9456d7c17f522473`).

## 0.5.33 — 2026-12-25

Release que simplifica visualmente **Config**, quitando ruido técnico y
duplicado (publicada en GitHub el 2026-12-25).

### Changed
- Config: eliminados en cada fila el código crudo de la clave (`<code>Key</code>`)
  y el badge de tipo (`int`, `bool`, `string[]`…); la clave queda como
  `title` de la etiqueta para referencia al pasar el ratón.
- Config: eliminados los `<h2>` repetidos dentro de cada panel (el tab activo
  ya indica la sección) y la descripción larga de **Change/Set web password**;
  retiradas sus dos entradas i18n sin uso.
- Tests: **473** (actualizadas aserciones de Config a `title="..."` y sin
  `<h2>`/badges); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes;
  Playwright Config escritorio/móvil (0 códigos crudos, 0 badges de tipo, 0 h2,
  5 tabs funcionando, sin overflow ni errores) e i18n **26/26**.
- Release: `v0.5.33` publicada en GitHub (commit `d6082ce`, CI verde run
  `51860166469`) con paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `59c6338a71c58bd7863a68f1c37918936201de4c7746dcffb122e5ef7002553c`).

## 0.5.32 — 2026-12-25

Release que corrige el arranque de `SharedFolders`: los ficheros grandes ya
cacheados se comparten en el primer escaneo y el hash de ficheros grandes
nuevos corre en segundo plano sin bloquear al resto (publicada en GitHub el
2026-12-25).

### Fixed
- `SharedFolders`: en el primer escaneo tras arrancar, un fichero grande con
  hash ya cacheado (misma ruta/mtime/tamaño) se comparte inmediatamente en vez
  de esperar dos escaneos; antes un GTA ISO de 206 GB sin caché podía dejar
  **Files** vacío durante minutos mientras se hasheaba dentro del escaneo.
- El hash de ficheros grandes estables sin caché se ejecuta en un trabajo en
  segundo plano independiente (`shared_folder_hash_jobs`), de modo que un
  fichero enorme no bloquea el escaneo ni la publicación de otros ficheros
  pequeños añadidos mientras tanto; al terminar se persiste el hash y se
  comparte en el siguiente escaneo. Los ficheros sparse/incompletos siguen
  diferidos.
- Tests: **473** (actualizados los de caché/estabilidad de `SharedFolders` y
  añadida comprobación de que un fichero pequeño se comparte mientras el hash
  grande sigue en marcha); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Release: `v0.5.32` publicada en GitHub (commit `1720307`, CI verde run
  `51844684003`) con paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `4530b3864f975ca366e0641fe739dfae72d448cf5812ec18e3aaa0b455089400`).

## 0.5.31 — 2026-12-25

Release que asegura que los ficheros propios en `SharedFolders` aparezcan
siempre en **Files** y refresca la vista sin caché (publicada en GitHub el
2026-12-25).

### Fixed
- Files: las respuestas HTML dinámicas llevan `Cache-Control: no-store` y la
  página **Files** se auto-refresca cada 5 s (antes 20 s) para que un fichero
  añadido a `SharedFolders` aparezca pronto aunque se hubiera visto el estado
  vacío tras un reinicio.
- El estado vacío de **Files** ahora explica que se comparten automáticamente
  tanto los ficheros colocados en **Shared folders** como las descargas
  completadas (traducción actualizada en es/eu/fr).
- Tests: **473** (+1 de sesión: un fichero propio en `SharedFolders` aparece en
  el snapshot web de **Files**, y otro añadido después también tras el
  escaneo); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes;
  Playwright verifica que un fichero nuevo aparece por auto-refresh en <5 s
  sin overflow ni errores.
- Release: `v0.5.31` publicada en GitHub (commit `531d04c`, CI verde run
  `51844072283`) con paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `cef633e4bf19b8a9f307769ba268a491f0b69ec0d63e7127bdee7d89043b6aec`).

## 0.5.30 — 2026-12-25

Release que muestra iconos de dirección en los controles de ordenación de
**Search** (publicada en GitHub el 2026-12-25).

### Changed
- Search: `ascending` / `descending` de los cuatro controles de orden se
  sustituyen por iconos SVG de flecha arriba/abajo; visible queda **Size** y
  **Availability** con su flecha, y se mantiene accesible el texto completo en
  `aria-label`/`title` (`Size ascending`, `Size descending`,
  `Availability ascending`, `Availability descending`).
- Añadida la traducción de `Availability` (es/eu/fr) y estilos `.sort-icon`
  alineados con el chip activo; se conservan las traducciones completas de los
  `aria-label`/`title`.
- Tests: **472**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes;
  Playwright Search escritorio/móvil (4 iconos, sin texto de dirección,
  etiquetas accesibles, orden activo, auto-submit de **Results per page**, sin
  overflow ni errores).
- Release: `v0.5.30` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `47c56a5f353bcbe115bd5a48272d7615d795c54301e7e04cb8df92638820f10a`).

## 0.5.29 — 2026-12-25

Release que limpia la página **Search** y aplica automáticamente el tamaño de
página (publicada en GitHub el 2026-12-25).

### Changed
- Search: eliminado el texto de ayuda
  `Runs eDonkey local + global server search and Kad keyword search together.`
  y el `placeholder="ubuntu"` del campo de consulta.
- Search: eliminado el botón **Apply** de **Results per page**; al cambiar el
  `<select>` se envía automáticamente el formulario GET a `/search`
  conservando `sort`/`dir` y volviendo a la página 1.
- i18n: retiradas las entradas sin uso de `Apply` y del texto de ayuda;
  actualizados los tests de render/localización.
- Tests: **472**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes;
  Playwright Search (escritorio/móvil: sin texto ni placeholder, sin Apply,
  auto-submit a `per_page=50`, sin overflow ni errores de consola).
- Release: `v0.5.29` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `1ae2b7603bc081d52b4d4a2801e74b7ccb52c854b1cb76562adb77352c82ce5b`).

## 0.5.28 — 2026-12-25

Release que simplifica la Home quitando los desplegables de **Add** y deja los
dos controles de alta siempre visibles en una barra compacta (publicada en
GitHub el 2026-12-25).

### Changed
- Home: eliminada la tarjeta **Add** con los dos `<details>` (`Add by link` y
  `Upload .torrent file`); ya no hay secciones colapsables. En su lugar hay una
  barra `.quick-add` con el formulario de enlace unificado (`ed2k://`,
  `magnet:` o URL `.torrent`) y el formulario de subida `.torrent` directamente
  visibles (en una fila en escritorio y apilados en móvil).
- Los botones pasan a **Add** y **Upload**; las etiquetas de los campos quedan
  como `sr-only` para mantener la accesibilidad y el mínimo ruido visual. Se
  conservan los mismos IDs (`#add-link-form`, `#add-link`, `#bt-upload-form`,
  `#torrent-file`), endpoints (`/add-link`, `/bt-upload`), validaciones,
  feedback por toast y traducciones en inglés/español/euskara/francés.
- Tests: **472** (actualizados los asserts de render i18n/shell al nuevo
  marcado sin `<details>`); Playwright Home **39/39** y i18n **26/26** checks.
- Release: `v0.5.28` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `41824b1d185cd721508c214cad0db8e28e9ca0a885845cf1e0baa11c0b7e303e`).
  Tests: **472** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

# Changelog

## 0.5.27 — 2026-12-25

Release que corrige la columna Uploaded de Files sumando también las subidas
BitTorrent y persiste el acumulado entre reinicios (publicada en GitHub el
2026-12-25).

### Fixed
- Files → Shared files now aggregates uploaded bytes across networks for each
  shared file: eDonkey per-file counters plus the cumulative BitTorrent
  uploaded bytes of the matching torrent file. Matching uses the exact file
  size and normalized basename against every file entry of the torrent
  (`TorrentInfo.files`, so multi-file torrents such as GTA work), with a
  single-file fallback. The cell tooltip shows the breakdown
  (`N bytes · eDonkey: X · BitTorrent: Y`).
- BitTorrent uploaded counters are persisted across restarts in
  `<bt persistence dir>/uploaded.stats` (`info_hash cumulative last_raw`,
  atomic rewrite). Incremental deltas are accumulated and raw-counter resets
  after restart are handled without losing the historical total; state is
  refreshed/persisted from `Session::tick`/command handling.
- Tests: **472** (+3: reset/persistence helpers, snapshot aggregation with a
  matching torrent, multi-file file-entry matching); existing Files test now
  checks the eDonkey/BitTorrent tooltip breakdown.
- Release: `v0.5.27` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `236fce375c5d5260170fdb44520c1e6c705135ced5868c7e9d8415699430accd`).
  Tests: **472** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.26 — 2026-12-25

Release de internacionalización completa de la web, con inglés por defecto y
cambio a español, euskara y francés (publicada en GitHub el 2026-12-25).

### Added
- Web UI i18n (`engine/crates/web/src/i18n.rs`): English is the source and
  default language; full catalogs for `es-ES` (Español), `eu-ES` (Euskara) and
  `fr-FR` (Français) selected by the existing `Language` key in `config.xml`
  (unknown/unsupported values fall back to English). `Language` in Config now
  lists English, Español, Euskara and Français and reloads the page after
  saving.
- Server-rendered HTML is localized at the response boundary (text nodes and
  `aria-label`/`title`/`placeholder`/`data-label` attributes, `<html lang>`
  set to the active locale, dynamic strings translated explicitly); every page
  embeds `window.LPHANT_I18N` and `window.tr(key)` for JavaScript UI strings
  (forms, toasts, confirmations, progress/status labels, config/password
  validation).
- Tests: **469** (+4: catalog completeness/fallback, localized page renders,
  HTTP locale selection + JS catalog, language selector options). Playwright
  validation: Home 39/39 checks and i18n 26/26 checks at desktop/mobile
  (English default, ES/EU/FR switching from Config, JS dictionary, no
  horizontal overflow, zero console errors).
- Release: `v0.5.26` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `ca57a472c383ba8e756f73c0d226b724e28349b0bd0d7d287c10a27d5a3d5738`).
  Tests: **469** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.25 — 2026-12-25

Release con el alta unificada por enlace y subida de `.torrent` (publicada en
GitHub el 2026-12-25).

### Added
- Unified **Añadir por enlace** form: a single input accepts eDonkey links
  (`ed2k://`), magnet links (`magnet:`) and HTTP(S) `.torrent` URLs; new
  `POST /add-link` validates and dispatches `addlink <elink>` or
  `bt add <link>` through the daemon socket/REPL queue, rejecting unsupported
  or malformed links with 400.
- **Subir archivo .torrent** form (`POST /bt-upload`): browser file input
  uploads raw `.torrent` bytes (up to 8 MiB), validates with
  `lphant_bittorrent::TorrentInfo::parse`, stages a temporary file and
  dispatches `bt add <path>`; JS uses `enhanceForm` with
  `application/octet-stream`, inline/toast feedback and `/` redirect.
- Tests: **465** (+2 web route tests for unified links and torrent upload);
  `fmt`/`cargo test --workspace`/`./tests/all.sh`/`clippy -D warnings` with
  `/usr/bin/rustc` verdes; Playwright 39/39 checks escritorio/móvil
  (formularios nuevos, subida real de `.torrent` y alta por enlace).
- Release: `v0.5.25` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `d1a71f56ae6baacf63b221f87069643f61e78f62e8b007beb4bb6fc4564faf82`).
  Tests: **465** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.24 — 2026-12-25

Release de reorganización responsive de Home sin scroll horizontal (publicada
en GitHub el 2026-12-25).

### Changed
- Home layout made fluid and responsive without horizontal scrolling: main
  Downloads/Uploads tables no longer force wide min-widths and switch to
  stacked labeled cards (`data-label` + flex layout) at `≤1024px`; column
  widths/controls adjusted and `.table-wrap`/panels constrained with
  `min-width:0`/`max-width:100%`.
- Detail panels no longer use wide inner tables: **Torrent peers**,
  **Trackers** and **Cross-network matches** render as wrapping
  `detail-list`/`detail-item` cards with compact metric grids; URLs, hashes and
  ed2k links wrap safely (`overflow-wrap:anywhere; word-break:break-word`);
  `detail-row[hidden]` stays hidden across responsive rules
  (`display:none!important`).
- Tests: **463**; Playwright validation at `1366×768` and `390×844`: 37/37
  checks green (no page or inner-panel horizontal overflow with long tracker
  URL, stacked cards, info button/scroll, toggle/Escape, no console errors).
- Release: `v0.5.24` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `e44c3eb7c100c5dbdda7ce683b58ae4179f424e27c30a3459a866bed89397be3`).
  Tests: **463** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.23 — 2026-12-25

Release con el botón de información al inicio de cada fila de Home y scroll al
detalle (publicada en GitHub el 2026-12-25).

### Changed
- Home row details trigger moved from a trailing text/chevron column to a
  leading info-icon column (`Info`): a 44×44 icon button with
  `aria-label="Ver detalles de <name>"`, `title="Detalles"` and an info-circle
  SVG in the first cell of every Download, Torrent and Upload row. The detail
  panel stays below the row and opening it calls smooth
  `scrollIntoView({ behavior, block: 'nearest' })` (honoring
  `prefers-reduced-motion`) so the panel is revealed; `Esc`, single-open-panel
  state, `aria-expanded`/`aria-controls`, persistent open detail across
  refreshes and existing detail content stay intact.
- Tests: **463**; Playwright validation of Home at `1366×768` and `390×844`:
  31/31 checks green (leading Info column/info button, `aria-label`/`title`,
  smooth scroll into viewport, toggle/Escape, no horizontal overflow, zero
  console errors).
- Release: `v0.5.23` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `e3f98780613cb218cb0c7605c95117917aac9684b76632100a78745c9d4b125c`).
  Tests: **463** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.22 — 2026-12-25

Release con el puerto de seeding híbrido configurable, el diagnóstico
web/API del listener híbrido y la Home simplificada con cross-network
automática (publicada en GitHub el 2026-12-25).

### Added
- Automatic cross-network matching for managed single-file torrents: on web
  sessions the session queues a background eDonkey/Kad search (`Ed2kService`
  via new `Ed2kSearchHandle` plus global UDP and Kad keyword lookup) when
  torrent metadata is available, retries transient failures up to three times
  (30 s backoff), merges any matches from explicit Search results without a
  new network query, and skips multi-file torrents. Results are exposed per
  torrent as `auto_matches` in `/api/status` (`torrent_id`, `query`, `status`,
  `error`, `candidates`) and rendered in the torrent's detail panel; **Attach**
  remains explicit and supports `match-attach <torrent_id> <index>` against
  that torrent's candidates.
- Configurable hybrid BitTorrent seeding listener: new `HybridListenPort`
  config key (`ushort`, default `0` = ephemeral) and CLI `--hybrid-port PORT`
  (forwarded by `--daemon`), resolved CLI > config in `Session::start_services`
  and passed to `HybridBtConfig::listen_port`. The key is grouped in the
  BitTorrent config tab as **Hybrid Seeding Listen Port** with port bounds;
  config migration adds `HybridListenPort=0` to existing `config.xml` files
  (default schema now has **42 keys**).
- `BtHybridWorker::listen_error()` exposes bind failures while outgoing
  hybrid transfers continue; `attach`/`match-attach` reports
  `hybrid bt listener: <addr>` or `hybrid bt listener disabled: <bind error>`.
- Web/API hybrid seeding diagnostics: `WebState`/`/api/status` now include
  `hybrid_listeners` (`name`, `address`, `error`), and the Home/BitTorrent
  **BitTorrent diagnostics** card renders a **Hybrid seeding listeners** table
  with `Listening`/`Bind error`/`Disabled` badges and sanitized bind errors,
  even when DHT/trackers are absent.
- Tests: fixed-port bind and occupied-port conflict in the hybrid worker,
  CLI/config port resolution and migration, attach diagnostics and web
  listener table/JSON.

### Changed
- Simplified Home around **Downloads** and **Uploads**: add eDonkey/Kad and
  torrent forms live in collapsed `<details>` drawers under **Añadir**, and
  each download, torrent and upload row has a **Detalles** toggle
  (`aria-expanded`/`aria-controls`, `Esc` closes, open panel preserved across
  automatic refreshes) that reveals exact progress/bytes, errors, known
  sources/retries, peers, BitTorrent diagnostics/trackers/DHT, hybrid seeding
  listener, upload breakdown and automatic cross-network candidates. The
  permanent **Cross-network matches**, **BitTorrent diagnostics** and
  **Torrent peers** cards are gone from Home; manual **Buscar coincidencias**
  and **Check trackers** actions remain inside the torrent details.
- Tests: **463** total (+5: 2 web details/attach-scope tests and 3 automatic
  matching session tests). Playwright validation of Home at `1366×768` and
  `390×844`: 21/21 checks green (collapsed add drawers, hidden details, toggle
  open/close, `aria-expanded`, Escape, download/torrent detail sections,
  Add drawers, no horizontal overflow; zero console errors).
- Release: `v0.5.22` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `e81f8965d26a51eec88fbe1424a8476217242466b8b5c3c0a500c45557054542`).
  Tests: **463** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.21 — 2026-12-24

Release de pulido UI/UX de la web para el resto de páginas (publicada en
GitHub el 2026-12-24).

### Changed
- Web UI/UX audit of the remaining pages: semantic neutral badges for
  disconnected/version/metadata and config type labels, clearer empty states
  for downloads, uploads, search results, shared files and configuration,
  mobile-safe wrapping for shared folders, file hashes/paths and server
  tables, wrapping server action rows, and login error association via
  `aria-invalid`/`aria-describedby`. Search result empty states now include a
  concrete next step.
- Release: `v0.5.21` publicada en GitHub con paquete
  `lphant-engine-20261224.tar.gz` (SHA-256
  `020792fc0bd35a207a5c7250cbabf9fbb44b264ff3c446d6e030972fc46900f7`).
  Tests: **455** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.20 — 2026-12-24

Release de pulido UI/UX de la web para los flujos nuevos de BitTorrent y el
matcher (publicada en GitHub el 2026-12-24).

### Changed
- Web UI polish for the new BitTorrent workflows: semantic badges for
  OK/Error/Configured tracker states and High/Medium match confidence,
  contextual help and empty-state copy in BitTorrent diagnostics, mobile-safe
  table wrappers for DHT/tracker data, wrapping for long tracker URLs, errors
  and match names, spacing between search result actions, and a widened
  wrapping BitTorrent controls cell so Resume/Pause/Remove, Find eDonkey and
  Check trackers do not clip. Check trackers is omitted for torrents without
  configured trackers (DHT-only torrents) to avoid a dead action.
- Release: `v0.5.20` publicada en GitHub con paquete
  `lphant-engine-20261224.tar.gz` (SHA-256
  `485fce6868f66e68ef6e68787da5eabc44f47c53948fd8be67abfb300c81cee0`).
  Tests: **455** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.19 — 2026-12-24

Release con el híbrido real eDonkey + BitTorrent, su ampliación BitTorrent,
el matcher cruzado manual eDonkey/Kad ↔ BitTorrent y el diagnóstico de
trackers/DHT BitTorrent (publicada en GitHub el 2026-12-24).

### Added
- Real eDonkey + BitTorrent hybrid downloads (`engine/crates/hybrid` plus CLI
  integration): `attach <torrent_id> <elink>` now validates a single-file
  BitTorrent v1 torrent against the eDonkey link (size and normalized name),
  moves the torrent out of librqbit to avoid double writers, and downloads
  both networks into one shared `.part` file. `HybridFile` tracks received
  ranges and verifies eDonkey MD4 chunks and BitTorrent SHA-1 pieces over the
  same bytes, propagates verified progress in both directions and aborts on a
  hash mismatch; state is persisted in a `.hybrid.state` sidecar and restored
  after a restart. Added a multi-peer BitTorrent worker using the existing
  `lphant-bittorrent` wire/tracker primitives (HTTP trackers and initial
  peers for now), per-side `stbt`/`resubt`/`sted`/`resued` pause/resume,
  `detachelink` (keeps the eDonkey side), synchronous progress in the normal
  files table, and eDonkey shared-store support via `SharedDownload`.
  Tests cover spec validation, cross hashing, mismatch aborts, sidecar
  resume, tracker/peer BT worker, hybrid attach finalization through BT and
  through eDonkey, detach, restart restore and command parsing.
- Hybrid BitTorrent amplification: UDP trackers (BEP 15 `connect`/`announce`,
  compact peers, failure reasons and dispatch by scheme), `announce-list`
  parsing/dedup into `TorrentInfo.trackers`/`HybridSpec`/sidecar, DHT peer
  lookup through the existing librqbit session (`BtSession::dht_lookup_peers`)
  with an injectable worker provider, and queued `attach` requests that start
  automatically when torrent metadata becomes available. The hybrid worker
  now binds its own non-blocking TCP seeding listener, advertises the actual
  port, serves `Bitfield`/`Interested`/`Unchoke`/`Request`/`Piece` to incoming
  leechers, keeps running after completion with a `Completed` tracker event,
  and Session keeps the finalized hybrid entry in seeding state until detach,
  stop or session close.
- Cross-network matcher eDonkey/Kad ↔ BitTorrent with manual confirmation:
  `lphant-hybrid::matching` normalizes names (canonical tokens/case/separators),
  requires exact non-zero size equality, scores `High` (same canonical name)
  or `Medium` (token overlap/containment) and rejects the rest; formats
  uppercase-hash elinks and aligns `HybridSpec` name validation with the
  matcher. Added `Candidate` state to `Session` and CLI
  `match-torrent <torrent_id> [query]` (searches eDonkey + Kad and filters by
  the torrent's name/size), `match-torrent ed2k|kad <index> [--torrent <path>]`
  (scans managed torrents and optionally inspects a local `.torrent` without
  adding it first), and `match-attach [torrent_id] <candidate_index>` (explicit
  user action through the existing hybrid attach flow). Multi-file torrents are
  listed as not attachable; matching alone never attaches anything.
  Web: **Find torrent** on every eDonkey/Kad search result, **Find eDonkey** on
  each BitTorrent row, and a **Cross-network matches** table with **Attach**
  buttons, candidate confidence/notes/elinks, foreground auto-reload while the
  REPL drains queued commands, and daemon control-socket forwarding.
  Tests cover normalization/confidence/elinks, exact-size and multi-file
  rejections, managed+local `.torrent` candidates, local attach into a hybrid
  download, CLI parsing, web render/foreground/daemon routes and search-error
  surfacing.
- BitTorrent tracker/DHT diagnostics with manual probing:
  `lphant-bittorrent` exposes librqbit DHT stats (`id`, listen address, IPv4/IPv6
  routing-table sizes, outstanding requests) and configured trackers per
  torrent (URLs sanitized to hide userinfo/query passkeys). Added an explicit
  `BtSession::probe_trackers(id, timeout)` that runs one bounded parallel
  announce per configured tracker (HTTP and UDP via the existing clients,
  capped to 32 trackers and short timeout) and reports `ok`/error, latency,
  interval, seeders, leechers and peer count without persisting anything.
  CLI: `bt dht`, `bt trackers <id>` (configured trackers + last cached probe)
  and `bt probe <id>` (updates the per-torrent cache); cache is cleared on
  `bt remove`. Web: **BitTorrent diagnostics** card on Home/BitTorrent with DHT
  summary, tracker status/latency/error table, **Check trackers** button
  (`POST /bt-probe`) with foreground auto-reload and daemon socket forwarding.
  `/api/status` gains additive `bt_dht`, `bt_trackers_enabled` and
  `bt_trackers` fields without changing existing `bittorrent` rows. Tests cover
  URL sanitization, mock HTTP tracker probe success + closed-port failure,
  CLI cache/remove/disabled paths, HTML/JSON rendering and foreground/daemon
  routes.
- Release: `v0.5.19` publicada en GitHub con paquete
  `lphant-engine-20261224.tar.gz` (SHA-256
  `4f91041393336ae7e0f296d12e4a1c6513443b052f08e41d667c3965130c55e4`).
  Tests: **455** (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.18 — 2026-12-24

Release con la cuarentena de fuentes muertas eDonkey/Kad por fichero y la
cola justa de subida eDonkey por peer (publicada en GitHub el 2026-12-24).

### Fixed
- eDonkey/Kad dead-source quarantine: added a per-file `DeadSourceList`
  (`engine/crates/ed2k/src/dead_sources.rs`) with aMule-style TTLs: transient
  failures start at 60 s and double to a 1 h cap, hard protocol/no-file
  failures last 30 min, success clears the entry, and the list is capped at
  1,000 entries per file. Dead sources are filtered from initial/server/Kad
  sources and SourceExchange, removed from the known-source cache on failure,
  and never dialed until their TTL expires; if all candidates are quarantined
  the service returns zero immediately and the session waits at least 30 s or
  until the next expiry instead of tight-retrying. Service diagnostics expose
  `source_health(file_hash, ip, port)`, `dead_source_count` and
  `next_source_retry`.
- eDonkey upload fairness: added a per-peer `UploadFairQueue`
  (`engine/crates/ed2k/src/upload.rs`) capped at 256 pending/in-flight blocks
  per peer. Request ranges are validated and split at `BLOCK_SIZE` before any
  queue mutation, and blocks are handed out round-robin while skipping peers
  that already have a block in flight. `handle_upload_peer` now alternates
  between sending one queued block and polling control packets with a short
  timeout while work remains (30 s when idle), so `CancelTransfer` drains the
  peer queue, sources requests stay responsive, and a stalled sender does not
  hold `UploadQueue`, `CreditLedger`, or the shared-file map across disk reads
  or socket writes. Added `upload_block_to_peer_shared` with 64-bit
  `SendingPartI64` support above 4 GiB; tests cover range validation, the
  256-block cap, round-robin fairness, cancellation, concurrent peers,
  >4 GiB requests, and stalled-peer lock availability.
- Release: `v0.5.18` publicada en GitHub con paquete
  `lphant-engine-20261224.tar.gz` (SHA-256
  `9ecddef0ee742cccba1270e69b45b1cfc9ac4969586d0cbd0b446a103fa46d49`);
  desplegada en `opi5` (ARM64, SHA-256
  `f92c38da9f7a248340f8949ddc38bf4b1c27e4795293aeb5c84eef980203896d`,
  backup `/home/pi/lphant-engine.bak-0.5.17-prev27`). Tests: **414**
  (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes). CI del push de
  release en verde (run `51554850144`).

## 0.5.17 — 2026-12-23

Release con el servido de subida eDonkey sin bloquear la cola global de
uploads/créditos (publicada en GitHub el 2026-12-23).

### Fixed
- eDonkey upload: `handle_upload_peer` now calls
  `upload_file_to_peer_shared`, which only locks `UploadQueue` to check the
  active slot and to record each sent block's grant, and `CreditLedger` only
  to record each block's credit. Disk reads and socket writes happen outside
  those global mutexes, so a stalled upload peer no longer blocks other peers'
  slot grants/accounting (aMule-style pipelining without global stalls).
  Shared helper validates all ranges before sending and splits blocks at
  `BLOCK_SIZE`. Tests cover shared upload accounting and verify both locks
  remain available while the uploader is blocked in `send()`.
- Release: `v0.5.17` publicada en GitHub con paquete
  `lphant-engine-20261223.tar.gz` (SHA-256
  `34121ff7515566f5d92e2cbb6aa0b35ba733f0834cade6d330cd943879c82855`);
  desplegada en `opi5` (ARM64). Tests: **395** (`./tests/all.sh`, `fmt` y
  `clippy -D warnings` verdes). CI del push de release en verde
  (run `51448717833`).

## 0.5.16 — 2026-12-23

Release con la caché persistente de hashes de `SharedFolders` (publicada en
GitHub el 2026-12-23).

### Fixed
- `SharedFolders` hash cache persisted to `shared_hashes.state` next to
  `config.xml` (binary LPHFSH1 format: path, mtime/size, ed2k hash; atomic
  write, 16 MiB cap, corrupt files ignored). Loaded on startup so unchanged
  shared files reuse hashes instead of rehashing (e.g. the 6.5 GB Ubuntu ISO)
  after every restart; deferred large files keep their valid cache entries.
  Test covers round-trip, corrupt state rejection, reload across sessions and
  preserving cached hashes for deferred large files.
- Release: `v0.5.16` publicada en GitHub con paquete
  `lphant-engine-20261223.tar.gz` (SHA-256
  `b5a125f1bef63b53ff4f90e20ffde4ce8460c5555bd4cb814442bf40dc5f449d`);
  desplegada en `opi5` (ARM64). Tests: **393** (`./tests/all.sh`, `fmt` y
  `clippy -D warnings` verdes).

## 0.5.15 — 2026-12-23

Release correctiva de `v0.5.14`: incluye en el repositorio el pipeline eDonkey
adaptativo RTT/BDP (`2 * BDP + 3`, 3–24 bloques) que faltaba en el commit/tag
`v0.5.14` (aunque el paquete y el binario desplegado ya se construyeron con
él). Sin cambios funcionales adicionales.

### Fixed
- Source/release integrity: commit `ed2k: adapt block request pipeline depth
  from min RTT and download rate` añadido al release (`234a96f`); tests **392**
  (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).
- Release: `v0.5.15` publicada en GitHub con paquete
  `lphant-engine-20261223.tar.gz` (SHA-256
  `685c5bb93a136d49e2f807e99b14a4ceb822f7184f463f63e5c97df2931ae3af`);
  desplegada en `opi5` (ARM64).

## 0.5.14 — 2026-12-23

Release con diagnóstico por peer de BitTorrent y ventana adaptativa RTT/BDP
en eDonkey (publicada en GitHub el 2026-12-23).

### Added
- BitTorrent per-peer diagnostics: `BtSession::peers(id)` exposes live peer
  address, state, client name, uploaded and fetched bytes using librqbit's
  `per_peer_stats_snapshot` (enabled `http-api-client` feature). `/api/status`
  includes a `peers` array per torrent and Home shows a **Torrent peers**
  card with Peer/Client/Peer state/Torrent/Fetched/Uploaded (hidden when empty).
  Tests cover the peer row/API mapping.
- eDonkey adaptive request pipeline (aMule `SendBlockRequests` style): minimum
  RTT sample per block and a sliding download-rate estimate size the in-flight
  window as `2 * BDP + 3`, clamped to 3–24 blocks; blocks ride up to 3 ranges
  per `RequestParts` packet. Unit test covers floor/BDP scaling/cap.
- Release: `v0.5.14` publicada en GitHub con paquete
  `lphant-engine-20261223.tar.gz` (SHA-256
  `bf21aa4ae31928a6322504681f9c967276154d63dfd97606c4d0f488752e7ca7`);
  desplegada y verificada en `opi5` (ARM64).

### Fixed
- Tests: **392** total (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).

## 0.5.13 — 2026-12-23

Release con fastresume de BitTorrent, límites de conexiones/fuentes y pipeline
eDonkey (publicada en GitHub el 2026-12-23).

### Fixed
- BitTorrent fastresume: `BtSession` now enables librqbit's JSON session
  persistence (`<config-dir>/bittorrent`: `session.json`, `.torrent` copies and
  `.bitv` piece bitfields) with `fastresume: true`. On restart librqbit
  validates only sampled pieces instead of re-hashing the whole file (for a
  preallocated sparse 206 GB torrent, the `Checking` phase should no longer
  scan all bytes every start). The previous `bittorrent.state` file is migrated
  once automatically and removed; `bt remove` updates librqbit persistence.
  Test covers add → restart → restore → remove → empty restore and legacy
  migration (`391 tests` total; `./tests/all.sh`, `fmt` y `clippy -D warnings`
  verdes).
- Performance/config wiring: BitTorrent `peer_limit` now applies
  `BTMaxConnectionsPerFile` (clamped by `BTMaxConnectionsTotal`) and
  `max_request_window` is raised from librqbit's 128 to 500. `/api/status` and
  the web Peers column expose torrent peer diagnostics (`live_peers`,
  `seeders`, `connecting_peers`, `queued_peers`). eDonkey downloads now
  pipeline up to 4 blocks in flight and batch up to 3 ranges per
  `RequestParts` packet; `MaxSourcesPerFile` is enforced for queued/known
  sources and retries. Tests cover the multi-block request pipeline and
  `MaxSourcesPerFile` cap.
- Release: `v0.5.13` publicada en GitHub con paquete
  `lphant-engine-20261223.tar.gz` (SHA-256
  `e37d0497a21cdd874847bf36cbaf5b42c9ba2cebbbf02b45f1e18af390ff0066`);
  desplegada y verificada en `opi5` (ARM64). Tests: 391.

## 0.5.12 — 2026-12-23

Release con los fixes post-`v0.5.11` para `SharedFolders`, persistencia de
BitTorrent y normalización de la web (publicada en GitHub el 2026-12-23).

### Added
- BitTorrent persistence across restarts: added torrents are saved in
  `bittorrent.state` next to `config.xml` (URL/magnet string or a copy of the
  `.torrent` bytes), restored automatically when the engine starts, and
  removed from the state when `bt remove` succeeds. Tests cover add → restart
  → restored torrent and remove → not restored (`bittorrent_torrents_persist_across_restart_and_removal`).

### Fixed
- Live `SharedFolders` refresh no longer blocks the daemon main loop: directory
  scans and ed2k hashing now run in a background thread and are applied from
  `Session::tick`. Hashes are cached by path + size/mtime, large files are only
  hashed once metadata is stable across scans, and sparse/incomplete files
  (e.g. a preallocated BitTorrent output) are deferred until allocated blocks
  approach their logical size. Growing 206 GB torrent files in
  `SharedFolders` no longer starve the control socket, so web `Cancel`/control
  actions stop timing out. Tests: **390** total (`./tests/all.sh`, `fmt` y
  `clippy -D warnings` verdes).
- Uploads table normalized across networks: **Requested** was renamed to
  **File size** and now shows the requested file/torrent size for both
  eDonkey/Kad (`UploadPeer.requested`) and Torrent (`total_bytes`); **Status**
  uses shared labels (`Uploading`, `Waiting`, `Seeding`, `Checking`, `Paused`,
  `Error`, `Idle`) and rows include eDonkey waiting peers and all torrents
  (with headers tooltips for Uploaded / File size / Status).
- Release: `v0.5.12` publicada en GitHub con paquete
  `lphant-engine-20261223.tar.gz` (SHA-256
  `8c8976eb7aa24cd7ce808fbd5eca4df6b5519b6f5a931bc81dd99f603c0fa8a7`);
  desplegada y verificada en `opi5` (ARM64). Tests: 390.
- Web UI controls: unified torrent and eDonkey/Kad icons to the same SVG set
  (Resume ▶, Stop/Pause ■, Cancel/Remove ✕), keeping per-network labels and
  tones. While a torrent is `initializing`, the Speed column now shows
  `Checking…` with title `Verifying existing files` instead of `0 B/s`, and
  the progress cell shows `Checking XX%` / `Verifying existing files` instead
  of presenting verified sparse bytes as downloaded data; live torrents show
  the real download progress/speed (including in the 5 s polling update).

## 0.5.11 — 2026-12-23

Release con los cambios acumulados posteriores a `v0.5.10` (publicada en
GitHub el 2026-12-23).

### Changed
- eDonkey Username is now edited from **Config → eDonkey / Kad** (`UserName`
  row, auto-saved through `POST /config` → `setconfig UserName`, validated to
  1–256 characters without control characters). On **Status → Runtime** the
  value is shown read-only (escaped, `—` when empty); `POST /status/username`
  stays as a legacy command endpoint. Tests cover the editable Config row,
  Status read-only rendering and `/config` validation (`387 tests` total).

### Fixed
- Config → Others: the **Save** button of the **Set/Change web password** form
  now uses the primary blue style like the rest of primary buttons (removed
  `class="secondary"`), with a regression assertion in `server/tests.rs`.
  T41f visual review signed off by the user on 2026-12-23 after this fix.
- Web auth/UI: with no `RemotePassword` configured, the Logout link is hidden
  (and empty-password state behaves as no auth); `/logout` keeps revoking the
  session when a password is set. Config → Others always exposes a Web
  password form (`POST /config/password`, with `/status/password` kept as an
  alias; new password + confirmation, 1–256 chars): **Set web password** when
  empty or **Change web password** when configured. It hashes and saves
  `RemotePassword` through `setconfig`, clears all web sessions and redirects
  to `/login`. `RemotePassword` stays out of config rows and `/api/status`.
- Config tabs: **Advanced** and **Other** are merged into a single final
  **Others** tab containing the advanced keys, custom/unknown keys and the
  Web password form (removed from Status → Runtime); the password,
  confirmation and Save controls stay on a single row on desktop and mobile.
- Shared folders refresh without restart: changing `SharedFolders` in the
  running daemon now reconciles the eDonkey shared list immediately, and a
  throttled directory scan (every 2 s) follows added, moved, renamed or
  deleted/edited files. Completed downloads remain shared outside the folders,
  priorities are preserved for moved files and disappeared paths are pruned.
- Startup queue loading prunes orphan `.part` files in `TempFolders[0]` when
  there is no readable `.part.met`/`.part.met.backup` (including corrupt
  metadata); valid normal/backup pairs are preserved. Test covers orphan,
  corrupt pair, valid pair and valid backup pair.
  Tests: 387 total (`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes).
- Direct eDonkey downloads that fail before entering the queue now remove the
  newly created `.part`/sidecar files instead of leaving orphan `.part` files
  in `TempFolders[0]`; pre-existing queued parts are preserved, and
  `cancel_download` reuses the same cleanup helper.
- Release: `v0.5.11` publicada en GitHub con paquete
  `lphant-engine-20261223.tar.gz` (SHA-256
  `15d7a6da2f89e3888c23ce58e36a3a9e7a2aaa8209825333507eebbdef3c798e`); T41f
  firmada por el usuario el 2026-12-23. Desplegada en `opi5` (ARM64) y
  verificada.

## 0.5.10 — 2026-12-23

Release con los fixes post-`v0.5.9`, el refactor interno y las mejoras
acumuladas (publicada en GitHub el 2026-12-23).

### Fixed
- `bt remove <id> /delete`: after librqbit deletes the torrent files, eDonkey
  shared entries whose path no longer exists are unshared, avoiding ghost
  entries in `shared` when the deleted file came from `SharedFolders`. Test
  covers a completed torrent in `SharedFolders`, deletion and empty `shared`.
- Status (disconnected): the empty server-connection table is no longer
  rendered when there are no connection details, removing the stray bordered
  strip under `Not Connected` in the Status card.
- Desktop navigation alignment: the toolbar keeps its full-width background
  and border but its inline padding now matches the centered `.shell` content
  container (`max(24px, calc((100% - 1120px) / 2 + 24px))`), and the nav fills
  the remaining width so Logout aligns with the right content edge on wide
  screens; the mobile hamburger padding remains unchanged.
- BitTorrent tiny rate limits: `librqbit` uses governor `Quota::per_second(bps)`
  and fails uploads with `InsufficientCapacity` when the configured limit is
  smaller than a 16 KiB block (default `MaxUploadRate=10` KB/s dropped incoming
  peers, making T41g seeding fail). Rate limits passed to `librqbit` are now
  clamped to at least one block (`16384` B/s); normal limits above that keep
  their exact values. Unit tests cover clamping and preservation.
- Large-file `.part.met` persistence: files over 4 GiB are written with the
  eMule large-file magic `0xE2` and 64-bit (`TAGTYPE_UINT64`) Size, Transfered
  and GapStart/GapEnd tags; the reader accepts both 0xE2 and 0xE0/32-bit
  formats. Previously gap boundaries above 4 GiB were clamped to `u32::MAX`,
  collapsing progress on restart (Ubuntu jumped from 4.345 GB back to
  `4,294,967,295` bytes). Verified: after restart the new `0xE2` `.part.met`
  preserved `4,341,637,120` bytes.
- Files larger than 4 GiB: block requests crossing the 4 GiB boundary now use
  eMule `OP_REQUESTPARTS_I64` (`0xA3`, `0xC5` protocol marker, 3x `u64`
  starts/ends) instead of truncating offsets to `u32`; downloader accepts
  `OP_SENDINGPART_I64` (`0xA2`) and `OP_COMPRESSEDPART_I64` (`0xA1`), and the
  uploader serves `OP_REQUESTPARTS_I64` with `SendingPartI64` when needed.
  `OP_OUTOFPARTREQS` now fails fast instead of waiting for the read timeout.
  This unblocked Ubuntu 26.04 past 66% (4.29 GB boundary): progress advanced to
  4.345 GB after deployment. Wire/unit tests cover both 32-bit and 64-bit
  block request selection and packets.
- Stalled eDonkey peers: `Ed2kService` tracks per-source failures with an
  exponential cooldown (15/30/60/120/240 s), deprioritizes/filters cooling
  sources when healthy peers are available, resets health on a completed
  chunk, and logs failures/cooldowns to the journal. New sources keep partial
  block progress on timeouts (rolled back only on hash/protocol errors).
- Web `/search-download` 502 under source-lookup load: `Session::tick` now
  starts at most one pending transfer retry per tick (remaining due hashes stay
  queued for subsequent ticks), so the daemon control socket keeps serving
  web commands; `CONTROL_SOCKET_TIMEOUT` is now 30 s instead of 12 s with a
  testable helper. Verified on `opi5` with a slow SAP search-download returning
  `302 /search` in ~4.3 s instead of `502`.
- Slow eDonkey peers no longer stall downloads at the first read timeout:
  `peer_read_timeout` (and the direct-download timeout) defaults to 30 s
  instead of 10 s, and transient errors mid-chunk (`TimedOut`/`WouldBlock`,
  reset/aborted/EOF/broken-pipe/not-connected) preserve already-received blocks
  in the shared progress instead of rolling back the whole chunk. Hash
  mismatch/protocol errors still roll back the full chunk.
- Search downloads reuse an existing queue entry with the same hash instead of
  creating a duplicate; when the direct search source yields no peers they
  record `no sources yet` and schedule the normal retry. Invalid initial
  sources (e.g. `0.0.0.0:0`) are filtered before the service decides whether a
  server `GetSources` lookup is needed.
- eDonkey source discovery: successful Kad lookups now expire after a 60 s TTL
  (`KAD_SOURCE_LOOKUP_TTL`) so retries query Kad again instead of treating the
  first empty lookup as final. Server source requests keep `GetSourcesObfu`
  first and fall back to plain `GetSources` after 500 ms when a server ignores
  the obfuscated command (both the service worker and direct connection paths).
  `/api/status` downloads expose `known_sources`, `retry_pending` and `error`;
  the Home progress cell renders the last transfer error and refreshes it in
  the 5 s polling loop.
- eDonkey queue loading deduplicates `.part`/`.part.met` pairs sharing the
  same file hash (keeping the entry with most progress or a hashset) so a
  restart no longer allocates new `NNN.part` copies for already-queued
  downloads. `.part.met` gap ends truncated to `u32::MAX` are interpreted as
  end-of-file for >4 GiB downloads, preserving their full missing range.
- Tests: `lphant-ed2k` adds regression coverage for duplicate part pairs and
  >4 GiB gap round-trips.

### Added
- Responsive navigation: on screens `<=720px` the toolbar shows a hamburger
  button (`aria-controls="primary-nav"`, `aria-expanded`) instead of wrapping
  the menu in two lines; opening it shows the navigation links vertically
  top-to-bottom across the full toolbar width, closing on link click, outside
  click, `Escape` or desktop resize. Desktop navigation stays horizontal.
- eMule **SourceExchange** (`0xC5` extended commands `0x81`/`0x82`):
  `SourcesRequest`/`SourcesResult` codecs with v1 (12-byte) and v2 (28-byte,
  including `user_hash`) records, bounded to 200 sources and validated against
  truncated/oversized payloads. Download workers request sources right after
  `HelloAnswer` when the peer advertises SourceExchange (hello tag `0xFA`),
  process `SourcesResult` interleaved with handshake/chunk packets, add
  discovered peers to the shared worker queue and persist them in the service
  source cache for retries. Incoming upload peers that send `SourcesRequest`
  receive known sources for that hash excluding the requester.

### Added / Changed
- Config defaults: `AutoReconnect=True` (eDonkey), `AutoReconnectKad=True`,
  `ICHEnabled=True` and `AutoExtendSearch=True` when creating a new
  `config.xml` or using fallback defaults. Existing config files keep their
  explicit values unchanged (no forced migration). No `UseKadProtocol` key is
  added: Lphant 1.01/1.09/3.51 do not define it; Kad is controlled by
  `AutoReconnectKad`, `KadID`, `UDPPort` and `--kad-port`.
- Refactor interno: `engine/crates/web/src/server.rs` comparte
  `page_start`/`page_end`, `FORM_HELPERS_SCRIPT` (`enhanceForm`/
  `enhancePrioritySelect`) y los wrappers de tabla
  (`data_table_class`/`table_wrap`); Config usa el toast común `#app-toast` y
  se elimina `#config-toast`; los tests de `server.rs` y `session.rs` se
  movieron a `server/tests.rs` y `session/tests.rs`. Sin cambios de
  comportamiento; regresión Playwright/Chromium escritorio/móvil en
  `/tmp/opencode/refactor-audit`. Detalle en `REFACTOR.md`.
- Tests: 378 in total; `cargo fmt --all --check`, `cargo test --workspace` y
  `cargo clippy --workspace --all-targets -- -D warnings` en verde. Incluye
  los fixes post-`v0.5.9` de SourceExchange, `RequestPartsI64`/`.part.met`
  LFS `0xE2` (>4 GiB), cooldown de fuentes, timeouts, `/search-download` 502,
  menú hamburguesa responsive, límites BT mínimos de 16 KiB, limpieza de
  `shared` fantasma al borrar torrents y tabla vacía de Status desconectado,
  además del refactor de helpers web/tests y la alineación del menú desktop.
  Validación real: Ubuntu 26.04 completado con SHA-256 oficial y T41g de
  seeding entrante público en `51413` completado.
- Release: `v0.5.10` publicada en GitHub con paquete
  `lphant-engine-20261223.tar.gz`; T41f (validación visual manual) sigue
  pendiente de firma del usuario.

## 0.5.9 — 2026-12-22

Release con los cambios acumulados posteriores a `0.5.8` (publicada en
GitHub el 2026-12-22).

### Added / Changed
- Config: `Config::lphant_defaults()` provides 41 keys: the standard
  Lphant 3.51 keys/types/values plus the engine extension `BTListenPort`
  (ushort, default 51413), after removing obsolete legacy options
  (`WebCacheEnabled`/`WebCacheProxy`/`WebCacheProxyPort`,
  `TelnetInterfaceEnabled`/`TelnetInterfacePort`,
  `RemoteControlEnabled`/`RemoteControlPort`, `WebInterfaceUseNew`,
  `UseSyncSockets`, `SocketsMode`, `OSigEnabled`,
  `BTUpSpeedBalance`/`BTFixedSpeedBalance`, `StartNextStoppedFile`,
  `BTSeedTime`); `Session` uses them when no
  `--config` file is loaded.
  The CLI always runs with a `config.xml`: explicit `--config PATH`, otherwise
  `$XDG_CONFIG_HOME/lphant/config.xml` (fallback
  `$HOME/.config/lphant/config.xml`). A missing file is created with the 41
  defaults (parent directories included) and loaded/written on every
  `setconfig`/`setpass`; existing files are migrated (obsolete keys dropped,
  `BTListenPort` added if missing); malformed existing files fail with a
  clear error and are never overwritten.
- BitTorrent listen port: `BTListenPort` (BitTorrent tab in Config, 0–65535,
  default 51413) is used at startup; `--bt-port` overrides it and
  `--bt-port 0` disables the incoming listener (outgoing only). The old
  fallback to eDonkey `TCPPort` (4662) was removed.
  The web Config page groups keys (`eDonkey / Kad`, `BitTorrent`,
  `Network`, `Files / Sharing`, `Advanced`, `Other`;
  Kad lives inside the eDonkey tab and Web/Cache/Privacy plus
  `DownloadServerMet`/`ServerMetUri` share the Advanced tab; keys inside each
  tab are sorted alphabetically by visible label) with typed controls per
  key: selectors for booleans/enums/languages, bounded number inputs for
  integers/floats/ports, comma-separated text for `string[]`, and visible
  unit suffixes (`KB/s`, `connections`, `%`, `hours`, `ratio (0–1)`, etc.).
  Groups are organized as tabs and every editable row auto-saves on change
  (immediate for selects, debounced for text/number fields); the custom-key
  form was removed. Runtime keys (`ID`, `UserName`, `KadID`, `KadIP`) are no
  longer shown in Config; they live in the Status page Runtime card as
  `eDonkey ID` / `eDonkey Username` / `Kad ID` / `Kad IP`. `MaxDownloadRate`
  and `MaxUploadRate` moved to the **Network** tab. Defaults updated:
  `MaxSourcesPerFile=20`, `AutoReconnectKad=True`, `MaxConnections=100`,
  `BTMaxConnectionsPerFile=20`, `BTMaxConnectionsTotal=100`,
  `BTSeedRatio=200`. `AutoReconnect`, `TCPPort`, `UDPPort`,
  `MaxServerFails` and `UpdateServerListFromServer` grouped under
  **eDonkey / Kad**.
- Bandwidth limits: shared `RateLimiter` in `lphant-core` enforces
  `MaxDownloadRate`/`MaxUploadRate` (KB/s, `0` = unlimited) over the
  **combined** payload of eDonkey/Kad and BitTorrent. Each direction uses a
  fair automatic split (full budget to the only active engine, fair share plus
  unused-capacity redistribution when both are active); eDonkey peer
  transfers throttle through `Connection` and BitTorrent updates librqbit's
  built-in limits. Config changes apply live without restarting.
- Servers tab: new top-level `/server` section (aliases `/servers`,
  `/ServerPage.asp`, `/ServersPage.asp`), shown as **Servers** after **Files**
  in the navigation, with eDonkey connection status
  (connected server, HighID/LowID, client ID, reconnects, last error,
  Disconnect/Refresh list actions), full server.met table (users, files, ping,
  description, priority selector with auto-save, Connected/Idle status and
  Connect action), `connect`/`disconnect`/`servers refresh` CLI commands and
  control allow-list entries; `/api/status` exposes server priority/connection
  data while keeping existing fields. The Status tab keeps the server table.
  The Servers page also loads `server.met` from an HTTP(S) **URL** (prefilled
  with `ServerMetUri`, saved on load) or a **File** picker; both are validated
  and imported through the session, replacing the current list and persisting
  when `--server-met PATH` is configured. CLI adds `servers load <file.met>`
  (and internal `servers import <path>` for uploaded temp files). `ServerMetUri`
  lives in the Servers tab instead of Config.
- Status page focused on connection + version: shows the software version,
  the eDonkey connection summary (Connected/Not Connected, server, address,
  HighID/LowID, client ID, reconnects, last error) and a Runtime card with
  read-only eDonkey ID, Kad ID and Kad IP plus an editable **eDonkey
  Username** form (`POST /status/username` → `setconfig UserName`, requiring
  login and validated; live connection/Kad values fall back to config);
  removed the server table and download/upload/Kad/BitTorrent summaries from
  Status while keeping the server table in the Server tab and the full
  `/api/status`. The inactive-service `Target` hint row was removed from
  Status and Servers connection tables.
- Files tab: new top-level `/files` section (aliases `/shared`,
  `/FilesPage.asp`, `/SharedPage.asp`) listing shared eDonkey files with
  size, hash, upload priority (auto-saved per row), path, total size and
  configured `SharedFolders` (upload progress/peers stay on Home); `/api/status` exposes the
  `shared` array and the new `sharedpriority <hash-hex> <priority>` command
  updates priority by file hash.
- CLI: new commands `connect [<n>]`, `disconnect`, `servers refresh` and
  `sharedpriority <hash-hex> <priority>` wired to the eDonkey service/shared
  files and exposed through the web Server/Files actions.
- Search page unified: a single query form always searches both eDonkey
  servers and Kad, and renders one combined result table with a Network badge
  per row, shared sorting by size/availability, per-engine Download actions
  and independent eDonkey/Kad errors.
- Web UI logo: embedded Wikimedia Commons `Lphant_logo.svg` (GPLv3,
  attribution in `engine/NOTICE`), served at `/assets/lphant-logo.svg`
  without login and used as the toolbar brand, login logo and favicon.
- Web UI navigation: canonical clean routes for home (`/`) and login
  (`/login`); login redirects to `/` after success, and legacy `.asp`/HTML
  aliases (`WelcomePage.asp`, `LoginPage.asp`, `logon.asp`, ...) redirect to
  the canonical routes.
- Web UI feedback: Config auto-save uses one shared bottom-right status
  bubble for all keys (`Saving…`/`Saved`/errors), with read-only keys marked
  by a badge instead of per-row status text; Search submit button is labeled
  `Search`.
- Web UI navigation: inline SVG icons for Home, Search, Files, Servers,
  Config, Status and Logout, inheriting active/hover color via `currentColor`
  and marked decorative (`aria-hidden`); Logout uses the danger color theme.
- Web UI polish (Cimientos de UI/UX): Status puts the server connection state
  as the focal heading with the version as a compact badge; Connected badges
  use semantic success color; form submissions and Server actions show
  Working…/Done/Error feedback with disabled buttons; Search includes an
  inline explanation of the combined eDonkey + Kad lookup.
- eDonkey/Kad downloads: búsqueda global por UDP (`OP_FOUNDSOURCES`/
  `OP_GETSOURCES_OBFU`) además de TCP y Kad; soporte de fuentes ofuscadas
  (`UserHash`/`crypt_options`); capa CryptLayer/obfuscation con RC4 y
  handshake cifrado; tamaño de fichero de 64 bits (`FileSizeHi`); coordinador
  multi-peer con hasta 3 fuentes activas por fichero y scheduler de chunks
  compartido con verificación, rollback/reintento y refresco de fuentes;
  reanudación de chunks parciales y eventos de progreso/velocidad.
- Almacenamiento de descargas eDonkey: los `.part` + `.part.met`
  incompletos viven en `TempFolders[0]` (fallback `<download-dir>/.tmp`, luego
  temporal del sistema); al completar se renombran al nombre real saneado
  (evitando colisiones con sufijos ` (n)`) en `--download-dir` o
  `SharedFolders[0]` y se eliminan los `.part.met`/temporales. Al arrancar se
  restauran incompletos desde temp, se migran pares legacy de `--download-dir`
  (completados al nombre final y borrado de metadatos), se finalizan restos
  completos en temp y se registran como compartidos los ficheros de
  `SharedFolders`; `cancel` limpia el par temporal.
- Web UI: búsqueda con paginación 25/50/100 y tamaños legibles; alta inline de
  enlaces/torrents sin recargar; Home sin filtros con formularios eDonkey/Kad
  y Torrent, botones de acción con iconos, estados deshabilitados y modal de
  confirmación; tablas vacías con `Empty`; Uploads solo activas; Files con
  bytes subidos persistentes; Servers con `Load from File` como botón primario,
  tarjeta `eDonkey / Kad` y `Export server.met` azul dentro de
  **eDonkey servers**; Downloads con columna **Peers**
  (`descargando/conectados`), auto-refresh de progreso/velocidad/peers cada
  5 s sin recargar (pausado con pestaña oculta), anchos fijos de columna y
  filas pares con fondo alterno.
- Tests: 356 in total (bittorrent 35, cli 79+3, core 26, ed2k 124, kad 34,
  web 55).
- Release: `v0.5.9` publicada en GitHub con paquete
  `lphant-engine-20261222.tar.gz`; T41f (validación visual manual) y T41g
  (seeding entrante público) siguen pendientes de supervisión humana.

## 0.5.8 — 2026-12-20

### Added / Changed
- Web: five-tab shell (`Home`, `Search`, `Config`, `Status`, `Logout`);
  Home stacks Downloads and Uploads with network filters
  (`All`/`eDonkey / Kad`/`Torrent`; legacy `network=ed2k`/`network=kad`
  links resolve to the combined eDonkey / Kad filter), network badges,
  combined torrent rows and
  Kad status on the Kad filter. Legacy `.asp` routes remain aliases.
- Search page: eDonkey server search and Kad keyword search (MD4 wire order)
  with escaped result tables and Download actions; Kad-origin downloads are
  tracked as `kad`, eDonkey link/server downloads as `ed2k`.
- Web actions: `/addlink` and `/config` now execute through the session
  (`addlink ...` / typed `setconfig`) via the daemon control socket or the
  foreground command queue, so edits persist to `config.xml` and reject
  malformed input.
- Web live state: foreground and daemon loops tick periodically to refresh
  download/upload progress in the web snapshot while idle, and the web server
  handles connections concurrently so slow searches do not block pages.
- Web security: per-login random session tokens replace the static
  `lphant_session=ok` cookie (forged cookies are rejected); logout and
  password changes revoke sessions, and cookies are `HttpOnly; SameSite=Strict`.
- Web search sorting (T39): `/search` sorts eDonkey/Kad results by `size` or
  `availability` in `asc`/`desc` order with visible controls.
- Web `/api/status` (T36): downloads/uploads include their network, and the
  JSON exposes config and eDonkey/Kad search state without removing existing
  fields.
- eDonkey links (T37): shared `lphant_core::ed2k::parse_link` parser reused by
  CLI and web; `/addlink` strictly validates format, size and 32-hex hash and
  returns `400` for malformed links in foreground and daemon modes.
- eDonkey sources (T38): `Ed2kService` tracks the active source per transfer
  and `sources <n> /D` shows only active downloading sources.
- BitTorrent: `bt add`, `torrent` and the web form accept HTTP(S) `.torrent`
  URLs in addition to local paths and magnets.
- CLI: `SIGINT`/`SIGTERM`/`SIGHUP` stop the foreground and daemon loops through
  the normal shutdown path (queue persistence and pid/socket cleanup); help
  lists `memory`, `threads` and `kad download`.
- Docs (T35): roadmap M7–M9 marked complete, stale limitations removed from
  `engine/README.md`, `analysis/hito1.md` and `analysis/hito2.md`.
- Release local `v0.5.8` (T40) sin push ni publicación en GitHub; T41a–T41e
  documentadas en `analysis/t41-release-validation.md` y quedan pendientes
  gated T41f (comprobación visual en navegador real), T41g (seeding BitTorrent
  entrante público con port-forward) y T42 (publicación en GitHub).
- Tests: 292 in total (bittorrent 34, cli 60+3, core 20, ed2k 115, kad 34,
  web 26).

## 0.5.7 — 2026-12-18

Release parche con el arreglo de búsqueda Kad validado en la regresión real.

### Fixed
- Kad: `lookup_values` avanza por hasta 64 contactos cercanos y consulta
  lotes de 8 contactos no consultados, evitando quedarse bloqueado en ocho
  nodos cercanos inalcanzables durante `kad searchkey` y `kad search`. Test
  de regresión con contactos muertos más cercanos que el nodo vivo.
- Regresión real 2026-12-18 sobre `0.5.6`: eDonkey, Kad y BitTorrent
  revalidados contra red pública (EPUB de 231169 B, 100 resultados de keyword
  y 4 fuentes Kad, seeding entrante 15/15 piezas en el puerto 51500); 268
  tests.

## 0.5.6 — 2026-12-18

### Security / Robustness (auditoría T32–T34)
- eDonkey/Kad (T32): límite de `1 MB` para blobs de tag antes de asignar,
  rechazo de `SendingPart` con `end < start`, validación de bitfields
  truncados antes de `Vec::with_capacity`, límite de `CompressedPart` al
  tamaño del bloque, y clamping seguro de counts en codificadores Kad;
  tests deterministas de paquetes truncados/aleatorios.
- BitTorrent (T33): límite de profundidad en bencode (`128`), overflow
  comprobado de longitud total de `.torrent`, límite de `4 MB` en respuestas
  HTTP de tracker, límite de `256 MB` y reservas fallibles en `PieceManager`,
  y `connect_timeout` real en `peer::connect`.
- Web (T33): límites de request line/header (`8 KiB`), `100` headers y body
  (`1 MiB`); validación de `Content-Length` y respuesta `400 Bad Request` a
  peticiones malformadas; `url_decode` opera sobre bytes y ya no puede hacer
  panic con secuencias `%` seguidas de UTF-8.
- CI (T34): instala `clippy` y exige
  `cargo clippy --workspace --all-targets -- -D warnings`.
- Tests: 267 en total (bittorrent 34, cli 51+1, core 18, ed2k 112, kad 33,
  web 18); `./tests/all.sh` OK y clippy limpio.

## 0.5.5 — 2026-12-18

### Added / Changed
- Métricas BitTorrent reales (T29): `uploaded_bytes` por torrent en `bt`,
  columnas de subida en `/bittorrent`, y totales/velocidad BT reales en
  `status` y `/api/status` (sin `(BT: 0)` fijo). `bt` muestra
  `uploaded=<bytes>` por torrent.
- Subida eDonkey más completa (T30): `HashSetRequest` (0x51) responde
  `HashSetAnswer` (0x52) con count 0 en ficheros de una parte y hashes MD4
  por parte en multi-parte; `RequestFileName` (0x58) responde
  `FileRequestAnswer` (0x59) con nombre; hashes no compartidos responden
  `FileRequestAnswerNoFile` (0x48).
- Limpieza final (T31): `cargo clippy --workspace --all-targets` sin avisos,
  `ROADMAP.md` con release actual `v0.5.5` y estado histórico corregido,
  READMEs/CHANGELOG actualizados.
- Tests: 249 en total (104 en `lphant-ed2k`, 51+1 en CLI);
  `./tests/all.sh` OK.

## 0.5.4 — 2026-12-18

### Fixed / Changed
- eDonkey upload compatible con clientes reales (T26): `SetRequestFileID`
  (0x4F) responde `FileStatus` (0x50) completo o `FileRequestAnswerNoFile`
  (0x48); acepta el orden real `Hello` → `SetRequestFileID` →
  `StartUploadRequest` → `RequestParts` (0x47).
- CLI (T27): `status` muestra `Connected to: Not Connected` y
  `HighID: False` cuando cae el servicio eDonkey, sin reutilizar el último
  servidor como si siguiera conectado.
- Servicio eDonkey (T28): `Ed2kConfig.peer_connect_timeout` configurable
  (5 s por defecto) y aplicado con `Connection::connect_timeout` en los
  workers de `--ed2k-server`; una fuente TEST-NET falla de forma acotada sin
  bloquear el worker.
- Bucle: `scripts/roadmap-loop.sh` ignora archivos sin versionar y el prompt
  consume cualquier tarea `[ ]` de `NEXT.md`; cola T26–T28 documentada y
  cerrada.

### Validated
- **G4 completa**: seeding BitTorrent entrante público validado con reenvío
  TCP/UDP `51500:51502` en el ASUS `192.168.2.1` → `10.8.0.6`.
  `check-host.net` conectó a `91.116.161.248:51500` desde Alemania, Irán y
  Polonia, y un peer externo en `vf2` (`192.168.2.30`) descargó el EPUB de
  dominio público de 231169 B (15/15 piezas, SHA-256 verificado) desde el
  seeder `lphant-engine`.
- Tests: 246 en total (103 en `lphant-ed2k`, 49+1 en CLI);
  `./tests/all.sh` OK.

## 0.5.3 — 2026-12-18

### Fixed (endurecimiento de descarga directa eDonkey)
- Timeout TCP acotado en `Connection::connect_timeout` (10 s por defecto, 5 s
  para peers en modo directo), con error claro que incluye `ip:puerto`.
- `Connection::request_sources` con plazo acotado para consultar `GetSources`
  y leer respuestas `FoundSources` sin bloquear la sesión.
- `download <n>` directo reintenta fuentes alternativas ante fuentes muertas,
  timeouts, pares en cola (`QueueRanking`) o cortes de conexión; reutiliza el
  mismo `.part` y mantiene el fallo rápido en errores de datos/hash.
- Tests nuevos de timeout/resolución de conexión, `GetSources` y fallback
  directo tras fuente muerta o peer en cola. Total: 243 tests (101 en
  `lphant-ed2k`, 48+1 en CLI); `./tests/all.sh` OK.

## 0.5.2 — 2026-12-18

### Fixed (descarga pública eDonkey real)
- Cliente-cliente eDonkey: handshake `Hello`/`HelloAnswer` y
  `SetRequestFileID` (0x4F) antes de `StartUploadRequest`; `RequestParts` con
  el layout legacy real (hash + tres `start` y tres `end`); soporte de
  `CompressedPart` (`0xC5 0x40`) con zlib y detección de `QueueRanking`.
- Descarga directa con `--download-dir`: se escribe el `.part.met` junto al
  `.part` ya creado para que la cola lo reutilice sin crear un `002.part`
  vacío.
- Tests de wire/compresión y mocks de descarga con handshake real (97 en
  `lphant-ed2k`, 236 en total; `./tests/all.sh` OK).
- Validación G4 ampliada: descarga pública de un EPUB de Project Gutenberg
  completada y *inbound* BitTorrent sondeado/documentado como bloqueado por
  NAT/VPN.

## 0.5.1 — 2026-12-18

### Fixed / Changed (validación G4 en red real)
- **Kad wire real eMule/aMule**: contactos de 25 B con IP little-endian,
  bootstrap real, ping/pong reales, `KADEMLIA2_REQ`/`RES`, búsqueda
  source/keyword 0x34/0x33, respuestas `SEARCH_RES` con tag lists, publish
  source/keyword, firewall `0x58` y descompresión zlib `0xE5`.
  `KadService` hace búsqueda iterativa de nodos y luego consulta los más
  cercanos.
- **eDonkey**: descompresión transparente de `OP_PACKEDPROT` (0xD4, zlib) en
  `Packet::read`, tags compactos con bit alto, `UINT64`/`BSOB`/`STR1..16` y
  devolución del prefijo seguro cuando una búsqueda supera el límite de
  10 000 resultados.
- **BitTorrent**: `add` usa `overwrite=true` para verificar y compartir
  ficheros ya completos sin fallar con `File exists`.
- eDonkey: `SearchResultItem::size/sources/completed` aceptan valores enteros
  compactos (`Uint8`/`Uint16`/`Uint32`/`Uint64`); los paquetes zlib que
  exceden el tamaño máximo se rechazan en lugar de truncarse.
- Tests: fixtures binarios de wire real (búsqueda eDonkey comprimida con tags
  compactos, bootstrap Kad `0xE5`, `SEARCH_RES` con tag lists y firewall 0x58)
  y pruebas de tramas truncadas/sobredimensionadas. Total: 234 tests.
- Documentación/evaluación G4 actualizada (`analysis/g4-network-validation.md`).

## 0.5.0 — 2026-12-18

### Removed
- Retirada completa del host Mono/C# (`src/LphantCli`), la CLI envoltorio
  `rust/`, los scripts `build.sh`/`run.sh`, el empaquetado Mono
  (`tools/package.sh`, `tools/lib/Mono.Cecil.dll`) y los tests dependientes de
  Mono/oráculo (`tests/smoke.sh`, `lifecycle.sh`, `web.sh`, `differential.sh`,
  `compare_wire.py`, `mock_ed2k_server.py`).
- El job de CI que instalaba Mono y compilaba el host; CI queda solo para el
  workspace Rust `engine/`.

### Changed
- `lphant-engine` es el único producto; `tests/all.sh` ejecuta
  `cargo fmt --all --check`, `cargo test --workspace` y el build de release sin
  runtime externo.
- README raíz y `engine/README.md` actualizados; `reference/`, `decompiled/` y
  `analysis/` se conservan como documentación histórica.
- Versión del workspace `engine/` a `0.5.0`.

## 0.4.4 — 2026-12-18

### Added
- LowID de eDonkey: límite `LOW_ID_LIMIT` (0x01000000) y
  `LowIdRetryHelper`, que rechaza un LowID tras un HighID hasta tres veces
  (`MAX_LOW_ID_RETRIES`) antes de aceptarlo.
- `CallBackRequest` (0x1C) y `CallBackRequested` (0x35) con wire exacto
  (`id:u32 LE`; `ip:u32 LE + port:u16 LE`), `Connection::request_callback` y
  `Ed2kService::request_callback`.
- `IdChange::is_high_id`/`is_low_id` y estado `Ed2kStatus.high_id` corregido
  según el límite real de Lphant.
- Tests de wire, helper de reintentos, LowID en el servicio, callback contra
  servidor mock y reintento tras un HighID previo.

## 0.4.3 — 2026-12-18

### Added
- Búsqueda por keyword de Kad: `KADEMLIA2_SEARCH_KEY_REQ` (0x33), con
  respuesta `KADEMLIA2_SEARCH_RES` (0x3B) y valores `KadKeyword`.
- `KadNode::search_key`, `KadService::search_keys` y búsqueda iterativa
  `KadService::lookup_keywords` (cuatro rondas sobre contactos cercanos).
- `kad searchkey <key-hex>` en el CLI para listar ficheros publicados bajo
  un hash de keyword.
- Tests de wire exacto (0x33), handler, dos nodos locales y render del CLI.

## 0.4.2 — 2026-12-11

### Added
- Firewall UDP de Kad: `KADEMLIA_FIREWALLED_REQ` (0x50),
  `KADEMLIA_FIREWALLED2_REQ` (0x53) y `KADEMLIA_FIREWALLED_RES` (0x51);
  el nodo responde con la IP externa observada.
- `kad firewall`: sonda al contacto más cercano y estado “UDP open” o
  “firewalled/timeout”.
- Tests de wire de los tres mensajes y de sonda entre dos nodos locales.

## 0.4.1 — 2026-12-11

### Added
- Controles web en primer plano: `POST /control` encola el comando y el REPL
  lo ejecuta (antes solo funcionaban en `--daemon`). Los botones de Downloads
  y BitTorrent están disponibles en ambos modos.
- Test end-to-end de control en primer plano (stop por web visible en `files`).

### Fixed
- El mock del diferencial de red mantiene la conexión 15 s, evitando el
  cierre prematuro que hacía fallar la búsqueda del oráculo.

## 0.4.0 — 2026-12-11

### Added (motor Rust, `engine/`)
- Workspace `engine/` con crates `core`, `ed2k`, `kad`, `bittorrent`, `web` y
  `cli`; binario `lphant-engine` sin dependencia de Mono.
- eDonkey: login/búsqueda/IDChange, `.part.met` (lectura y escritura byte a
  byte), descargas/subidas, servicio persistente con reconexión, fuentes,
  descargas en segundo plano cancelables/reintentables y subidas compartidas.
- Kad: IDs de 128 bits, routing, bootstrap, ping/find_node/get_peers/publish,
  búsqueda iterativa de fuentes, refresco de buckets y `kad refresh`.
- BitTorrent: fachada bloqueante sobre `librqbit` (add/list/pause/resume/remove).
- Web: páginas amuleweb + Kad/BitTorrent, login MD5, `/api/status` y
  controles de daemon (`POST /control`).
- CLI: comandos de sesión 1.09, tablas ASCII 3.51, daemon, flags de Kad/BT/
  web/eDonkey y `kad`/`bt`.
- Apagado limpio de workers de transferencia (join acotado) y velocidades
  reales en `status`, `files` y web.
- Tests: 225 en verde; `tests/differential.sh` compara status, ayuda, setpass,
  `.part.met`, mensajes vacíos y login/search de red contra el kernel 3.51.
- Licencia GPL-3.0-or-later con `engine/LICENSE` y `engine/NOTICE`
  (Lphant, aMule y librqbit).

## 0.3.0 — 2026-12-09

### Added
- Native Rust CLI (`rust/`) that supervises the Mono host over pipes:
  `--exec`, interactive REPL, `--quiet`, host/Mono/kernel discovery.
- Structural API discovery with Mono.Cecil (`--discover`): session ctor,
  gateway array, config type, start (`INIT_KRN`) and close (`config.d()`).
- Distributable packages: `tools/package.sh` and `tools/package.sh --with-mono`.
- Single-instance lock (`flock`; named Mono mutex is not cross-process).
- Clean shutdown on `SIGINT`/`SIGTERM`/`SIGHUP` via `CloseKernel`.
- Web interface control: `version`, `web on|off|status|url|open`.
- `tools/setup-vendor.sh` and packaging scripts.
- CI workflow: builds the Mono host and the Rust CLI on Ubuntu.

### Fixed
- HTTP status line `HTTP/1.x` → `HTTP/1.1` in a patched sibling copy
  (`eLePhant.http11.dll`); modern browsers and curl rejected the original.
- `setconfig WebInterfacePort` is not in the 3.51 telnet parser; the host
  updates the preference through `ah.b(string, object)` instead.
- EOF handling: the 3.51 command loop crashed on `null` and lost buffered
  lines because it creates a `StreamReader` per line. `LineStream` serves one
  line per read and answers `exit` at EOF.
- Web password hint: the stored `RemotePassword` is a hash; the login password
  is the plaintext given to `setpass`.

## 0.2.0 — 2026-12-09

### Added
- Mono host port of `lphant-CmdLine` 1.08 to the obfuscated 3.51 kernel:
  `l7` (CKernel), `l7.k` (`ff[]` gateways), `l7.f()`/`l7.b()`, `cg` session.
- `--api-check` with SHA-256 verification of the 3.51 kernel.
- Evidence and mapping documentation (`analysis/`).
- Tests: smoke, lifecycle (lock + signals) and web end-to-end.

## 0.1.0 — 2026-12-09

### Added
- Initial decompilation of the 1.08 command line client and the 3.51 kernel.
- In-process reflection bootstrap and telnet session wiring.
