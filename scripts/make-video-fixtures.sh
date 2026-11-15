#!/usr/bin/env bash
# Generates short, legal test videos (synthetic test pattern and tone) for playback work.
# Usage: scripts/make-video-fixtures.sh [output-dir]
set -euo pipefail

out="${1:-apps/desktop/fixtures}"
mkdir -p "$out"

src=(-f lavfi -i "testsrc2=size=1280x720:rate=30:duration=10" -f lavfi -i "sine=frequency=440:duration=10")

ffmpeg -y -loglevel error "${src[@]}" -c:v libx264 -pix_fmt yuv420p -c:a aac "$out/sample-h264.mp4"
ffmpeg -y -loglevel error "${src[@]}" -c:v libx265 -x265-params log-level=error -pix_fmt yuv420p -c:a libopus "$out/sample-h265.mkv"
ffmpeg -y -loglevel error "${src[@]}" -c:v libvpx-vp9 -b:v 1M -c:a libopus "$out/sample-vp9.webm"

echo "Fixtures written to $out"
