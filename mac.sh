#!/bin/bash
# Shobdo for Mac, on a Mac. Usage: ./mac.sh test | build | try
# "build" makes target/mac/Shobdo.pkg. "try" installs it and types with it: only for GitHub's Macs.
set -euo pipefail
cd "$(dirname "$0")"
id=io.github.mhf08.inputmethod.Shobdo
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=target/mac
app="$out/root/Shobdo.app"
window="$app/Contents/Helpers/Shobdo.app"
installed="/Library/Input Methods/Shobdo.app"

build() {
    export MACOSX_DEPLOYMENT_TARGET=12.0
    # Files for other people must not name folders of the Mac they were built on.
    export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$PWD=shobdo"
    cargo build --locked --release -p mac ${TELL:+--features tell} --target aarch64-apple-darwin --target x86_64-apple-darwin
    rm -rf "$out"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$window/Contents/MacOS" "$window/Contents/Resources" "$out/scripts"
    lipo -create -output "$app/Contents/MacOS/Shobdo" target/{aarch64,x86_64}-apple-darwin/release/shobdo-mac
    lipo -create -output "$window/Contents/MacOS/ShobdoWindow" target/{aarch64,x86_64}-apple-darwin/release/shobdo-window
    sed "s/VERSION/$version/" crates/mac/package/Info.plist > "$app/Contents/Info.plist"
    sed "s/VERSION/$version/" crates/mac/package/Window.plist > "$window/Contents/Info.plist"
    plutil -lint "$app/Contents/Info.plist" "$window/Contents/Info.plist"
    sips -s format png assets/shobdo.ico --out "$out/logo.png" >/dev/null
    sips -z 256 256 -s format icns "$out/logo.png" --out "$app/Contents/Resources/Shobdo.icns" >/dev/null
    sips -z 32 32 -s dpiWidth 144 -s dpiHeight 144 -s format tiff "$out/logo.png" --out "$app/Contents/Resources/Menu.tiff" >/dev/null
    cp "$app/Contents/Resources/Shobdo.icns" "$window/Contents/Resources/"
    cp LICENSE "$app/Contents/Resources/"
    cat LICENSE crates/mac/package/THIRD-PARTY-NOTICES.txt > "$window/Contents/Resources/Licences.txt"
    # A signature without a certificate. Apple's newer chips run nothing that has none.
    codesign --force --sign - "$window"
    codesign --force --sign - --identifier "$id" "$app"
    codesign --verify --strict --deep --verbose=2 "$app"
    install -m 755 crates/mac/package/scripts/postinstall "$out/scripts/"
    pkgbuild --analyze --root "$out/root" "$out/parts.plist"
    # Otherwise the installer could "update" some other copy of Shobdo.app instead.
    plutil -replace 0.BundleIsRelocatable -bool NO "$out/parts.plist"
    pkgbuild --root "$out/root" --component-plist "$out/parts.plist" --scripts "$out/scripts" \
        --identifier "$id" --version "$version" --install-location "/Library/Input Methods" "$out/part.pkg"
    productbuild --distribution crates/mac/package/distribution.xml --package-path "$out" "$out/Shobdo.pkg"
    rm "$out/part.pkg"
    ls -l "$out/Shobdo.pkg" "$app/Contents/MacOS/Shobdo" "$window/Contents/MacOS/ShobdoWindow"
    shasum -a 256 "$out/Shobdo.pkg"
}

case "${1:-test}" in
    test) cargo test --locked -p engine -p session -p settings -p mac ;;
    build) build ;;
    try) cargo build --locked -p mac --examples && exec bash crates/mac/package/try.sh "$out/Shobdo.pkg" "$installed" ;;
    *) echo "Usage: ./mac.sh test | build | try" >&2; exit 2 ;;
esac
