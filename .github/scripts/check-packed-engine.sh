#!/usr/bin/env bash
# Unpacks every installer under target/ and runs engine/check.sh on the
# assistant's programs in it: a bundler can leave files out, take away the
# permission to run them or rewrite where they look for their libraries. And
# looks for the notices of what Sajilo is built with.
#
#   .github/scripts/check-packed-engine.sh
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

check() { # <installer> <folder it was unpacked into>
  local engine
  engine=$(find "$2" -type d -name engine -print -quit)
  if [ -z "$engine" ]; then
    echo "::error::$(basename "$1") has no engine folder"
    exit 1
  fi
  if [ -z "$(find "$2" -path '*/licenses/libraries.txt' -size +100k -print -quit)" ]; then
    echo "::error::$(basename "$1") has no notices of the libraries in it"
    exit 1
  fi
  echo "== $(basename "$1"), $(du -sh "$1" | cut -f1) =="
  "$root/engine/check.sh" "$engine"
}

found=0
while read -r installer; do
  found=$((found + 1))
  to="$work/$found"
  mkdir "$to"
  case "$installer" in
    *.app)
      codesign --verify --deep --strict "$installer"
      # Without these macOS never asks for the microphone, and gives silence.
      codesign -d --entitlements - --xml "$installer" 2>/dev/null | grep -q device.audio-input
      plutil -extract NSMicrophoneUsageDescription raw "$installer/Contents/Info.plist"
      check "$installer" "$installer"
      continue
      ;;
    *.exe) 7z x -y -o"$(cygpath -w "$to")" "$(cygpath -w "$installer")" >/dev/null ;;
    *.deb) dpkg-deb -x "$installer" "$to" ;;
    *.rpm)
      # It calls every package of Tauri's a failure, after unpacking all of it.
      # What is missing is noticed below.
      (cd "$to" && { rpm2cpio "$installer" || true; } | cpio -idm --quiet)
      ;;
    *.AppImage) (cd "$to" && chmod +x "$installer" && "$installer" --appimage-extract >/dev/null) ;;
  esac
  check "$installer" "$to"
done < <(find "$root/target" -path '*/release/bundle/*' \
  \( -name '*.app' -o -name '*-setup.exe' -o -name '*.deb' -o -name '*.rpm' -o -name '*.AppImage' \) -prune)

if [ $found = 0 ]; then
  echo "::error::There are no installers in target/"
  exit 1
fi
