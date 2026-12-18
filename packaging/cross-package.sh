#!/usr/bin/env bash
# Run from the project root after the locked Tauri GNU x64 build.
set -euo pipefail
target=src-tauri/target/x86_64-pc-windows-gnu/release
out=$(realpath -m "$2")
mkdir -p "$out"
stage=$(mktemp -d)
trap 'rm -f "$stage"/*; rmdir "$stage"' EXIT
cp "$target"/{DiskShelf.exe,WebView2Loader.dll} src-tauri/icons/icon.ico THIRD_PARTY_LICENSES.txt packaging/{setup.nsi,preview.wxs} "$stage/"
cp LICENSE "$stage/LICENSE.txt"
cp "$1" "$stage/MicrosoftEdgeWebview2Setup.exe"
cd "$stage"
makensis -INPUTCHARSET UTF8 setup.nsi
wixl -a x64 -o DiskShelf-0.1.0-preview-x64.msi preview.wxs
cp DiskShelf-*-x64* "$out/"
