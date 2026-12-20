#!/usr/bin/env bash
# Re-encodes the welcome-guide clips from the v0.3.2 originals (60 fps H.264 mp4s) into AV1
# streams in an IVF container, under crates/amm-app/assets/onboarding. The app decodes them
# with rav1d. Needs ffmpeg with libsvtav1 (Homebrew: brew install ffmpeg).
#
#   packaging/encode-onboarding-clips.sh                 # all clips into the assets folder
#   WIDTH=1920 CRF=30 OUT=/tmp/out packaging/encode-onboarding-clips.sh element/keys jrp
#
# Settings (environment):
#   WIDTH   clip width in pixels, never above the original's; the height follows (default 1280)
#   FPS     frames per second (default 60, the rate of the originals)
#   CRF     SVT-AV1 constant rate factor, lower is better and bigger (default 25)
#   PRESET  SVT-AV1 preset 0-13, lower is slower and smaller (default 4)
#   OUT     output folder (default: the assets folder)
#   SRC     folder holding <name>.mp4; by default the files come from the v0.3.2 tag
#   INPUT   one video file to encode as the single clip named on the command line, from any
#           source: INPUT=~/new-keys.mp4 packaging/encode-onboarding-clips.sh element/keys
#
# The clips are coded with a hierarchical prediction structure (32 frame groups, six temporal
# layers) in which every second frame is a non-reference frame, so a player can
# skip those frames to play at half the frame rate (see `Thinner` in views/onboarding/av1.rs).
# Next to each clip goes a still image (`<name>.still.webp`) for when it cannot play.
#
# modSettings loops from 2.4 s (see `trim` in views/onboarding/media.rs), so it gets a keyframe
# there and the player starts decoding at it. Every clip is 8-bit 4:2:0, BT.709, limited range.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WIDTH=${WIDTH:-1280}
FPS=${FPS:-60}
CRF=${CRF:-25}
PRESET=${PRESET:-4}
OUT=${OUT:-$ROOT/crates/amm-app/assets/onboarding}
TAG=v0.3.2
ALL=(chatter jrp modSettings tuf tufLite element/chatter element/keys element/overlay element/settings)
# Name clips on the command line to encode only those (or to encode several at once).
CLIPS=("$@")
if [ ${#CLIPS[@]} -eq 0 ]; then CLIPS=("${ALL[@]}"); fi

command -v ffmpeg >/dev/null || { echo "missing ffmpeg (brew install ffmpeg)" >&2; exit 1; }
command -v cwebp >/dev/null || { echo "missing cwebp (brew install webp)" >&2; exit 1; }
ffmpeg -hide_banner -encoders 2>/dev/null | grep -q libsvtav1 \
  || { echo "this ffmpeg has no libsvtav1" >&2; exit 1; }
WORK=$(mktemp -d "${TMPDIR:-/tmp}/onboarding-clips.XXXXXX")
trap 'rm -rf "$WORK"' EXIT

for name in "${CLIPS[@]}"; do
  src="$WORK/$(echo "$name" | tr / _).mp4"
  if [ -n "${INPUT:-}" ]; then
    [ ${#CLIPS[@]} -eq 1 ] || { echo "INPUT needs exactly one clip name" >&2; exit 1; }
    cp "$INPUT" "$src"
  elif [ -n "${SRC:-}" ]; then
    cp "$SRC/$name.mp4" "$src"
  else
    git -C "$ROOT" show "$TAG:frontend/src/assets/onboarding/$name.mp4" > "$src"
  fi
  keys=()
  if [ "$name" = modSettings ]; then keys=(-force_key_frames 2.4); fi
  mkdir -p "$(dirname "$OUT/$name.ivf")"
  ffmpeg -v error -y -i "$src" -an \
    -vf "fps=$FPS,scale=min($WIDTH\\,iw):-2:flags=lanczos,format=yuv420p" \
    -c:v libsvtav1 -crf "$CRF" -preset "$PRESET" -g 600 ${keys[@]+"${keys[@]}"} \
    -svtav1-params tune=0:forced-idr=1:pred-struct=2:hierarchical-levels=5 \
    -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv \
    -f ivf "$WORK/out.ivf" 2>&1 | { grep -v '^Svt' || true; }
  mv "$WORK/out.ivf" "$OUT/$name.ivf"
  # The still image, from the frame the clip loops from.
  still_at=0
  if [ "$name" = modSettings ]; then still_at=2.4; fi
  ffmpeg -v error -y -ss "$still_at" -i "$src" -frames:v 1 \
    -vf "scale=min(960\\,iw):-2:flags=lanczos" "$WORK/still.png"
  cwebp -quiet -q 80 -m 6 "$WORK/still.png" -o "$OUT/$name.still.webp"
  echo "$name: $(stat -f %z "$OUT/$name.ivf" 2>/dev/null || stat -c %s "$OUT/$name.ivf") bytes"
done
