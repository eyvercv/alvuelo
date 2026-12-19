#!/usr/bin/env bash
# Compila Alvuelo y su instalador. Uso: bash herramientas/empaquetar.sh [perfil] [carpeta de salida]
# Necesita en el entorno VULKAN_SDK y, en LIB, su carpeta Lib.
set -euo pipefail
cd "$(dirname "$0")/.."
perfil=${1:-rapido} salida=${2:-dist}
meta=$(cargo metadata --format-version 1 --no-deps | python -X utf8 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')
bin="$meta/$perfil"
[ "$perfil" = dev ] && bin="$meta/debug"
cargo build --locked --profile "$perfil" -p alvuelo
env -u ALVUELO_PAYLOAD cargo build --locked --profile "$perfil" -p alvuelo-setup --bin uninstall
carga="$bin/carga"
# Los mensajes de error de Rust llevan la carpeta del usuario que compila: se tapa con el mismo largo.
tapar() { python -X utf8 -c 'import os,sys
u=os.path.expanduser("~").encode()+b"\\"; x=b"C:\\Users\\"; n=x+b"x"*(len(u)-len(x)-1)+b"\\"
for p in sys.argv[1:]:
    d=open(p,"rb").read(); open(p,"wb").write(d.replace(u,n))' "$@"; }
rm -rf "$carga"; mkdir -p "$carga"
cp "$bin/alvuelo.exe" "$bin/uninstall.exe" app/transcribe-libs/*.dll LICENSE LICENCIAS-TERCEROS.txt "$carga/"
tapar "$carga/alvuelo.exe" "$carga/uninstall.exe"
cp -r app/resources "$carga/resources"
ALVUELO_PAYLOAD=$(cygpath -w "$carga") cargo build --locked --profile "$perfil" -p alvuelo-setup --features payload --bin alvuelo-setup
mkdir -p "$salida"; cp "$bin/alvuelo-setup.exe" "$salida/"; tapar "$salida/alvuelo-setup.exe"
ls -la "$salida/alvuelo-setup.exe"
