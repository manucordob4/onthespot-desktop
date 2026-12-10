#!/bin/bash
# Construye OnTheSpot.app y OnTheSpot.dmg (arm64, firma ad hoc) en desktop/dist.
set -euo pipefail
cd "$(dirname "$0")"
ROOT="$(cd .. && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"

(cd "$ROOT/ui" && npm ci --silent && npm run build >/dev/null)
./build-server.sh
npm ci --silent
npx tauri build --bundles app

APP_SRC="src-tauri/target/release/bundle/macos/OnTheSpot.app"
mkdir -p dist
APP="dist/OnTheSpot.app"
rm -rf "$APP" && ditto "$APP_SRC" "$APP"
# El servidor se copia aquí y no con bundle.resources: ditto conserva enlaces simbólicos y permisos.
ditto build/server "$APP/Contents/Resources/server"
cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE"

# Firma ad hoc: primero cada binario Mach-O de dentro y después la app.
find "$APP/Contents/Resources/server" -type f \( -perm -u+x -o -name '*.so' -o -name '*.dylib' \) -print0 |
  while IFS= read -r -d '' f; do
    if file -b "$f" | grep -q Mach-O; then codesign --force --sign - "$f"; fi
  done
codesign --force --sign - "$APP"
codesign --verify --deep --strict "$APP"

STAGE="build/dmg" && rm -rf "$STAGE" && mkdir -p "$STAGE"
ditto "$APP" "$STAGE/OnTheSpot.app"
ln -s /Applications "$STAGE/Aplicaciones"
rm -f dist/OnTheSpot.dmg
hdiutil create -quiet -volname OnTheSpot -srcfolder "$STAGE" -format UDZO dist/OnTheSpot.dmg
codesign --force --sign - dist/OnTheSpot.dmg
echo "Listo: $(pwd)/dist/OnTheSpot.app y $(pwd)/dist/OnTheSpot.dmg ($(du -sh dist/OnTheSpot.dmg | cut -f1))"
