#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TOP="${1:?RPM build directory required}"
VERSION="${2:?Version required}"
[[ "$TOP" == /* && "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 2
mkdir -p "$TOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
STAGE="$TOP/SOURCES/root"
mkdir -p "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
    "$STAGE/usr/share/icons/hicolor/scalable/apps" "$STAGE/usr/share/doc/kyot" \
    "$STAGE/usr/share/licenses/kyot"
install -m755 "$ROOT/target/release/kyot" "$STAGE/usr/bin/kyot"
install -m644 "$ROOT/assets/kyot.desktop" "$STAGE/usr/share/applications/"
install -m644 "$ROOT/assets/kyot.svg" "$STAGE/usr/share/icons/hicolor/scalable/apps/"
install -m644 "$ROOT/LICENSE" "$STAGE/usr/share/licenses/kyot/"
cp "$ROOT"/{README.md,REFERENCE.md,THEMES.md,CONTRIBUTING.md,CHANGELOG.md} "$STAGE/usr/share/doc/kyot/"
cp -R "$ROOT/docs" "$ROOT/themes" "$ROOT/assets" "$STAGE/usr/share/doc/kyot/"
cat > "$TOP/SPECS/kyot.spec" <<EOF
Name: kyot
Version: $VERSION
Release: 1%{?dist}
Summary: GPU terminal with independent tabs and images
License: MIT
URL: https://github.com/kitsuioky/kyot
Requires: libxkbcommon
Requires: wayland-libs-client
Requires: mesa-libEGL
Requires: mesa-libGL
Requires: vulkan-loader
Requires: fontconfig
Requires: dejavu-sans-mono-fonts
Requires: libX11
Requires: libXcursor
Requires: libXi
Requires: libXrandr

%description
Kyot is a Linux Wayland/X11 GPU terminal with independent shell tabs,
split panes, live themes and native KGP inline images.

%prep
%build
%install
mkdir -p %{buildroot}
cp -a %{_sourcedir}/root/. %{buildroot}/

%files
/usr/bin/kyot
/usr/share/applications/kyot.desktop
/usr/share/icons/hicolor/scalable/apps/kyot.svg
%doc /usr/share/doc/kyot
%license /usr/share/licenses/kyot
EOF
# Preserve the already stripped Rust binary; let RPM discover ELF dependencies.
rpmbuild -bb --define "_topdir $TOP" --define 'debug_package %{nil}' "$TOP/SPECS/kyot.spec"
