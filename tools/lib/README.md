# Bundled dependency

`Mono.Cecil.dll` 0.11.1 is bundled so `--discover` builds and runs without a
Mono GAC lookup.

- Project: <https://github.com/jbevain/cecil>
- License: MIT, see `Mono.Cecil.LICENSE.txt`
- Copied from the Mono 6.12 GAC (`gac/Mono.Cecil/0.11.1.0__0738eb9f132ed756`).

To update it, replace the DLL and the license file together.
