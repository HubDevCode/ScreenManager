#!/bin/sh
# Builds build/appimage/ScreenManager-<version>-x86_64.AppImage and SHA256SUMS.
# Needs cargo and curl. The tools are downloaded once and checked.
set -eu

cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
out=build/appimage
tools=build/tools
appdir=$out/ScreenManager.AppDir

fetch() { # url sha256 file
    [ -f "$3" ] || curl -fsSL --retry 3 -o "$3" "$1"
    echo "$2  $3" | sha256sum -c - >&2
}

mkdir -p "$tools"
fetch https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 "$tools/appimagetool"
fetch https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d "$tools/runtime"
chmod +x "$tools/appimagetool"

cargo build --release --locked

rm -rf "$out"
# The Wayland, EGL and xkbcommon libraries are not bundled: they are loaded from
# the system, where they match the graphics driver and the running compositor.
install -Dm755 target/release/screen-manager "$appdir/usr/bin/screen-manager"
install -Dm644 assets/screen-manager.desktop "$appdir/usr/share/applications/screen-manager.desktop"
install -Dm644 assets/screen-manager.svg "$appdir/usr/share/icons/hicolor/scalable/apps/screen-manager.svg"
ln -s usr/bin/screen-manager "$appdir/AppRun"
ln -s usr/share/applications/screen-manager.desktop "$appdir/screen-manager.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/screen-manager.svg "$appdir/screen-manager.svg"
ln -s screen-manager.svg "$appdir/.DirIcon"

name=ScreenManager-$version-x86_64.AppImage
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tools/appimagetool" --no-appstream \
    --runtime-file "$tools/runtime" "$appdir" "$out/$name"
(cd "$out" && sha256sum "$name" >SHA256SUMS)
