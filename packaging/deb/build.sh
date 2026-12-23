#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-$(grep '^version = ' Cargo.toml | head -n1 | cut -d '"' -f2)}"
VERSION="${VERSION#v}"
ARCH="${2:-amd64}"
OUT="${3:-g502-hub_${VERSION}_${ARCH}.deb}"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
chmod 0755 "$STAGE"

mkdir -p \
  "$STAGE/DEBIAN" \
  "$STAGE/usr/bin" \
  "$STAGE/usr/lib/udev/rules.d" \
  "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/scalable/apps" \
  "$STAGE/usr/share/doc/g502-hub"

install -m 0755 target/release/g502-hub "$STAGE/usr/bin/g502-hub"
install -m 0755 target/release/g502-hubd "$STAGE/usr/bin/g502-hubd"
install -m 0644 udev/70-g502-hub.rules "$STAGE/usr/lib/udev/rules.d/70-g502-hub.rules"
install -m 0644 assets/io.github.lucas_martinati.G502Hub.svg \
  "$STAGE/usr/share/icons/hicolor/scalable/apps/io.github.lucas_martinati.G502Hub.svg"
install -m 0644 LICENSE "$STAGE/usr/share/doc/g502-hub/copyright"

cat > "$STAGE/usr/share/applications/io.github.lucas_martinati.G502Hub.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=G502 Hub
Comment=Logitech G502 HERO settings, Lightsync RGB, macros and game rules
Exec=/usr/bin/g502-hub
Icon=io.github.lucas_martinati.G502Hub
StartupWMClass=io.github.lucas_martinati.G502Hub
Terminal=false
Categories=Utility;HardwareSettings;Settings;
Keywords=Logitech;G502;HERO;DPI;RGB;Lightsync;Mouse;Macro;
EOF

chmod 0644 "$STAGE/usr/share/applications/io.github.lucas_martinati.G502Hub.desktop"
find "$STAGE/usr" -type d -exec chmod 0755 {} +

INSTALLED_KB="$(du -sk "$STAGE/usr" | cut -f1)"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: g502-hub
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_KB}
Depends: libc6, libgtk-4-1, libadwaita-1-0, libxkbcommon0
Recommends: curl, pulseaudio-utils | pipewire-pulse, gstreamer1.0-tools
Maintainer: Lucas Martinati <lucas-martinati@users.noreply.github.com>
Homepage: https://github.com/lucas-martinati/g502-hub
Description: Native Rust & GTK4 studio for the Logitech G502 HERO on Linux
 Configure onboard DPI stages, polling rate, primary and G-Shift buttons,
 Lightsync RGB (onboard and live effects), macros, profiles and automatic
 game/app rules for the wired Logitech G502 HERO mouse.
EOF

cat > "$STAGE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload-rules >/dev/null 2>&1 || true
    udevadm trigger --subsystem-match=hidraw >/dev/null 2>&1 || true
    udevadm trigger --subsystem-match=misc --sysname-match=uinput >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
exit 0
EOF
chmod 0755 "$STAGE/DEBIAN/postinst"

dpkg-deb --build --root-owner-group "$STAGE" "$OUT"
echo "Built $OUT"
