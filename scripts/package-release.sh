#!/bin/sh
# Assemble one release archive for the Unix builds.
#
# usage: scripts/package-release.sh BINARY PLATFORM TAG
#   BINARY    path to the yourmeow executable
#   PLATFORM  linux-x86_64, linux-aarch64 or macos-universal
#   TAG       release tag, for example v3.1.0
set -eu

if [ "$#" -ne 3 ]; then
    echo "usage: $0 BINARY PLATFORM TAG" >&2
    exit 2
fi

bin=$1
platform=$2
tag=$3

name="yourmeow-${tag}-${platform}"
dir="dist/${name}"

rm -rf "$dir"
mkdir -p "$dir"

cp "$bin" "$dir/yourmeow"
chmod 0755 "$dir/yourmeow"

# keep old scripts working: the command was called meow upstream
ln -s yourmeow "$dir/meow"

cp LICENSE README.md "$dir/"

tar -C dist -czf "dist/${name}.tar.gz" "$name"
echo "dist/${name}.tar.gz"
