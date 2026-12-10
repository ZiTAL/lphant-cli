# Lphant 1.09 — referencia nombrada (decompilada)

`eLePhant.dll` 1.09 (2005) **no está ofuscado**. Se decompiló con ILSpy 8.2 a
`decompiled/` (152 ficheros C# + proyecto). Es la referencia con nombres
reales más cercana a 3.51, que sí está ofuscado.

No es el oráculo (ese es 3.51, `vendor/lphant-3.51/app/eLePhant.dll`). Se usa
como **spec con nombres** para el port a Rust y para mapear los nombres
ofuscados de 3.51.

## Qué contiene

- `decompiled/eLePhant.TelnetInterface/CTelnetSession.cs` — parser y comandos
  del CLI telnet.
- `decompiled/eLePhant.WebInterface/` — `CWebServer`, `CWebServerSession` y
  plantillas embebidas (`logon.asp`, `main.asp`, `addlink.asp`, `list.xml`,
  `list.xsl`, `style.xsl`, `status.asp`, `uploads.asp`, `servers.asp`,
  `preferences.asp`).
- `decompiled/eLePhant.eDonkey/` — `CKernel`, `CInterfaceGateway`, `CClient`,
  `CFile`, `CHash`, `CQueue`, `CConnection`, `CServer`, `CServersList`,
  `CSourcesList`, `CFilesList`, `CWebCache`…
- `decompiled/eLePhant.Classes/Config.cs` — `Config`.
- `license.txt`, `readme.txt`, `changelog.txt`.

## Regenerar

```bash
dotnet tool install -g ilspycmd --version 8.2.0.7535
DOTNET_ROLL_FORWARD=Major ilspycmd -p -o reference/lphant-1.09/decompiled \
  -r vendor/lphant-1.09 vendor/lphant-1.09/eLePhant.dll
```

## Licencia

GPLv2 (`license.txt`), Copyright (C)2003 Juanjo. Código derivado por
decompilación para interoperabilidad; se mantiene GPLv2.
