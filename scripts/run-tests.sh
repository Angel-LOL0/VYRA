#!/usr/bin/env bash
# Ejecuta todas las pruebas del núcleo y, aparte, la jornada completa SIN red.
# Uso:  ./scripts/run-tests.sh
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"

echo "== 1/3  Todas las pruebas del núcleo (vyra-core) =="
cargo test -p vyra-core

echo
echo "== 2/3  Jornada completa dentro de un espacio de red vacío (Linux) =="
if command -v unshare >/dev/null && unshare -rn true 2>/dev/null; then
  unshare -rn cargo test --offline -p vyra-core --test required_tests t8
else
  echo "(omitido: 'unshare -rn' no disponible; en macOS/Windows desconecta la red y ejecuta:"
  echo "   cargo test -p vyra-core --test required_tests t8 )"
fi

echo
echo "== 3/3  Typecheck del frontend =="
cd ..
pnpm exec tsc --noEmit && echo "ok"
