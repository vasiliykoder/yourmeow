#!/bin/sh
# Install a prebuilt yourmeow release.
#
#   curl -fsSL https://raw.githubusercontent.com/vasiliykoder/yourmeow/main/install.sh | sh
#   curl -fsSL .../install.sh | sh -s -- v3.0.4
#   PREFIX=/usr/local sh install.sh
#
# there is also a self-contained .AppImage on the releases page, and
# `yourmeow update` refreshes an installed copy. On Windows use the zip. macOS
# has no prebuilt archive yet; build it with `cargo build --locked --release`.
set -eu

repo="vasiliykoder/yourmeow"
prefix="${PREFIX:-$HOME/.local}"
tag="${1:-latest}"

case "$(uname -s):$(uname -m)" in
    Linux:x86_64 | Linux:amd64) platform="linux-x86_64" ;;
    Linux:aarch64 | Linux:arm64) platform="linux-aarch64" ;;
    Darwin:*)
        echo "yourmeow: no prebuilt macOS binary yet, build it from source:" >&2
        echo "  cargo build --locked --release" >&2
        exit 1
        ;;
    *)
        echo "yourmeow: no prebuilt binary for $(uname -s) $(uname -m)" >&2
        echo "see https://github.com/${repo}/releases" >&2
        exit 1
        ;;
esac

if [ "$tag" = "latest" ]; then
    tag=$(curl -fsSL "https://api.github.com/repos/${repo}/releases/latest" \
        | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
        | head -n 1)
    if [ -z "$tag" ]; then
        echo "yourmeow: could not find the latest release" >&2
        exit 1
    fi
fi

asset="yourmeow-${tag}-${platform}.tar.gz"
base="https://github.com/${repo}/releases/download/${tag}"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

echo "yourmeow: downloading ${asset}"
curl -fL --retry 3 --retry-delay 2 -o "$tmp/$asset" "${base}/${asset}"

if curl -fsSL -o "$tmp/SHA256SUMS" "${base}/SHA256SUMS"; then
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "$tmp" && grep "  ${asset}\$" SHA256SUMS | sha256sum -c -)
    elif command -v shasum >/dev/null 2>&1; then
        (cd "$tmp" && grep "  ${asset}\$" SHA256SUMS | shasum -a 256 -c -)
    fi
fi

tar -xzf "$tmp/$asset" -C "$tmp"

mkdir -p "$prefix/bin"
install -m 0755 "$tmp/yourmeow-${tag}-${platform}/yourmeow" "$prefix/bin/yourmeow"
ln -sf yourmeow "$prefix/bin/meow"

echo "yourmeow: installed $prefix/bin/yourmeow"
case ":$PATH:" in
    *":$prefix/bin:"*) ;;
    *) echo "yourmeow: add $prefix/bin to PATH to run it as yourmeow" ;;
esac
