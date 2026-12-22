#!/usr/bin/env bash
# A native ALPM archive, built from the same tested Debian baseline executable.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
VERSION="${1:?Version required}"
case "$(uname -m)" in
    x86_64) ARCH=x86_64 ;;
    aarch64) ARCH=aarch64 ;;
    *) exit 2 ;;
esac
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/usr/bin" "$WORK/usr/share/applications" \
    "$WORK/usr/share/icons/hicolor/scalable/apps" "$WORK/usr/share/licenses/kyot"
install -m755 target/release/kyot "$WORK/usr/bin/kyot"
install -m644 assets/kyot.desktop "$WORK/usr/share/applications/"
install -m644 assets/kyot.svg "$WORK/usr/share/icons/hicolor/scalable/apps/"
install -m644 LICENSE "$WORK/usr/share/licenses/kyot/"
SIZE="$(du -sb "$WORK" | cut -f1)"
cat > "$WORK/.PKGINFO" <<EOF
pkgname = kyot
pkgbase = kyot
xdata = pkgtype=pkg
pkgver = $VERSION-1
pkgdesc = GPU terminal with tabs, split panes and native inline images
url = https://github.com/kitsuioky/kyot
builddate = $(date +%s)
packager = kitsuioky
size = $SIZE
arch = $ARCH
license = MIT
depend = glibc>=2.41
depend = gcc-libs
depend = freetype2
depend = fontconfig
depend = libxkbcommon
depend = wayland
depend = libx11
depend = libxcursor
depend = libxi
depend = libxrandr
depend = libglvnd
depend = vulkan-icd-loader
optdepend = wl-clipboard: Wayland clipboard
optdepend = xclip: X11 clipboard
EOF
mkdir -p artifacts
(cd "$WORK" && bsdtar --format=mtree --options='!all,use-set,type,uid,gid,mode,time,size,sha256,link' --exclude .MTREE -cf - . | gzip -n > .MTREE)
bsdtar --zstd -cf "artifacts/kyot-$VERSION-1-$ARCH.pkg.tar.zst" -C "$WORK" .PKGINFO .MTREE usr
bsdtar -tf "artifacts/kyot-$VERSION-1-$ARCH.pkg.tar.zst" > /dev/null
