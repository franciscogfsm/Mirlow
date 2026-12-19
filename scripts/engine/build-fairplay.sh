#!/usr/bin/env bash
# Builds mirlow-fairplay.exe, the FairPlay helper for the Mirlow engine, in
# MSYS2's UCRT64 environment. GPL-3.0-or-later, like the sources it is built
# from (engine/fairplay/main.c plus UxPlay's FairPlay files, unmodified).
#
#   scripts/engine/build-fairplay.sh [output directory]
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
lib="$root/engine/uxplay/lib"
out="${1:-$root/engine/fairplay/build}"
mkdir -p "$out"

PATH="/c/msys64/ucrt64/bin:$PATH" gcc -O2 -static -w \
  -I"$lib" \
  "$root/engine/fairplay/main.c" \
  "$lib/fairplay_playfair.c" \
  "$lib"/playfair/*.c \
  -o "$out/mirlow-fairplay.exe"

echo "built $out/mirlow-fairplay.exe"
