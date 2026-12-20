# Validación de release T41 — `lphant-engine` 0.5.8

Fecha: 2026-12-20
Binario: `engine/target/release/lphant-engine` (`lphant-engine 0.5.8`)
Temporales: `/tmp/opencode/t41` (fuera del repo; sin binarios ni descargas en
el árbol de trabajo).

## T41a — eDonkey en red pública — OK

Servidor público usado: `85.17.116.222:6082` (`ed2k-rust`, entrada del
`server.met` actual de `upd.emule-security.org`; también usado en G4). Se
intentó primero `146.19.248.158:4325`, que respondió a `search gutenberg` pero
no devolvió el EPUB objetivo en la búsqueda ni respondió a `GetSources` en el
plazo; se cambió a `ed2k-rust`, que devolvió el objetivo y sirvió el fichero.

Comando de arranque (entrada por stdin en primer plano):

```bash
/tmp/opencode/t41/run_t41a_v2.py
# equivalente:
engine/target/release/lphant-engine \
  --ed2k-server 85.17.116.222:6082 \
  --download-dir /tmp/opencode/t41/ed2k-dl
```

Secuencia de comandos enviada y salidas clave:

```text
status
Connected to: 85.17.116.222:6082 (Files: 0 Users: 0)
HighID: False
Downloaded:0 (EDK: 0)(BT: 0)(Webcache: 0)
...
Connections:0 (EDK: 0)(BT: 0)

search gutenberg
   0: [Gutenberg 15716] _ The Great Round World and W A Weekly Magazine for Boys and Girls - Various.emulecollection (2656180 bytes) sources=6
   ...
 224: La Galaxia Gutenberg - Marshall McLuhan - 7193 - spa.epub (660950 bytes) sources=1
# 225 resultados reales devueltos por el servidor

search Chemical History Candle
   0: [Gutenberg 14474] _ The Chemical History of a Candle - Faraday, Michael.epub (231169 bytes) sources=2

download 0
queued [Gutenberg 14474] _ The Chemical History of a Candle - Faraday, Michael.epub (231169 bytes) with 1 source(s)

sources 0 /D
   0: 146.70.65.229:36845

sources 0
   0: 146.70.65.229:36845

files
+----------------------------------+----------+------+------------+-----------+
| n - File Name                    |      size|    % |    Sources |     Speed |
+----------------------------------+----------+------+------------+-----------+
| 0 E! [Gutenberg 14474] _ The Chem|    225 KB| 100% |      0/0/0 |      0KB/s|

fileinfo 0
Name : [Gutenberg 14474] _ The Chemical History of a Candle - Faraday, Michael.epub
PercentCompleted : 100
RemainingBytes : 0
Size : 231169
Status : Complete
Transfer : idle
Hash : 4152056EB61A3333D54AEB51BC442B8D

status
Connected to: 85.17.116.222:6082 (Files: 1 Users: 0)
Downloaded:231169 (EDK: 231169)(BT: 0)(Webcache: 0)

sources 0 /D
No sources found
```

El filtro `/D` mostró la fuente activa (`146.70.65.229:36845`) durante la
transferencia y quedó vacío al completarse; `sources 0` listó todas las
fuentes (la misma fuente devuelta por el servidor). El par público observado
coincide con el documentado en G4.

Verificación del fichero descargado:

```bash
ls -l /tmp/opencode/t41/ed2k-dl/001.part
# -rw-r--r-- 1 zital zital 231169 ... 001.part (más 001.part.met)
sha256sum /tmp/opencode/t41/ed2k-dl/001.part
# 13398afb8774af7c0be222a1bb8468c8edfd98955edc4728da3d5afa1fe7269e
```

Coincide con los 231169 B, el hash eDonkey
`4152056EB61A3333D54AEB51BC442B8D` y el SHA-256 esperados en `NEXT.md`; el
`.part` empieza por `PK\x03\x04` (EPUB/ZIP). La transcripción completa de la
sesión quedó en `/tmp/opencode/t41/t41a-transcript.log` (no versionada). El
árbol del repo no contiene ficheros de descarga.

## T41b–T41g

Pendientes de sus iteraciones/gating correspondientes.
