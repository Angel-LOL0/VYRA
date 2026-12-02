#!/usr/bin/env bash
# Ejecuta la prueba de "jornada completa sin Internet" dentro de un namespace de red VACÍO
# (solo existe la interfaz loopback). Si VYRA necesitara red para algo, fallaría aquí.
# Requisitos: Linux con `unshare` (util-linux).
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"

# 1) Compilar con red normal (descarga dependencias si hace falta)
cargo test -p vyra-core --no-run

# 2) Ejecutar sin red
echo "── interfaces de red visibles dentro del entorno aislado ──"
unshare -rn sh -c 'tail -n +3 /proc/net/dev | cut -d: -f1 | tr -d " "'
echo "────────────────────────────────────────────────────────────"
POS_REQUIRE_NO_NETWORK=1 unshare -rn \
  cargo test -p vyra-core --offline --test required_tests t8_jornada_completa_sin_internet -- --nocapture --test-threads=1
