#!/usr/bin/env bash
set -euo pipefail

# build-portable-tarball.sh
# Packages ArmoryVault into a self-contained portable directory and .tar.gz archive.

VERSION="${1:-3.1.3}"
BINARY_PATH="${2:-armoryvault}"
OUTPUT_DIR="${3:-.}"

PORTABLE_DIR="ArmoryVault-${VERSION}-portable-linux-x64"
ARCHIVE_NAME="${PORTABLE_DIR}.tar.gz"

echo "Assembling portable Linux bundle for ArmoryVault v${VERSION}..."
rm -rf "$PORTABLE_DIR" "$ARCHIVE_NAME"
mkdir -p "$PORTABLE_DIR"

# Copy binary
cp "$BINARY_PATH" "$PORTABLE_DIR/ArmoryVault"
chmod +x "$PORTABLE_DIR/ArmoryVault"

# Copy icons and desktop entry
if [ -f "src-tauri/icons/128x128.png" ]; then
  cp "src-tauri/icons/128x128.png" "$PORTABLE_DIR/armoryvault.png"
elif [ -f "com.armoryvault.desktop.png" ]; then
  cp "com.armoryvault.desktop.png" "$PORTABLE_DIR/armoryvault.png"
fi

cat << 'EOF' > "$PORTABLE_DIR/com.armoryvault.desktop.desktop"
[Desktop Entry]
Name=ArmoryVault
Comment=Privacy-first firearm inventory, reloading ledger, and offline ballistics suite
Exec=AppRun %u
Icon=armoryvault
Type=Application
Categories=Utility;Database;Office;
Terminal=false
StartupWMClass=armoryvault
EOF

cat << 'EOF' > "$PORTABLE_DIR/AppRun"
#!/usr/bin/env bash
HERE="$(cd "$(dirname "$0")" && pwd)"
export LD_LIBRARY_PATH="${HERE}/lib:${LD_LIBRARY_PATH:-}"
export WEBKIT_DISABLE_DMABUF_RENDERER="${WEBKIT_DISABLE_DMABUF_RENDERER:-1}"
exec "${HERE}/ArmoryVault" "$@"
EOF
chmod +x "$PORTABLE_DIR/AppRun"

cat << EOF > "$PORTABLE_DIR/README.txt"
ArmoryVault Portable for Linux (x86_64)
Version: ${VERSION}
Website: https://armstrader.store

QUICK START:
Run ./AppRun or ./ArmoryVault directly from this directory.
No installation or root privileges required.
EOF

tar -czf "${OUTPUT_DIR}/${ARCHIVE_NAME}" "$PORTABLE_DIR"
echo "Successfully created portable archive: ${OUTPUT_DIR}/${ARCHIVE_NAME}"
