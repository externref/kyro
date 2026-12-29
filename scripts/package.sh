#!/bin/sh
# Puts the release binary and the library into an archive, which the install scripts can use:
#   cargo build --release && sh scripts/package.sh windows-x64
set -eu

name="kyro-$1"
cd "$(dirname "$0")/.."
rm -rf "dist/$name"
mkdir -p "dist/$name/licenses"
cp -r lib "dist/$name/lib"
cp LICENSE "dist/$name/licenses/kyro.txt"
cp src/stdlib/canvas/Go-Regular.txt "dist/$name/licenses/"

cd dist
case "$1" in
windows-*)
    cp ../target/release/kyro.exe "$name/"
    rm -f "$name.zip"
    # the tar of Windows can write zip files, unlike the one of Git Bash
    "$(cygpath "$SYSTEMROOT")/System32/tar.exe" -a -c -f "$name.zip" "$name"
    ;;
*)
    cp ../target/release/kyro "$name/"
    tar -czf "$name.tar.gz" "$name"
    ;;
esac
rm -rf "$name"
ls -l "$name".*
