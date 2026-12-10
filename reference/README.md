# reference/ — de-ofuscación del kernel 3.51

Experimento del **Hito 0**: intentar convertir la decompilación del kernel
(`decompiled/kernel351/eLePhant.decompiled.cs`) en un ensamblado compilable
que sirva de oráculo para el port a Rust.

Resultado: **de-ofuscación lograda, recompilación completa no lograda**. El
detalle está en `../analysis/hito0.md`.

## Contenido

Entrada: `../decompiled/kernel351/eLePhant.decompiled.cs`.

| Fichero | Descripción |
|---|---|
| `Deobfuscate/` | renombrador semántico Roslyn (`plan` / `fastrename`) |
| `fixups.py` | arreglos estructurales (interfaces, accessors, `ref` locales) |
| `build.sh` | pipeline completo |

## Uso

```bash
sudo apt-get install -y dotnet-sdk-8.0 mono-complete libgdiplus
./reference/build.sh
```

Genera en `reference/build/`:

- `eLePhant.renamed.cs` — fuente de-ofuscado (~64 errores estructurales).
- `eLePhant.fixed.cs` — + arreglos (~478 errores latentes de referencias).
- `renamed.log`, `fixed.log` — diagnósticos de Roslyn.

## Modos del renombrador

```bash
dotnet run --project reference/Deobfuscate -- plan reference/eLePhant.cs --verbose
dotnet run --project reference/Deobfuscate -- fastrename reference/eLePhant.cs out.cs
```

`plan` enumera las colisiones; `fastrename` renombra campos, tipos anidados y
delegados con prefijos (`field_`, `T_`, `meth_`) y parchea las referencias por
contexto (invocación / tipo / valor). Respeta los nombres que usa la reflexión:
`l7.k`, `l7.c`, `l7.f()`, `l7.b()`, `cg` y los getters/setters de `ah`.

## Por qué no compila

Dotfuscator reutiliza `a`, `b`, `c`… para tipos, campos y métodos de la misma
clase, e ILSpy pierde directivas `.override`, emite accessors explícitos y omite
locales `ref`. Arreglar los errores estructurales destapa ~478 referencias
ambiguas que estaban latentes. Ver `../analysis/hito0.md`.
