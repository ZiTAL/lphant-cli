# Hito 0 — De-ofuscación y recompilación de referencia

Fecha: 2026-12-10
Estado: **de-ofuscación lograda; recompilación completa NO lograda**.

## Objetivo

Convertir `decompiled/kernel351/eLePhant.decompiled.cs` (salida de ILSpy del
kernel ofuscado con Dotfuscator) en un `eLePhant.ref.dll` compilable que sirva
de oráculo instrumentable para el futuro port a Rust.

## Herramientas

- **Roslyn** (`dotnet-sdk-8.0`, `csc.dll`): `mcs` de Mono 6.8 solo llega a C# 7.2
  y la decompilación usa C# 8/9 (`switch` expressions, `is not`, etc.).
- Referencias de **Mono 4.5** (`/usr/lib/mono/4.5`): `mscorlib`, `System`,
  `System.Web`, `System.Drawing`, `System.Runtime.Remoting`,
  `ICSharpCode.SharpZipLib`.
- `reference/Deobfuscate/`: renombrador semántico basado en Roslyn.
- `reference/fixups.py`: arreglos estructurales que el decompilador no supo
  expresar.
- `reference/build.sh`: pipeline completo y reproducible.

## Resultados

| Etapa | Errores |
|---|---|
| `eLePhant.decompiled.cs` tal cual (Roslyn) | **762** |
| Tras de-ofuscar (561 símbolos, 3.712 tokens) | **64** |
| Tras arreglos estructurales | **478** (errores latentes que el compilador destapa) |

Desglose de los 762 iniciales: 605 `CS0102`, 100 `CS0542`, 17 `CS0052`,
15 `CS0535`, 9 `CS0540`, 8 `CS0683`, 7 `CS0534`, 1 `CS0506`.

Los 64 restantes tras de-ofuscar son **estructurales**: 22 `CS0535`
(implementaciones de interfaz cuyos métodos públicos se renombraron), 17
`CS0052` (structs privados), 9 `CS0540`, 8 `CS0683`, 7 `CS0534` y 1 `CS0506`.

## Causas raíz

1. **Colisiones de nombres de Dotfuscator**: el mismo identificador (`a`, `b`,
   `c`…) se usa para tipos, campos, métodos y delegados dentro de la misma
   clase. C# no lo permite (CS0102/CS0542) aunque el IL sí.
2. **Directivas `.override` perdidas por ILSpy**: clases que implementan
   `IServerChannelSink`, `IServerChannelSinkProvider`, `ICryptoTransform`,
   `IAsyncResult` con métodos renombrados, sin implementación explícita.
3. **Accessors explícitos**: ILSpy emite `bool IAsyncResult.get_IsCompleted()`
   en vez de la propiedad `bool IAsyncResult.IsCompleted { get; }` (CS0683).
4. **Locales `ref` sin declarar**: ILSpy omite `reference`, `reference2`,
   `reference3` en el transform de MD4 (93 CS0103).
5. **Referencias ambiguas**: `l7.d`, `ig.a`, `bd.c`… pueden ser campo, método o
   tipo anidado a la vez. El modelo semántico de Roslyn elige uno y las
   referencias restantes se rompen en cuanto desaparece el error que las
   enmascaraba.

El punto 5 es el bloqueante real: al arreglar los 57 errores estructurales, el
compilador destapa ~478 referencias ambiguas que antes quedaban ocultas por el
error de interfaz. No son errores nuevos; estaban latentes.

## Veredicto

- **No se dispone de un oráculo recompilado.** El `eLePhant.ref.dll` no se
  genera.
- El **fuente de-ofuscado** (`reference/build/eLePhant.renamed.cs`) sí es útil:
  reduce 762 → 57 errores y deja nombres legibles (`field_*`, `meth_*`, `T_*`)
  sin tocar los nombres del perfil de reflexión (`l7.k`, `l7.c`, `l7.f()`,
  `l7.b()`, `cg`, API de `ah`).
- Recomendación: usar la **DLL original** como oráculo
  (`tools/setup-vendor.sh` con los binarios del usuario) y el fuente
  de-ofuscado como **especificación del port a Rust**.

## Artefactos

```
decompiled/kernel351/eLePhant.decompiled.cs   entrada
reference/
  Deobfuscate/             renombrador Roslyn (plan | fastrename)
  fixups.py                arreglos estructurales
  build.sh                 pipeline (deofuscar + fixups + compilar)
  build/eLePhant.renamed.cs  fuente de-ofuscado (57 errores)
  build/eLePhant.fixed.cs    + fixups (478 errores latentes)
  build/*.log              diagnósticos
```

Ejecución:

```bash
sudo apt-get install -y dotnet-sdk-8.0 mono-complete libgdiplus
./reference/build.sh
```

## Siguientes pasos

1. Obtener `eLePhant.dll` original vía `tools/setup-vendor.sh` y usarlo como
   oráculo (ejecutable con Mono 6.12), sin recompilar.
2. Si se insiste en recompilar: mejorar el renombrador con un **resolvedor de
   nombres por contexto** (invocación / tipo / valor) y resolver las cadenas de
   `override`/interfaz renombrando la jerarquía completa, no métodos sueltos.
3. Alternativa más limpia: re-decompilar con una versión reciente de ILSpy que
   emita `.override` y accessors correctamente (requiere la DLL original).
4. Para el port R3: usar `eLePhant.renamed.cs` como referencia de protocolo y
   algoritmos; validar contra el oráculo (DLL original) con tests diferenciales.
