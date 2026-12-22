#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
for tool in cargo dpkg-deb dpkg-shlibdeps dpkg-architecture python3 sha256sum; do
    command -v "$tool" >/dev/null || { echo "Falta a ferramenta: $tool" >&2; exit 1; }
done

cargo build --release --locked
VERSION="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "kyot"))')"
# Public v1 follows internal 3.x development versions. Keep this epoch for all
# future packages so apt upgrades remain monotonic without forced downgrades.
DEB_VERSION="1:$VERSION"
ARCH="$(dpkg-architecture -qDEB_HOST_ARCH)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
PKG="$WORK/package"
mkdir -p "$PKG/DEBIAN" "$PKG/usr/bin" "$PKG/usr/share/applications" \
    "$PKG/usr/share/icons/hicolor/scalable/apps" "$PKG/usr/share/doc/kyot" "$WORK/debian" "$ROOT/dist"
install -m755 target/release/kyot "$PKG/usr/bin/kyot"
install -m644 assets/kyot.desktop "$PKG/usr/share/applications/kyot.desktop"
mkdir -p "$PKG/usr/share/xfce4/helpers"
install -m644 assets/xfce4-helper.desktop "$PKG/usr/share/xfce4/helpers/kyot.desktop"
install -m644 assets/kyot.svg "$PKG/usr/share/icons/hicolor/scalable/apps/kyot.svg"
install -m644 README.md "$PKG/usr/share/doc/kyot/README.md"
install -m644 LICENSE "$PKG/usr/share/doc/kyot/copyright"
install -m644 LICENSE "$PKG/usr/share/doc/kyot/LICENSE"
install -m644 CHANGELOG.md "$PKG/usr/share/doc/kyot/CHANGELOG.md"
install -m644 THEMES.md CONTRIBUTING.md "$PKG/usr/share/doc/kyot/"
install -m644 REFERENCE.md "$PKG/usr/share/doc/kyot/"
cp -R themes "$PKG/usr/share/doc/kyot/"
mkdir -p "$PKG/usr/share/doc/kyot/assets" "$PKG/usr/share/doc/kyot/docs/branding"
install -m644 assets/kyot.svg "$PKG/usr/share/doc/kyot/assets/kyot.svg"
install -m644 docs/BRANDING.md docs/RELEASE-v1.0.0.md docs/WAYLAND.md docs/CI.md docs/PLATFORMS.md "$PKG/usr/share/doc/kyot/docs/"
install -m644 docs/branding/kyot-banner.svg "$PKG/usr/share/doc/kyot/docs/branding/"
mkdir -p "$PKG/usr/share/doc/kyot/docs/themes"
install -m644 docs/themes/*.png "$PKG/usr/share/doc/kyot/docs/themes/"

# Atualiza os caches de aplicativos/ícones sem exigir os pacotes correspondentes.
cat > "$PKG/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t /usr/share/icons/hicolor || true
fi
exit 0
EOF
cat > "$PKG/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t /usr/share/icons/hicolor || true
fi
exit 0
EOF
chmod 755 "$PKG/DEBIAN/postinst" "$PKG/DEBIAN/postrm"

# Bibliotecas ELF são detectadas; as carregadas por dlopen precisam ser explícitas.
printf 'Source: kyot\n\nPackage: kyot\nArchitecture: any\n' > "$WORK/debian/control"
DEPS="$(cd "$WORK" && dpkg-shlibdeps -O -e"$PKG/usr/bin/kyot" | sed -n 's/^shlibs:Depends=//p')"
test -n "$DEPS"
SIZE="$(du -sk "$PKG/usr" | cut -f1)"
cat > "$PKG/DEBIAN/control" <<EOF
Package: kyot
Version: $DEB_VERSION
Section: utils
Priority: optional
Architecture: $ARCH
Maintainer: kitsuioky <kitsuioky@users.noreply.github.com>
Installed-Size: $SIZE
Depends: $DEPS, fontconfig, fonts-dejavu-core, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libwayland-egl1, libegl1, libgl1, libvulkan1, libx11-6, libxcursor1, libxi6, libxrandr2
Recommends: mesa-vulkan-drivers, wl-clipboard, xclip
Description: GPU terminal with tabs, split panes and native images
 Kyot brings a visual edge to the Linux command line. Built in Rust,
 it uses Wayland or X11 with independent shell tabs, split panes, live themes,
 transparency and compositor-supported blur. KGP 1.3 draws real inline
 images alongside terminal text.
EOF
OUTPUT="$ROOT/dist/kyot_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group --build "$PKG" "$OUTPUT"
(
    cd "$ROOT/dist"
    sha256sum "$(basename "$OUTPUT")" > "$(basename "$OUTPUT").sha256"
)
printf '\nPacote gerado: %s\n' "$OUTPUT"
printf 'Versao Debian: %s\nChecksum: %s.sha256\n' "$DEB_VERSION" "$OUTPUT"
