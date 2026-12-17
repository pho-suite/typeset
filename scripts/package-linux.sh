#!/bin/sh
# Build a native Debian/Ubuntu package; compilers remain optional external programs.
set -eu
cd "$(dirname "$0")/.."
[ "$(uname -s)" = Linux ] || { echo 'Linux is required' >&2; exit 1; }
for tool in cargo dpkg-deb dpkg-shlibdeps desktop-file-validate; do
  command -v "$tool" >/dev/null || { echo "Missing packaging tool: $tool" >&2; exit 1; }
done
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
[ -n "$version" ] || { echo 'Missing workspace version' >&2; exit 1; }
arch=$(dpkg --print-architecture)
out="$PWD/target/packages"
mkdir -p "$out"
stage=$(mktemp -d "$out/stage.XXXXXX")
trap 'rm -rf "$stage"' EXIT HUP INT TERM
chmod 755 "$stage"
cargo build --locked --release -p pho-typeset -p pho-typeset-cli
install -Dm755 target/release/pho-typeset "$stage/usr/bin/pho-typeset"
install -Dm755 target/release/pho-typeset-cli "$stage/usr/bin/pho-typeset-cli"
strip "$stage/usr/bin/pho-typeset" "$stage/usr/bin/pho-typeset-cli"
install -Dm644 packaging/linux/ai.storyteller.pho-typeset.desktop "$stage/usr/share/applications/ai.storyteller.pho-typeset.desktop"
desktop-file-validate "$stage/usr/share/applications/ai.storyteller.pho-typeset.desktop"
install -Dm644 assets/brand/PHOTypeset-AppIcon.svg "$stage/usr/share/icons/hicolor/scalable/apps/ai.storyteller.pho-typeset.svg"
for file in LICENSE-MIT LICENSE-APACHE NOTICE ATTRIBUTION.md; do
  install -Dm644 "$file" "$stage/usr/share/doc/pho-typeset/$file"
done
python3 -I scripts/third-party-licenses.py "$stage/usr/share/doc/pho-typeset/THIRD-PARTY-LICENSES.txt"
# Compute ABI dependencies from the actual binaries instead of guessing library versions.
mkdir -p "$stage/debian" "$stage/DEBIAN"
printf 'Source: pho-typeset\nSection: editors\nPriority: optional\nMaintainer: PHO Typeset contributors <noreply@users.noreply.github.com>\n\nPackage: pho-typeset\nArchitecture: any\nDescription: Local-first LaTeX and Typst editor\n' > "$stage/debian/control"
deps=$(cd "$stage" && dpkg-shlibdeps -O -eusr/bin/pho-typeset -eusr/bin/pho-typeset-cli | sed -n 's/^shlibs:Depends=//p')
[ -n "$deps" ] || { echo 'Could not determine runtime dependencies' >&2; exit 1; }
cat > "$stage/DEBIAN/control" <<EOF
Package: pho-typeset
Version: $version
Architecture: $arch
Section: editors
Priority: optional
Maintainer: PHO Typeset contributors <noreply@users.noreply.github.com>
Homepage: https://github.com/pho-suite/typeset
Depends: $deps, curl, ca-certificates, libegl1, libgl1, libx11-6, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libwayland-client0
Recommends: xdg-desktop-portal
Installed-Size: $(du -sk "$stage/usr" | cut -f1)
Description: Local-first LaTeX and Typst editor
 Native desktop editor with PDF preview and a headless CLI.
 TeX and Typst are external tools, not bundled in this package.
 Use Help > Install compilers to install missing compilers on request.
EOF
rm -r "$stage/debian"
package="$out/pho-typeset_${version}_${arch}.deb"
dpkg-deb --root-owner-group --build "$stage" "$package"
(cd "$out" && sha256sum "$(basename "$package")" > "$(basename "$package").sha256")
printf '\nPackage: %s\n' "$package"
