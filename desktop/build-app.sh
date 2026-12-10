#!/bin/bash
# Construye OnTheSpot.app y OnTheSpot.dmg (arm64) en desktop/dist. Firma: ver más abajo.
set -euo pipefail
cd "$(dirname "$0")"
ROOT="$(cd .. && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"

(cd "$ROOT/ui" && npm ci --silent && npm run build >/dev/null)
./build-server.sh
npm ci --silent
RUSTFLAGS="--remap-path-prefix=$HOME=/build" npx tauri build --bundles app

APP_SRC="src-tauri/target/release/bundle/macos/OnTheSpot.app"
mkdir -p dist
APP="dist/OnTheSpot.app"
rm -rf "$APP" && ditto "$APP_SRC" "$APP"
# El servidor se copia aquí y no con bundle.resources: ditto conserva enlaces simbólicos y permisos.
ditto build/server "$APP/Contents/Resources/server"
cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE"

# Firma: ad hoc por defecto. Con SIGN_IDENTITY (p. ej. "Developer ID Application: …") firma con
# hardened runtime; con NOTARY_PROFILE (perfil de `xcrun notarytool store-credentials`) además notariza.
IDENTITY="${SIGN_IDENTITY:--}"
SIGN=(codesign --force --sign "$IDENTITY")
[ "$IDENTITY" != "-" ] && SIGN+=(--options runtime --timestamp)
ENT=(--entitlements entitlements.plist)

# Primero cada binario Mach-O de dentro (los ejecutables con sus entitlements) y después la app.
find "$APP/Contents/Resources/server" -type f -exec file --mime-type {} + |
  grep -E ': +application/x-mach-binary' | sed -E 's/: +application\/x-mach-binary$//' |
  while IFS= read -r f; do
    if [ -x "$f" ] && ! [[ "$f" == *.so || "$f" == *.dylib ]]; then "${SIGN[@]}" "${ENT[@]}" "$f"; else "${SIGN[@]}" "$f"; fi
  done
"${SIGN[@]}" "${ENT[@]}" "$APP"
codesign --verify --deep --strict "$APP"

STAGE="build/dmg" && rm -rf "$STAGE" && mkdir -p "$STAGE"
ditto "$APP" "$STAGE/OnTheSpot.app"
ln -s /Applications "$STAGE/Aplicaciones"
rm -f dist/OnTheSpot.dmg
hdiutil create -quiet -volname OnTheSpot -srcfolder "$STAGE" -format UDZO dist/OnTheSpot.dmg
codesign --force --sign "$IDENTITY" $([ "$IDENTITY" != "-" ] && echo --timestamp) dist/OnTheSpot.dmg

if [ -n "${NOTARY_PROFILE:-}" ]; then
  # Un solo envío: el ticket del .dmg cubre también la app que lleva dentro.
  xcrun notarytool submit dist/OnTheSpot.dmg --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple dist/OnTheSpot.dmg
  xcrun stapler staple "$APP"
  spctl -a -vv -t open --context context:primary-signature dist/OnTheSpot.dmg
  spctl -a -vv "$APP"
fi
echo "Listo: $(pwd)/dist/OnTheSpot.app y $(pwd)/dist/OnTheSpot.dmg ($(du -sh dist/OnTheSpot.dmg | cut -f1))"
