#!/bin/bash
# Construit target/Evoli.app (release, icône incluse, signature locale ad hoc).
set -euo pipefail
cd "$(dirname "$0")/.."
# Aucun chemin local dans le binaire distribué.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=."$'\x1f'"--remap-path-prefix=$HOME=/home"

APP=target/Evoli.app
EXE=Evoli
NOM="Evoli"
ID=local.evoli
SVG=assets/icone.svg
ICON=target/icone
FEATURES=""
case "${1:-}" in
  --demo) FEATURES="--features=demo-only"; APP=target/EvoliDemo.app; EXE=EvoliDemo; NOM="Evoli Démo"; ID=local.evoli.demo; ICON=target/icone-demo ;;
  "") ;;
  *) echo "Usage : $0 [--demo]" >&2; exit 2 ;;
esac
# Images personnelles : seulement dans Evoli.app, jamais dans la démo distribuée.
PERSO=""
if [ "$EXE" = Evoli ] && [ -d assets/perso ]; then
  PERSO=assets/perso
  if [ -f "$PERSO/icone.svg" ]; then SVG="$PERSO/icone.svg"; fi
  echo "Images personnelles incluses : ne distribuez pas cette copie."
fi
cargo run --locked -q --release -p evoli-icone -- "$SVG" "$ICON"
cargo build --locked -q --release -p evoli $FEATURES
DEST="$APP"
STAGE=$(mktemp -d target/bundle.XXXXXX)
trap 'rm -rf "$STAGE"' EXIT
APP="$STAGE/$EXE.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/evoli "$APP/Contents/MacOS/$EXE"
strip -x "$APP/Contents/MacOS/$EXE"
cp "$ICON"/Evoli.icns "$APP/Contents/Resources/Evoli.icns"
cp "$ICON"/icone-1024.png "$APP/Contents/Resources/icone.png"
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>$EXE</string>
  <key>CFBundleDisplayName</key><string>$NOM</string>
  <key>CFBundleIdentifier</key><string>$ID</string>
  <key>CFBundleExecutable</key><string>$EXE</string>
  <key>CFBundleIconFile</key><string>Evoli</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleDevelopmentRegion</key><string>fr</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
if [ -n "$PERSO" ]; then
  mkdir -p "$APP/Contents/Resources/compagnons"
  for nom in voltali aquali phyllali pyroli noctali givrali mentali nymphali; do
    if [ -f "$PERSO/$nom.png" ]; then cp "$PERSO/$nom.png" "$APP/Contents/Resources/compagnons/"; fi
  done
fi
cp LICENSE.md NOTICE "$APP/Contents/Resources/"
python3 scripts/licences.py > "$APP/Contents/Resources/LICENCES-TIERCES.txt"
codesign --force -s - "$APP"
codesign --verify --strict "$APP"
if [ -d "$DEST" ]; then mv "$DEST" "$STAGE/previous.app"; fi
if ! mv "$APP" "$DEST"; then
  if [ -d "$STAGE/previous.app" ]; then mv "$STAGE/previous.app" "$DEST"; fi
  exit 1
fi
echo "Construit : $(pwd)/$DEST"
