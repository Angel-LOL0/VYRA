#!/usr/bin/env bash
# Ejecuta pruebas del núcleo, la jornada sin red, Vitest y typecheck.
# Uso:  ./scripts/run-tests.sh
set -euo pipefail
root="$(dirname "$0")/.."
cd "$root/src-tauri"

echo "== 1/4  Todas las pruebas del núcleo (vyra-core) =="
cargo test -p vyra-core

echo
echo "== 2/4  Jornada completa dentro de un espacio de red vacío (Linux) =="
if command -v unshare >/dev/null && unshare -rn true 2>/dev/null; then
  unshare -rn cargo test --offline -p vyra-core --test required_tests t8
else
  echo "(omitido: 'unshare -rn' no disponible; en macOS/Windows desconecta la red y ejecuta:"
  echo "   cargo test -p vyra-core --test required_tests t8 )"
fi

echo
echo "== 3/4  Pruebas del frontend (Vitest) =="
cd "$root"
pnpm test

echo
echo "== 4/4  Typecheck del frontend =="
pnpm exec tsc --noEmit && echo "ok"
