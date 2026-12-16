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
cargo build --locked --release -p photypeset -p photypeset-cli
install -Dm755 target/release/photypeset "$stage/usr/bin/photypeset"
install -Dm755 target/release/photypeset-cli "$stage/usr/bin/photypeset-cli"
strip "$stage/usr/bin/photypeset" "$stage/usr/bin/photypeset-cli"
install -Dm644 packaging/linux/ai.storyteller.photypeset.desktop "$stage/usr/share/applications/ai.storyteller.photypeset.desktop"
desktop-file-validate "$stage/usr/share/applications/ai.storyteller.photypeset.desktop"
install -Dm644 assets/brand/PHOTypeset-AppIcon.svg "$stage/usr/share/icons/hicolor/scalable/apps/ai.storyteller.photypeset.svg"
for file in LICENSE-MIT LICENSE-APACHE NOTICE ATTRIBUTION.md; do
  install -Dm644 "$file" "$stage/usr/share/doc/photypeset/$file"
done
python3 -I scripts/third-party-licenses.py "$stage/usr/share/doc/photypeset/THIRD-PARTY-LICENSES.txt"
# Compute ABI dependencies from the actual binaries instead of guessing library versions.
mkdir -p "$stage/debian" "$stage/DEBIAN"
printf 'Source: photypeset\nSection: editors\nPriority: optional\nMaintainer: PHO Typeset contributors <noreply@users.noreply.github.com>\n\nPackage: photypeset\nArchitecture: any\nDescription: Local-first LaTeX and Typst editor\n' > "$stage/debian/control"
deps=$(cd "$stage" && dpkg-shlibdeps -O -eusr/bin/photypeset -eusr/bin/photypeset-cli | sed -n 's/^shlibs:Depends=//p')
[ -n "$deps" ] || { echo 'Could not determine runtime dependencies' >&2; exit 1; }
cat > "$stage/DEBIAN/control" <<EOF
Package: photypeset
Version: $version
Architecture: $arch
Section: editors
Priority: optional
Maintainer: PHO Typeset contributors <noreply@users.noreply.github.com>
Homepage: https://github.com/NCQH/typesetcraft
Depends: $deps, curl, ca-certificates, libegl1, libgl1, libx11-6, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libwayland-client0
Recommends: xdg-desktop-portal
Installed-Size: $(du -sk "$stage/usr" | cut -f1)
Description: Local-first LaTeX and Typst editor
 Native desktop editor with PDF preview and a headless CLI.
 TeX and Typst are external tools, not bundled in this package.
 Use Help > Install compilers to install missing compilers on request.
EOF
rm -r "$stage/debian"
package="$out/photypeset_${version}_${arch}.deb"
dpkg-deb --root-owner-group --build "$stage" "$package"
(cd "$out" && sha256sum "$(basename "$package")" > "$(basename "$package").sha256")
printf '\nPackage: %s\n' "$package"
