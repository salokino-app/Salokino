#!/usr/bin/env bash
# Installs the demo library (videos only) into a folder that Salokino can scan.
#
# Usage: scripts/demo-setup.sh [--offline] [--manifest FILE] [target-dir]
#
#   target-dir   where the videos go (default: salokino-demo in the user's
#                videos folder, e.g. ~/Videos or ~/Vidéos)
#   --offline    no download: generate small synthetic videos with ffmpeg under
#                the same names (films/..., series/Caminandes/...), so the demo
#                works without the 2 GB download
#   --manifest   use another manifest than scripts/demo-library/manifest.json
#   --no-tests   do not generate the test files in tests/ (see below)
#
# Reads scripts/demo-library/manifest.json (see its README.md) and installs the
# films and series episodes only: music and podcasts are skipped for now. Each
# download is checked (byte count and SHA-256) before it is installed, a file
# already installed with the right hash is kept, and nothing else in the target
# folder is ever deleted. Failures are listed at the end (exit status 1).
# Items that need a recipe (the Deadline mkv) run it when ffmpeg is installed
# and are reported as skipped otherwise. The credits of the installed items go
# to ATTRIBUTION.md in the target folder.
#
# With ffmpeg, it also generates test files in tests/ (synthetic, a few seconds):
#   tests/films/Night of the Living Dead (1968).mp4   a fake file with the name
#       of a public-domain film, so TMDB recognises it even without the real film
#   tests/formats/...   one file per container and codec (MP4 H.264, MKV H.265,
#       MKV AV1, WebM VP9, MOV, AVI MPEG-4, MPEG-TS, Ogg Theora, WMV, FLV)
#   tests/formats/Corrupted - truncated.mp4   cut in the middle, so it does not
#       play: the player must report the error and the app must not crash
# Existing test files are kept.
#
# This is only the demo helper: the full demo setup is issue #49.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
manifest="$here/demo-library/manifest.json"
videos="$(xdg-user-dir VIDEOS 2>/dev/null || true)"
[ -n "$videos" ] && [ "$videos" != "$HOME" ] || videos="$HOME/Videos"
target="$videos/salokino-demo"
offline=0
tests=1

usage() { sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'; }

while [ $# -gt 0 ]; do
  case "$1" in
    --offline) offline=1 ;;
    --no-tests) tests=0 ;;
    --manifest) manifest="${2:?--manifest needs a file}"; shift ;;
    -h | --help) usage; exit 0 ;;
    -*) echo "Unknown option: $1" >&2; exit 2 ;;
    *) target="$1" ;;
  esac
  shift
done

command -v python3 > /dev/null || { echo "python3 is required." >&2; exit 2; }
[ -f "$manifest" ] || { echo "Manifest not found: $manifest" >&2; exit 2; }
have_ffmpeg=0
command -v ffmpeg > /dev/null && have_ffmpeg=1

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$target"
target="$(cd "$target" && pwd)"
state="$target/.salokino-demo-state"
touch "$state"

US=$'\x1f'
failures=()
skipped=()
present_ids=()
installed=0
kept=0

# Python reads the manifest (isolated mode: no module is picked up from the
# current directory). Modes: "plan" prints one line (fields split by the 0x1f character) per video
# item and file; "credits" writes ATTRIBUTION.md for the given ids.
py() { python3 -I -c "$PY" "$@"; }
read -r -d '' PY << 'EOF' || true
import json, sys
mode, path = sys.argv[1], sys.argv[2]
items = json.load(open(path, encoding="utf-8"))["items"]
videos = [i for i in items if i["kind"] in ("film", "series-episode")]
def clean(v):
    return str(v if v is not None else "").replace("\x1f", " ").replace("\n", " ")
if mode == "plan":
    for i in videos:
        recipe = i.get("setup", {})
        print("\x1f".join(["ITEM", i["id"], i["installPath"], clean(i["title"]),
                         recipe.get("recipe", ""), recipe.get("subtitlePath", "")]))
        for f in i["files"]:
            alt = f.get("alternate", {})
            print("\x1f".join(["FILE", f["url"], str(f["bytes"]), f["sha256"],
                             f.get("archiveMember", ""), alt.get("url", ""),
                             str(alt.get("bytes", "")), alt.get("sha256", ""),
                             alt.get("archiveMember", ""), f.get("role", "")]))
elif mode == "credits":
    out, ids = sys.argv[3], set(sys.argv[4:])
    lines = ["# Attribution", "",
             "Videos installed by `scripts/demo-setup.sh`. Keep the end credits of the films.", ""]
    for i in videos:
        if i["id"] not in ids:
            continue
        lic = i["licence"]
        lines += [f"## {i['title']}", "", f"- File: `{i['installPath']}`",
                  f"- Creator: {i['creator']}", f"- Source: {i['sourceUrl']}",
                  f"- Licence: [{lic['id']}]({lic['url']}), evidence: {lic['evidenceUrl']}",
                  f"- Credit: {i['attribution']}"]
        for f in i["files"]:
            if "attribution" in f and f.get("role"):
                fl = f["licence"]
                lines.append(f"- Component ({f['role']}): {f['attribution']} "
                             f"Source: {f['sourceUrl']}. Licence: {fl['id']}.")
        lines.append("")
    open(out, "w", encoding="utf-8").write("\n".join(lines))
elif mode == "extract":
    import zipfile
    archive, member, dest = sys.argv[3:6]
    with zipfile.ZipFile(archive) as z, z.open(member) as src, open(dest, "wb") as dst:
        while chunk := src.read(1 << 20):
            dst.write(chunk)
EOF

sha() { sha256sum "$1" | cut -d' ' -f1; }
size() { stat -c %s "$1"; }

# download URL BYTES SHA256 DEST: verified copy of a file.
download() {
  local url="$1" bytes="$2" want="$3" dest="$4"
  curl -fsSL --retry 2 --connect-timeout 20 -o "$dest" "$url" || { echo "download failed: $url" >&2; return 1; }
  [ "$(size "$dest")" = "$bytes" ] || { echo "wrong size (got $(size "$dest"), want $bytes): $url" >&2; return 1; }
  [ "$(sha "$dest")" = "$want" ] || { echo "wrong SHA-256: $url" >&2; return 1; }
}

# recorded_hash REL: the hash of REL stored when the script installed it.
recorded_hash() { awk -v f="$1" -F'\t' '$2 == f { h = $1 } END { print h }' "$state"; }
record_hash() {
  { grep -v -F -- "$(printf '\t%s' "$2")" "$state" || true; printf '%s\t%s\n' "$1" "$2"; } > "$state.tmp"
  mv "$state.tmp" "$state"
}

# is_installed REL [SHA256]: the file is there with the expected content.
is_installed() {
  local rel="$1" want="${2:-}" have
  [ -f "$target/$rel" ] || return 1
  have="$(sha "$target/$rel")"
  [ -z "$want" ] || [ "$have" = "$want" ] || return 1
  [ -n "$want" ] || [ "$(recorded_hash "$rel")" = "$have" ]
}

place() { # place SRC REL
  mkdir -p "$(dirname "$target/$2")"
  mv "$1" "$target/$2"
  record_hash "$(sha "$target/$2")" "$2"
}

# fetch_video RELPATH URL BYTES SHA MEMBER ALT_URL ALT_BYTES ALT_SHA ALT_MEMBER
fetch_video() {
  local rel="$1" url="$2" bytes="$3" hash="$4" member="$5"
  local alt_url="$6" alt_bytes="$7" alt_hash="$8" alt_member="$9"
  local file="$work/download" out="$work/video"
  rm -f "$file" "$out"
  if download "$url" "$bytes" "$hash" "$file"; then
    if [ -n "$member" ]; then
      py extract "$manifest" "$file" "$member" "$out" || return 1
    else
      mv "$file" "$out"
    fi
  elif [ -n "$alt_url" ]; then
    echo "  trying the alternate download" >&2
    rm -f "$file"
    download "$alt_url" "$alt_bytes" "$alt_hash" "$file" || return 1
    py extract "$manifest" "$file" "$alt_member" "$out" || return 1
    # The extracted file is the primary one: check it against its record.
    [ "$(size "$out")" = "$bytes" ] && [ "$(sha "$out")" = "$hash" ] \
      || { echo "the extracted file does not match the primary record" >&2; return 1; }
  else
    return 1
  fi
  place "$out" "$rel"
}

# deadline_recipe REL SUBTITLE_REL: the documented ffmpeg recipe (README.md).
deadline_recipe() {
  local rel="$1" sub="$2" dir="$work/deadline" role url bytes hash
  mkdir -p "$dir"
  for role in original-picture-and-audio described-audio english-subtitles spanish-subtitles italian-subtitles; do
    local found="" line r
    for line in "${deadline_files[@]}"; do
      IFS=$US read -r _ url bytes hash _ _ _ _ _ r <<< "$line"
      if [ "$r" = "$role" ]; then
        download "$url" "$bytes" "$hash" "$dir/$(basename "$url")" || return 1
        found=1
      fi
    done
    [ -n "$found" ] || { echo "missing $role in the manifest" >&2; return 1; }
  done
  (
    cd "$dir"
    ffmpeg -y -loglevel error -i deadline.mp4 -i deadline_desc.mp4 \
      -i deadline_captions_en.vtt -i deadline_captions_es.vtt \
      -map 0:v:0 -map 0:a:0 -map 1:a:0 -map 2:s:0 -map 3:s:0 -map_metadata -1 \
      -c:v copy -c:a copy -c:s srt \
      -metadata:s:a:0 language=eng -metadata:s:a:0 title=English -disposition:a:0 default \
      -metadata:s:a:1 language=eng -metadata:s:a:1 "title=English audio description" \
      -disposition:a:1 visual_impaired \
      -metadata:s:s:0 language=eng -metadata:s:s:1 language=spa -disposition:s 0 \
      video-final-v2.mkv
    ffmpeg -y -loglevel error -i deadline_captions_it.vtt video-final-v2.srt
  ) || return 1
  place "$dir/video-final-v2.mkv" "$rel"
  place "$dir/video-final-v2.srt" "$sub"
}

# synthetic REL SECONDS FREQUENCY: a short test video with a tone.
synthetic() {
  local rel="$1" seconds="$2" freq="$3"
  local codecs=(-c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac)
  # WebM only holds VP8/VP9/AV1 video and Vorbis/Opus audio.
  case "$rel" in *.webm) codecs=(-c:v libvpx-vp9 -deadline realtime -cpu-used 8 -b:v 500k -c:a libopus) ;; esac
  mkdir -p "$(dirname "$target/$rel")"
  ffmpeg -y -loglevel error -f lavfi -i "testsrc2=size=640x360:rate=24:duration=$seconds" \
    -f lavfi -i "sine=frequency=$freq:duration=$seconds" \
    "${codecs[@]}" -shortest "$work/synthetic.${rel##*.}" \
    && place "$work/synthetic.${rel##*.}" "$rel"
}

synthetic_deadline() { # REL SUBTITLE_REL
  local d="$work/syn-deadline"
  mkdir -p "$d"
  printf '1\n00:00:01,000 --> 00:00:05,000\nEnglish subtitle\n\n' > "$d/en.srt"
  printf '1\n00:00:01,000 --> 00:00:05,000\nSubtitulo en espanol\n\n' > "$d/es.srt"
  printf '1\n00:00:01,000 --> 00:00:05,000\nSottotitolo italiano\n\n' > "$d/it.srt"
  ffmpeg -y -loglevel error -f lavfi -i "testsrc2=size=640x360:rate=24:duration=30" \
    -f lavfi -i "sine=frequency=440:duration=30" -f lavfi -i "sine=frequency=880:duration=30" \
    -i "$d/en.srt" -i "$d/es.srt" \
    -map 0:v -map 1:a -map 2:a -map 3:s -map 4:s \
    -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -c:s srt \
    -metadata:s:a:0 language=eng -metadata:s:a:0 title=English -disposition:a:0 default \
    -metadata:s:a:1 language=eng -metadata:s:a:1 "title=English audio description" \
    -disposition:a:1 visual_impaired \
    -metadata:s:s:0 language=eng -metadata:s:s:1 language=spa -disposition:s 0 \
    "$d/video-final-v2.mkv" || return 1
  place "$d/video-final-v2.mkv" "$1"
  place "$d/it.srt" "$2"
}

# test_file REL SECONDS VIDEO-AND-AUDIO-OPTIONS...: a synthetic test file, kept if present.
test_file() {
  local rel="tests/$1" seconds="$2"
  shift 2
  if [ -e "$target/$rel" ]; then kept=$((kept + 1)); return 0; fi
  echo "Generating $rel"
  mkdir -p "$(dirname "$target/$rel")"
  if ffmpeg -y -loglevel error -f lavfi -i "testsrc2=size=640x360:rate=24:duration=$seconds" \
    -f lavfi -i "sine=frequency=330:duration=$seconds" "$@" -shortest "$work/test.${rel##*.}"; then
    mv "$work/test.${rel##*.}" "$target/$rel"
    installed=$((installed + 1))
  else
    failures+=("$rel: ffmpeg failed")
  fi
}

generate_tests() {
  export SVT_LOG=1 # SVT-AV1 prints its banner whatever the ffmpeg log level
  local h264=(-c:v libx264 -preset ultrafast -pix_fmt yuv420p)
  test_file "films/Night of the Living Dead (1968).mp4" 20 "${h264[@]}" -c:a aac
  test_file "formats/Format test - MP4 H.264 AAC.mp4" 10 "${h264[@]}" -c:a aac
  test_file "formats/Format test - MKV H.265 Opus.mkv" 10 -c:v libx265 -preset ultrafast \
    -x265-params log-level=error -pix_fmt yuv420p -c:a libopus
  test_file "formats/Format test - MKV AV1 Opus.mkv" 10 -c:v libsvtav1 -preset 12 -pix_fmt yuv420p -c:a libopus
  test_file "formats/Format test - WebM VP9 Opus.webm" 10 -c:v libvpx-vp9 -deadline realtime -cpu-used 8 \
    -b:v 500k -c:a libopus
  test_file "formats/Format test - MOV H.264 AAC.mov" 10 "${h264[@]}" -c:a aac
  test_file "formats/Format test - AVI MPEG-4 MP3.avi" 10 -c:v mpeg4 -q:v 5 -c:a libmp3lame
  test_file "formats/Format test - TS MPEG-2 MP2.ts" 10 -c:v mpeg2video -q:v 5 -c:a mp2
  test_file "formats/Format test - OGV Theora Vorbis.ogv" 10 -c:v libtheora -q:v 6 -c:a libvorbis
  test_file "formats/Format test - WMV WMV2 WMA.wmv" 10 -c:v wmv2 -q:v 5 -c:a wmav2
  test_file "formats/Format test - FLV H.264 AAC.flv" 10 "${h264[@]}" -c:a aac
  # Cut a valid MP4 in half: its index (moov) is written at the end, so the
  # file cannot be played.
  local broken="formats/Corrupted - truncated.mp4"
  if [ -e "$target/tests/$broken" ]; then kept=$((kept + 1)); return 0; fi
  echo "Generating tests/$broken"
  if ffmpeg -y -loglevel error -f lavfi -i "testsrc2=size=640x360:rate=24:duration=10" \
    -f lavfi -i "sine=frequency=330:duration=10" "${h264[@]}" -c:a aac -shortest "$work/broken.mp4"; then
    head -c "$(($(size "$work/broken.mp4") / 2))" "$work/broken.mp4" > "$target/tests/$broken"
    installed=$((installed + 1))
  else
    failures+=("tests/$broken: ffmpeg failed")
  fi
}

# Install one item; the FILE lines of the item are in item_files.
install_item() {
  local id="$1" rel="$2" title="$3" recipe="$4" sub="$5" line
  local f url bytes hash member alt_url alt_bytes alt_hash alt_member

  if [ "$offline" = 1 ]; then
    if [ -n "$recipe" ]; then
      if is_installed "$rel" && is_installed "$sub"; then kept=$((kept + 1)); present_ids+=("$id"); return; fi
      echo "Generating $rel (synthetic)"
      synthetic_deadline "$rel" "$sub" && installed=$((installed + 1)) || failures+=("$title: ffmpeg failed")
      return
    fi
    if is_installed "$rel"; then kept=$((kept + 1)); return; fi
    local seconds=30 freq=$((300 + 40 * (installed + kept)))
    case "$rel" in series/*) seconds=20 ;; esac
    echo "Generating $rel (synthetic)"
    synthetic "$rel" "$seconds" "$freq" && installed=$((installed + 1)) || failures+=("$title: ffmpeg failed")
    return
  fi

  if [ -n "$recipe" ]; then
    if [ "$recipe" != "deadline-mkv" ]; then skipped+=("$title: unknown recipe $recipe"); return; fi
    if is_installed "$rel" && is_installed "$sub"; then
      echo "Already installed: $rel"; kept=$((kept + 1)); present_ids+=("$id"); return
    fi
    if [ "$have_ffmpeg" = 0 ]; then
      skipped+=("$title: needs ffmpeg for its recipe (install ffmpeg and run again)"); return
    fi
    echo "Building $rel with ffmpeg"
    deadline_files=("${item_files[@]}")
    if deadline_recipe "$rel" "$sub"; then installed=$((installed + 1)); present_ids+=("$id")
    else failures+=("$title"); fi
    return
  fi

  line="${item_files[0]}"
  IFS=$US read -r _ url bytes hash member alt_url alt_bytes alt_hash alt_member _ <<< "$line"
  # Without an archive the manifest hash is the one of the installed file.
  local expected=""
  [ -n "$member" ] || expected="$hash"
  if is_installed "$rel" "$expected"; then
    echo "Already installed: $rel"; kept=$((kept + 1)); present_ids+=("$id"); return
  fi
  echo "Downloading $rel"
  if fetch_video "$rel" "$url" "$bytes" "$hash" "$member" "$alt_url" "$alt_bytes" "$alt_hash" "$alt_member"; then
    installed=$((installed + 1)); present_ids+=("$id")
  else
    failures+=("$title")
  fi
}

flush_item() {
  [ -n "${cur_id:-}" ] || return 0
  install_item "$cur_id" "$cur_rel" "$cur_title" "$cur_recipe" "$cur_sub"
}

echo "Installing the demo videos into $target"
if [ "$offline" = 1 ] && [ "$have_ffmpeg" = 0 ]; then
  echo "--offline needs ffmpeg." >&2
  exit 2
fi

cur_id=""
item_files=()
deadline_files=()
while IFS= read -r line; do
  IFS=$US read -r tag a b c d e <<< "$line"
  case "$tag" in
    ITEM)
      flush_item
      cur_id="$a" cur_rel="$b" cur_title="$c" cur_recipe="$d" cur_sub="$e"
      item_files=()
      ;;
    FILE) item_files+=("$line") ;;
  esac
done < <(py plan "$manifest")
flush_item

if [ "$tests" = 1 ]; then
  if [ "$have_ffmpeg" = 1 ]; then
    generate_tests
  else
    skipped+=("test files in tests/: need ffmpeg")
  fi
fi

echo
echo "Installed: $installed, already there: $kept"
if [ "$offline" = 0 ] && [ "${#present_ids[@]}" -gt 0 ]; then
  py credits "$manifest" "$target/ATTRIBUTION.md" "${present_ids[@]}"
  echo "Credits written to $target/ATTRIBUTION.md"
elif [ "$offline" = 1 ] && [ ! -e "$target/ATTRIBUTION.md" ]; then
  printf '# Attribution\n\nThe videos here are synthetic test patterns generated by `scripts/demo-setup.sh --offline`.\nRun the script without `--offline` to install the real films with their credits.\n' > "$target/ATTRIBUTION.md"
fi

if [ "${#skipped[@]}" -gt 0 ]; then
  echo "Skipped:"
  printf '  - %s\n' "${skipped[@]}"
fi
if [ "${#failures[@]}" -gt 0 ]; then
  echo "Failed:" >&2
  printf '  - %s\n' "${failures[@]}" >&2
  exit 1
fi
