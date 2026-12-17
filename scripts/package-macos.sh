#!/bin/sh
# Native, unsigned macOS preview; no compiler distribution is bundled.
set -eu
cd "$(dirname "$0")/.."
[ "$(uname -s)" = Darwin ] || { printf '%s\n' 'macOS is required' >&2; exit 1; }
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')
arch=$(uname -m)
out="$PWD/target/packages"
mkdir -p "$out"
stage=$(mktemp -d "$out/macos.XXXXXX")
trap 'rm -rf "$stage"' EXIT HUP INT TERM
cargo build --locked --release -p pho-typeset -p pho-typeset-cli
app="$stage/PHOTypeset.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources"
cp target/release/pho-typeset "$app/MacOS/"
cp target/release/pho-typeset-cli "$stage/"
cp LICENSE-MIT LICENSE-APACHE NOTICE ATTRIBUTION.md "$stage/"
python3 -I scripts/third-party-licenses.py "$stage/THIRD-PARTY-LICENSES.txt"
cat > "$app/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>pho-typeset</string>
<key>CFBundleIdentifier</key><string>ai.storyteller.pho-typeset</string>
<key>CFBundleName</key><string>PHO Typeset</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
plutil -lint "$app/Info.plist"
codesign --force --deep --sign - "$stage/PHOTypeset.app"
"$stage/pho-typeset-cli" version
"$stage/pho-typeset-cli" setup --help
cat > "$stage/README-macOS.txt" <<EOF
PHO Typeset macOS $arch preview
Copy PHOTypeset.app into Applications. This preview is ad-hoc signed, not Developer ID signed
or notarized; Gatekeeper may block launch. Only approve it if you trust this download.
The standalone CLI is pho-typeset-cli. No TeX or Typst is bundled.
The Sample shortcut writes an embedded per-user copy; the source checkout is not required.
Built on macOS $(sw_vers -productVersion); native $arch only, not a universal binary.
EOF
package="pho-typeset_${version}_macos_${arch}.zip"
(cd "$stage" && ditto -c -k --sequesterRsrc . "$out/$package")
(cd "$out" && shasum -a 256 "$package" > "$package.sha256")
printf 'Package: %s\n' "$out/$package"
