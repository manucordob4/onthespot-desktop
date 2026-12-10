#!/bin/bash
# Monta desktop/build/server: Python 3.12 independiente con las dependencias,
# el código de api/src, la interfaz compilada y ffmpeg, ffprobe y deno (arm64).
set -euo pipefail
cd "$(dirname "$0")"
ROOT="$(cd .. && pwd)"
OUT="$PWD/build/server"
VENDOR="$PWD/vendor"

FFMPEG_BASE="https://ffmpeg.martin-riedl.de/download/macos/arm64/1795207104_9.1"
DENO_URL="https://github.com/denoland/deno/releases/download/v2.9.9/deno-aarch64-apple-darwin.zip"

[ "$(uname -m)" = arm64 ] || { echo "Solo arm64"; exit 1; }

fetch() { # url destino sufijo: descarga y comprueba el sha256 publicado junto al archivo
  [ -f "$2" ] && return 0
  curl -fsSL -o "$2.tmp" "$1"
  curl -fsSL -o "$2.sha256" "$1$3"
  [ "$(shasum -a 256 "$2.tmp" | cut -d' ' -f1)" = "$(grep -oE '[0-9a-f]{64}' "$2.sha256" | head -1)" ] \
    || { echo "sha256 distinto en $1"; exit 1; }
  mv "$2.tmp" "$2"
}

mkdir -p "$VENDOR"
fetch "$FFMPEG_BASE/ffmpeg.zip" "$VENDOR/ffmpeg.zip" .sha256
fetch "$FFMPEG_BASE/ffprobe.zip" "$VENDOR/ffprobe.zip" .sha256
fetch "$DENO_URL" "$VENDOR/deno.zip" .sha256sum

rm -rf "$OUT" && mkdir -p "$OUT/bin"
for z in ffmpeg ffprobe deno; do unzip -oq "$VENDOR/$z.zip" -d "$OUT/bin"; done
chmod +x "$OUT/bin/"*

# Python independiente (python-build-standalone, gestionado por uv).
uv python install 3.12 >/dev/null
PYSRC="$(cd "$(dirname "$(uv python find --managed-python 3.12)")/.." && pwd -P)"
cp -R "$PYSRC" "$OUT/python"
PY="$OUT/python/bin/python3"
rm -f "$OUT/python/lib/python3.12/EXTERNALLY-MANAGED"

uv export --project "$ROOT/api" --frozen --no-dev --no-hashes --no-emit-project > build/requirements.txt
uv pip install --quiet --python "$PY" -r build/requirements.txt pip

# Quita rutas de la máquina de compilación: el .app se publica.
install_name_tool -id @rpath/libpython3.12.dylib "$OUT/python/lib/libpython3.12.dylib"
sed -i '' "s#$PYSRC#/install#g" "$OUT"/python/lib/python3.12/_sysconfigdata_*.py
# Lanzadores de consola con la ruta de compilación en el shebang; la app usa python3 -m.
for f in "$OUT"/python/bin/*; do if grep -qI "$OUT" "$f"; then rm -f "$f"; fi; done

mkdir -p "$OUT/src"
cp -R "$ROOT/api/src/onthespot" "$OUT/src/"
cp -R "$ROOT/ui/dist" "$OUT/ui"
cp server/entry.py server/ajustes-hifi.json "$OUT/"
cp "$ROOT/LICENSE" "$OUT/"

# Precompila: la app no escribe .pyc dentro del .app (rompería el sello de la firma).
find "$OUT" -name __pycache__ -type d -prune -exec rm -rf {} +
"$PY" -m compileall -q -j0 -s "$OUT" -p /server "$OUT/python/lib" "$OUT/src" >/dev/null || true
echo "Servidor montado en $OUT ($(du -sh "$OUT" | cut -f1))"
