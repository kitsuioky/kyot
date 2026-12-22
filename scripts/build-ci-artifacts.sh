#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
DISTRO="${1:?usage: build-ci-artifacts.sh DISTRO deb|rpm}"
PACKAGE="${2:?usage: build-ci-artifacts.sh DISTRO deb|rpm}"
[[ "$DISTRO" =~ ^[a-z0-9][a-z0-9.-]*$ ]] || { echo "Invalid distro label" >&2; exit 2; }
[[ "$PACKAGE" == deb || "$PACKAGE" == rpm ]] || { echo "Invalid package format" >&2; exit 2; }
cargo build --release --locked
VERSION="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys;print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="kyot"))')"
case "$(uname -m)" in
    x86_64) ARCH=amd64 ;;
    aarch64|arm64) ARCH=arm64 ;;
    *) echo "Unsupported CI architecture: $(uname -m)" >&2; exit 2 ;;
esac
mkdir -p artifacts
NAME="kyot_${VERSION}_${DISTRO}_${ARCH}"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
if [[ "$PACKAGE" == deb ]]; then
    bash scripts/build-deb.sh
    install -m644 "dist/kyot_${VERSION}_${ARCH}.deb" "artifacts/$NAME.deb"
    bash scripts/build-arch.sh "$VERSION"
fi
if [[ "$PACKAGE" == rpm ]]; then
    bash scripts/build-rpm.sh "$WORK/rpm" "$VERSION"
    RPM="$(find "$WORK/rpm/RPMS" -name '*.rpm' -type f)"
    [[ -n "$RPM" && "$RPM" != *$'\n'* ]] || { echo "Expected one RPM" >&2; exit 1; }
    install -m644 "$RPM" "artifacts/$NAME.rpm"
fi
(
    cd artifacts
    for file in "$NAME".*; do
        [[ "$file" == *.sha256 ]] && continue
        sha256sum "$file" > "$file.sha256"
    done
)
