#!/usr/bin/env bash
# Downloads the prebuilt Windows libmpv on Linux, to cross-build the Windows
# installer (`pnpm desktop:build:nsis:crossplatform`). Same result as
# scripts/setup-libmpv.ps1, which is used on Windows (ADR-012).
# Needs gh (logged in) or curl, and 7z (Ubuntu: `sudo apt install p7zip-full`).
# Run from anywhere:  scripts/setup-libmpv.sh
set -euo pipefail

# Keep in sync with scripts/setup-libmpv.ps1.
version="20261115-git-3d73d07e6c"
file="mpv-dev-x86_64-$version.7z"
mirror_repo="salokino-app/Salokino"
mirror_tag="deps-libmpv-20261115"
upstream_url="https://github.com/zhongfly/mpv-winbuild/releases/download/2026-11-15-3d73d07e6c/$file"
sha256="70eaceeb9164d1faf127a313e67125077ada8682a61b174be12954a5cece4045"

root="$(cd "$(dirname "$0")/.." && pwd)"
dest="$root/apps/desktop/src-tauri/lib/windows"

if [[ "$(cat "$dest/VERSION" 2>/dev/null)" == "$version" ]]; then
    echo "libmpv $version is already set up in $dest"
    exit 0
fi

command -v 7z >/dev/null || { echo "7z is missing (Ubuntu: sudo apt install p7zip-full)" >&2; exit 1; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading libmpv $version..."
if ! { command -v gh >/dev/null && gh release download "$mirror_tag" --repo "$mirror_repo" --pattern "$file" --dir "$tmp"; }; then
    echo "Mirror unavailable (is gh installed and logged in?), trying $upstream_url"
    curl -fL -o "$tmp/$file" "$upstream_url"
fi

echo "$sha256  $tmp/$file" | sha256sum -c --quiet - \
    || { echo "Checksum mismatch for $file" >&2; exit 1; }

rm -rf "$dest"
mkdir -p "$dest"
7z x -y -bso0 -o"$dest" "$tmp/$file"
mv "$dest/libmpv.dll.a" "$dest/mpv.lib"
echo "$version" > "$dest/VERSION"
echo "libmpv $version set up in $dest"
