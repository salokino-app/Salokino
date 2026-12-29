#!/usr/bin/env bash
# Installs the demo library (scripts/demo-library/manifest.json) into a folder
# that Salokino can scan: films, series, music, lyrics and podcasts.
# demo-setup.ps1 is the PowerShell version: keep both in step.
#
# Usage: scripts/demo-setup.sh [--offline] [--verify] [--no-tests]
#                              [--manifest FILE] [target-dir]
#
#   target-dir   default: salokino-demo in the user's videos folder
#                (e.g. ~/Videos or ~/Vidéos)
#   --offline    no download: generate small synthetic media with ffmpeg under
#                the same names
#   --verify     change nothing: check the installed files and the media counts
#   --manifest   use another manifest
#   --no-tests   do not generate the test files in tests/
#
# Each download is checked (byte count and SHA-256) before it is installed, and
# a file already installed with the right content is kept. Nothing is deleted,
# and a file that this script did not write is never overwritten: it is reported
# as a conflict. The script ends with the media counts and the list of failures,
# with exit status 1 when anything is missing. Credits go to ATTRIBUTION.md.
#
# With ffmpeg, it also generates synthetic test files in tests/: a film name
# that TMDB recognises, one file per container and codec, a truncated file, and
# the malformed or ambiguous names of scripts/demo-library/odd-names.tsv.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
manifest="$here/demo-library/manifest.json"
videos="$(xdg-user-dir VIDEOS 2>/dev/null || true)"
[ -n "$videos" ] && [ "$videos" != "$HOME" ] || videos="$HOME/Videos"
target="$videos/salokino-demo"
offline=0
verify=0
tests=1

usage() { sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'; }

while [ $# -gt 0 ]; do
  case "$1" in
    --offline) offline=1 ;;
    --verify) verify=1 ;;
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

manifest_dir="$(cd "$(dirname "$manifest")" && pwd)"
if [ "$verify" = 1 ]; then
  [ -d "$target" ] || { echo "Folder not found: $target" >&2; exit 1; }
else
  mkdir -p "$target"
fi
target="$(cd "$target" && pwd)"
# One line per installed file: hash of the file, identity of its source, path.
state="$target/.salokino-demo-state"
work=""
if [ "$verify" = 0 ]; then
  touch "$state"
  # Inside the target, so that moving a finished file into place is atomic.
  work="$(mktemp -d "$target/.salokino-demo-tmp.XXXXXX")"
  trap 'rm -rf "$work"' EXIT
  trap 'echo "Interrupted. Run the script again to finish." >&2; exit 130' INT TERM
fi

US=$'\x1f'
failures=()
present_ids=()
declare -A total=() present=()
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
def clean(v):
    return str(v if v is not None else "").replace("\x1f", " ").replace("\n", " ")
if mode == "plan":
    for i in items:
        recipe = i.get("setup", {})
        print("\x1f".join(["ITEM", i["id"], i["installPath"], clean(i["title"]), i["kind"],
                         recipe.get("recipe", ""), recipe.get("subtitlePath", "")]))
        for f in i["files"]:
            if "repoPath" in f:
                print("\x1f".join(["COPY", f["repoPath"], f["installPath"]]))
                continue
            alt = f.get("alternate", {})
            print("\x1f".join(["FILE", f["url"], str(f["bytes"]), f["sha256"],
                             f.get("archiveMember", ""), alt.get("url", ""),
                             str(alt.get("bytes", "")), alt.get("sha256", ""),
                             alt.get("archiveMember", ""), f.get("role", "")]))
elif mode == "credits":
    out, ids = sys.argv[3], set(sys.argv[4:])
    lines = ["# Attribution", "",
             "Media installed by the demo setup script. Keep the end credits of the films.", ""]
    for i in items:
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

# download URL BYTES SHA256 DEST: verified copy of a file. Sets "reason" on failure.
download() {
  local url="$1" bytes="$2" want="$3" dest="$4" status=0 got=0
  curl -fsSL --retry 2 --connect-timeout 20 --speed-limit 1 --speed-time 60 -o "$dest" "$url" || status=$?
  [ ! -f "$dest" ] || got="$(size "$dest")"
  if [ "$status" != 0 ] && [ "$got" != 0 ]; then
    reason="partial download, got $got of $bytes bytes (curl status $status): $url"
  elif [ "$status" != 0 ]; then
    reason="download failed (curl status $status): $url"
  elif [ "$got" != "$bytes" ]; then
    reason="wrong size, got $got of $bytes bytes: $url"
  elif [ "$(sha "$dest")" != "$want" ]; then
    reason="wrong SHA-256: $url"
  else
    return 0
  fi
  echo "  $reason" >&2
  return 1
}

# recorded REL: "hash source" stored when the script installed REL.
recorded() { awk -F'\t' -v f="$1" '$3 == f { r = $1 " " $2 } END { print r }' "$state" 2> /dev/null || true; }

# is_installed REL SHA256 SOURCE: the file has the manifest content (SHA256, when
# known) or is unchanged since this script made it from the same source.
is_installed() {
  local rel="$1" want="$2" source="$3" have
  [ -f "$target/$rel" ] || return 1
  have="$(sha "$target/$rel")"
  [ "$have" = "$want" ] || [ "$(recorded "$rel")" = "$have $source" ]
}

# writable REL: nothing is there, or what is there is this script's own file.
writable() {
  local path="$target/$1" own
  [ -e "$path" ] || [ -L "$path" ] || return 0
  [ -f "$path" ] && [ ! -L "$path" ] || return 1
  own="$(recorded "$1")"
  [ -n "$own" ] && [ "${own%% *}" = "$(sha "$path")" ]
}

conflict() {
  reason="$1 already exists and was not written by this script; move it away and run again"
  echo "  $reason" >&2
}

place() { # place SRC REL SOURCE
  writable "$2" || { conflict "$2"; return 1; }
  local hash
  hash="$(sha "$1")"
  mkdir -p "$(dirname "$target/$2")" && mv "$1" "$target/$2" || return 1
  { awk -F'\t' -v f="$2" '$3 != f' "$state"; printf '%s\t%s\t%s\n' "$hash" "$3" "$2"; } > "$state.tmp"
  mv "$state.tmp" "$state"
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
  place "$out" "$rel" "$hash"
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
    [ -n "$found" ] || { reason="missing $role in the manifest"; return 1; }
  done
  (
    cd "$dir"
    ffmpeg -nostdin -y -loglevel error -i deadline.mp4 -i deadline_desc.mp4 \
      -i deadline_captions_en.vtt -i deadline_captions_es.vtt \
      -map 0:v:0 -map 0:a:0 -map 1:a:0 -map 2:s:0 -map 3:s:0 -map_metadata -1 \
      -c:v copy -c:a copy -c:s srt \
      -metadata:s:a:0 language=eng -metadata:s:a:0 title=English -disposition:a:0 default \
      -metadata:s:a:1 language=eng -metadata:s:a:1 "title=English audio description" \
      -disposition:a:1 visual_impaired \
      -metadata:s:s:0 language=eng -metadata:s:s:1 language=spa -disposition:s 0 \
      video-final-v2.mkv
    ffmpeg -nostdin -y -loglevel error -i deadline_captions_it.vtt video-final-v2.srt
  ) || { reason="ffmpeg failed"; return 1; }
  place "$dir/video-final-v2.mkv" "$rel" recipe && place "$dir/video-final-v2.srt" "$sub" recipe
}

# synthetic REL SECONDS FREQUENCY: a short test video or track with a tone.
synthetic() {
  local rel="$1" seconds="$2" freq="$3"
  local video=(-f lavfi -i "testsrc2=size=640x360:rate=24:duration=$seconds")
  local codecs=(-c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac)
  case "$rel" in
    # WebM only holds VP8/VP9/AV1 video and Vorbis/Opus audio.
    *.webm) codecs=(-c:v libvpx-vp9 -deadline realtime -cpu-used 8 -b:v 500k -c:a libopus) ;;
    *.mp3) video=() codecs=(-c:a libmp3lame) ;;
    *.ogg) video=() codecs=(-c:a libvorbis) ;;
  esac
  reason="ffmpeg failed"
  ffmpeg -nostdin -y -loglevel error ${video[@]+"${video[@]}"} \
    -f lavfi -i "sine=frequency=$freq:duration=$seconds" \
    "${codecs[@]}" -shortest "$work/synthetic.${rel##*.}" \
    && place "$work/synthetic.${rel##*.}" "$rel" synthetic
}

synthetic_deadline() { # REL SUBTITLE_REL
  local d="$work/syn-deadline"
  mkdir -p "$d"
  printf '1\n00:00:01,000 --> 00:00:05,000\nEnglish subtitle\n\n' > "$d/en.srt"
  printf '1\n00:00:01,000 --> 00:00:05,000\nSubtitulo en espanol\n\n' > "$d/es.srt"
  printf '1\n00:00:01,000 --> 00:00:05,000\nSottotitolo italiano\n\n' > "$d/it.srt"
  ffmpeg -nostdin -y -loglevel error -f lavfi -i "testsrc2=size=640x360:rate=24:duration=30" \
    -f lavfi -i "sine=frequency=440:duration=30" -f lavfi -i "sine=frequency=880:duration=30" \
    -i "$d/en.srt" -i "$d/es.srt" \
    -map 0:v -map 1:a -map 2:a -map 3:s -map 4:s \
    -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -c:s srt \
    -metadata:s:a:0 language=eng -metadata:s:a:0 title=English -disposition:a:0 default \
    -metadata:s:a:1 language=eng -metadata:s:a:1 "title=English audio description" \
    -disposition:a:1 visual_impaired \
    -metadata:s:s:0 language=eng -metadata:s:s:1 language=spa -disposition:s 0 \
    "$d/video-final-v2.mkv" || return 1
  place "$d/video-final-v2.mkv" "$1" synthetic && place "$d/it.srt" "$2" synthetic
}

# test_file REL SECONDS VIDEO-AND-AUDIO-OPTIONS...: a synthetic test file, kept if present.
test_file() {
  local rel="tests/$1" seconds="$2"
  shift 2
  if [ -e "$target/$rel" ]; then kept=$((kept + 1)); return 0; fi
  echo "Generating $rel"
  if ffmpeg -nostdin -y -loglevel error -f lavfi -i "testsrc2=size=640x360:rate=24:duration=$seconds" \
    -f lavfi -i "sine=frequency=330:duration=$seconds" "$@" -shortest "$work/test.${rel##*.}" \
    && place "$work/test.${rel##*.}" "$rel" synthetic; then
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
  if [ -e "$target/tests/$broken" ]; then
    kept=$((kept + 1))
  else
    echo "Generating tests/$broken"
    if ffmpeg -nostdin -y -loglevel error -f lavfi -i "testsrc2=size=640x360:rate=24:duration=10" \
      -f lavfi -i "sine=frequency=330:duration=10" "${h264[@]}" -c:a aac -shortest "$work/broken.mp4" \
      && head -c "$(($(size "$work/broken.mp4") / 2))" "$work/broken.mp4" > "$work/half.mp4" \
      && place "$work/half.mp4" "tests/$broken" synthetic; then
      installed=$((installed + 1))
    else
      failures+=("tests/$broken: ffmpeg failed")
    fi
  fi
  local name _rest
  while IFS=$'\t' read -r name _rest; do
    name="${name%$'\r'}"
    case "$name" in '' | '#'*) continue ;; esac
    test_file "names/$name" 2 "${h264[@]}" -c:a aac
  done < "$here/demo-library/odd-names.tsv"
}

# copy_local REPOPATH REL: a file that ships with the manifest (lyrics).
copy_local() {
  local src="$manifest_dir/$1" rel="$2" hash
  [ -f "$src" ] || { reason="missing in the repository: $1"; return 1; }
  hash="$(sha "$src")"
  if is_installed "$rel" "$hash" "$hash"; then return 0; fi
  [ "$verify" = 0 ] || { reason="missing or changed: $rel"; return 1; }
  cp "$src" "$work/copy" && place "$work/copy" "$rel" "$hash"
}

# Install (or with --verify, check) one item. Its FILE lines are in item_files.
# Sets "status" to kept or installed; returns 1 and sets "reason" on failure.
install_item() {
  local rel="$1" recipe="$2" sub="$3" line
  local url bytes hash member alt_url alt_bytes alt_hash alt_member expected source
  status=kept
  reason="failed"

  line="${item_files[0]}"
  IFS=$US read -r _ url bytes hash member alt_url alt_bytes alt_hash alt_member _ <<< "$line"
  # Without an archive the manifest hash is the one of the installed file.
  expected="$hash" source="$hash"
  [ -z "$member" ] || expected=""
  if [ -n "$recipe" ]; then expected="" source=recipe; fi
  # Offline keeps real media that are already there.
  if [ "$offline" = 1 ] && is_installed "$rel" "$expected" "$source"; then return 0; fi
  if [ "$offline" = 1 ] || { [ "$verify" = 1 ] && [ "$(recorded "$rel" | cut -s -d' ' -f2)" = synthetic ]; }; then
    expected="" source=synthetic
  fi

  if is_installed "$rel" "$expected" "$source" && { [ -z "$recipe" ] || is_installed "$sub" "" "$source"; }; then
    return 0
  fi
  if [ "$verify" = 1 ]; then
    if [ -f "$target/$rel" ]; then reason="changed or incomplete: $rel"; else reason="missing: $rel"; fi
    return 1
  fi
  writable "$rel" || { conflict "$rel"; return 1; }
  [ -z "$recipe" ] || writable "$sub" || { conflict "$sub"; return 1; }
  status=installed

  if [ "$offline" = 1 ]; then
    echo "Generating $rel (synthetic)"
    if [ -n "$recipe" ]; then
      reason="ffmpeg failed"
      synthetic_deadline "$rel" "$sub"
      return
    fi
    local seconds=30 freq=$((300 + 40 * (installed % 20)))
    case "$rel" in series/*) seconds=20 ;; music/* | podcasts/*) seconds=5 ;; esac
    synthetic "$rel" "$seconds" "$freq"
    return
  fi

  if [ -n "$recipe" ]; then
    [ "$recipe" = "deadline-mkv" ] || { reason="unknown recipe $recipe"; return 1; }
    [ "$have_ffmpeg" = 1 ] || { reason="needs ffmpeg (install ffmpeg and run again)"; return 1; }
    echo "Building $rel with ffmpeg"
    deadline_files=("${item_files[@]}")
    deadline_recipe "$rel" "$sub"
    return
  fi

  echo "Downloading $rel"
  fetch_video "$rel" "$url" "$bytes" "$hash" "$member" "$alt_url" "$alt_bytes" "$alt_hash" "$alt_member"
}

flush_item() {
  [ -n "${cur_id:-}" ] || return 0
  local entry ok=1
  total[$cur_kind]=$((${total[$cur_kind]:-0} + 1))
  if install_item "$cur_rel" "$cur_recipe" "$cur_sub"; then
    [ "$status" != installed ] || installed=$((installed + 1))
    [ "$status" != kept ] || kept=$((kept + 1))
  else
    failures+=("$cur_title: $reason")
    ok=0
  fi
  for entry in ${item_copies[@]+"${item_copies[@]}"}; do
    local src rel
    IFS=$US read -r _ src rel <<< "$entry"
    copy_local "$src" "$rel" || { failures+=("$cur_title: $reason"); ok=0; }
  done
  if [ "$ok" = 1 ]; then
    present[$cur_kind]=$((${present[$cur_kind]:-0} + 1))
    present_ids+=("$cur_id")
  fi
}

if [ "$verify" = 1 ]; then
  echo "Checking the demo library in $target"
else
  echo "Installing the demo library into $target"
fi
if [ "$offline" = 1 ] && [ "$have_ffmpeg" = 0 ]; then
  echo "--offline needs ffmpeg." >&2
  exit 2
fi

plan="$(py plan "$manifest")" || { echo "Cannot read the manifest: $manifest" >&2; exit 2; }
cur_id=""
item_files=()
item_copies=()
deadline_files=()
# The plan is read on descriptor 3 so that ffmpeg and curl cannot consume it.
while IFS= read -r line <&3; do
  IFS=$US read -r tag a b c d e f <<< "$line"
  case "$tag" in
    ITEM)
      flush_item
      cur_id="$a" cur_rel="$b" cur_title="$c" cur_kind="$d" cur_recipe="$e" cur_sub="$f"
      item_files=()
      item_copies=()
      ;;
    FILE) item_files+=("$line") ;;
    COPY) item_copies+=("$line") ;;
  esac
done 3<<< "$plan"
flush_item

if [ "$tests" = 1 ] && [ "$verify" = 0 ]; then
  if [ "$have_ffmpeg" = 1 ]; then
    generate_tests
  else
    echo "Test files in tests/ not generated: they need ffmpeg."
  fi
fi

echo
[ "$verify" = 1 ] || echo "Installed: $installed, already there: $kept"
echo "Media present:"
for kind in film series-episode music-track podcast-episode; do
  echo "  $kind: ${present[$kind]:-0}/${total[$kind]:-0}"
done

if [ "$verify" = 0 ] && [ "${#present_ids[@]}" -gt 0 ]; then
  if [ "$offline" = 1 ]; then
    printf '# Attribution\n\nThe media here are synthetic test signals generated by the demo setup script.\nRun it without the offline option to install the real media with their credits.\n' > "$work/credits"
    # Real media already installed keep their credits.
    [ -e "$target/ATTRIBUTION.md" ] || place "$work/credits" ATTRIBUTION.md credits
  else
    py credits "$manifest" "$work/credits" "${present_ids[@]}"
    if place "$work/credits" ATTRIBUTION.md credits; then
      echo "Credits written to $target/ATTRIBUTION.md"
    else
      failures+=("credits: $reason")
    fi
  fi
fi

if [ "${#failures[@]}" -gt 0 ]; then
  echo "Failed (${#failures[@]}):" >&2
  printf '  - %s\n' "${failures[@]}" >&2
  exit 1
fi
