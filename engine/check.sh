#!/usr/bin/env bash
# Whether what build.sh made would run on another computer than this one:
# every library it asks for is beside it or part of the system, and it starts.
#
#   engine/check.sh [folder]            what engine/out/ holds, or a packed copy
#   engine/check.sh --for-real [folder] also answers, hears and speaks, with
#                                       small public models it downloads
set -euo pipefail

real=
if [ "${1:-}" = "--for-real" ]; then real=1 && shift; fi
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
out=$(cd "${1:-$here/out}" && pwd)
bad() {
  echo "::error::$1"
  exit 1
}
case "$(uname -s)" in
  Darwin) system=mac exe= ;;
  Linux) system=linux exe= ;;
  *) system=windows exe=.exe ;;
esac

for program in model/llama-server speech/sajilo-listener voice/piper; do
  [ -f "$out/$program$exe" ] || bad "$program is missing"
  [ $system = windows ] || [ -x "$out/$program" ] || bad "$program can't be started"
done
[ -f "$out/voice/espeak-ng-data/ne_dict" ] || bad "The voice has no Nepali"

# What each file asks for, by name.
wants() {
  case $system in
    linux) readelf -d "$1" 2>/dev/null | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' ;;
    mac) otool -L "$1" 2>/dev/null | tail -n +2 | awk '{print $1}' ;;
    windows) objdump -p "$1" 2>/dev/null | sed -n 's/.*DLL Name: \(.*\)/\1/p' | tr -d '\r' ;;
  esac
}
for part in model speech voice; do
  for file in "$out/$part"/*; do
    [ -f "$file" ] || continue
    while read -r want; do
      [ -n "$want" ] || continue
      name=$(basename "$want")
      if find "$out/$part" -maxdepth 1 -iname "$name" | grep -q .; then continue; fi
      case $system in
        linux)
          case $name in
            libc.so.* | libm.so.* | libdl.so.* | librt.so.* | libpthread.so.* | \
              libstdc++.so.* | libgcc_s.so.* | ld-linux*) continue ;;
          esac
          ;;
        mac) case $want in /usr/lib/* | /System/*) continue ;; esac ;;
        windows)
          case $(tr '[:upper:]' '[:lower:]' <<<"$name") in
            api-ms-win-* | kernel32.dll | advapi32.dll | user32.dll | ws2_32.dll | \
              bcrypt*.dll | ntdll.dll | shell32.dll | ole32.dll | oleaut32.dll | \
              dbghelp.dll | dxgi.dll | setupapi.dll | crypt32.dll | shlwapi.dll | \
              userenv.dll | ucrtbase.dll | gdi32.dll | d3d12.dll | iphlpapi.dll) continue ;;
            # Since Windows 10 version 2004. See README.md.
            dxcore.dll) continue ;;
          esac
          ;;
      esac
      bad "$part/$(basename "$file") asks for $want, which other computers don't have"
    done < <(wants "$file")
    if [ $system = linux ] && readelf -h "$file" >/dev/null 2>&1; then
      "$here/../.github/scripts/check-linux-glibc.sh" "${GLIBC:-2.35}" "$file" >/dev/null ||
        bad "$part/$(basename "$file") needs a newer Linux"
    fi
  done
done

# Not from its own folder, and not told where its libraries are.
cd /
"$out/model/llama-server$exe" --list-devices
"$out/speech/sajilo-listener$exe" --check
"$out/voice/piper$exe" --version
[ -n "$real" ] || exit 0

models=$(mktemp -d)
trap 'kill "${server:-}" 2>/dev/null || true; rm -rf "$models"' EXIT
fetch() { # <url> <sha256> <file>
  curl -fsSL --retry 3 -o "$models/$3" "$1"
  local is
  if command -v sha256sum >/dev/null; then is=$(sha256sum <"$models/$3"); else is=$(shasum -a 256 <"$models/$3"); fi
  [ "${is%% *}" = "$2" ] || bad "$1 has changed"
}
model=$models/story.gguf voice=$models/voice.onnx
fetch https://huggingface.co/ggml-org/models-moved/resolve/499bc8821c6b12b4e53c5bffcb21ec206f212d81/tinyllamas/stories260K.gguf \
  270cba1bd5109f42d03350f60406024560464db173c0e387d91f0426d3bd256d story.gguf
nepali=https://huggingface.co/rhasspy/piper-voices/resolve/b35e8d70c72a6e090b48d2886a80bce91d8a9593/ne/ne_NP/chitwan/medium/ne_NP-chitwan-medium.onnx
fetch $nepali 093c497b0cbe9385bb3af2f2cf3fbc400fe1e07803b2ab43e369c49991ba7e82 voice.onnx
fetch $nepali.json 809d4d4b8656e85d9cb3aa48c716f3459e2c585609a22918558f2367e627e7b3 voice.onnx.json
if [ $system = windows ]; then
  model=$(cygpath -m "$model") voice=$(cygpath -m "$voice")
fi

"$out/model/llama-server$exe" -m "$model" -c 256 --host 127.0.0.1 --port 18099 \
  --cache-ram 0 >"$models/log" 2>&1 &
server=$!
for _ in $(seq 60); do
  curl -fs --noproxy 127.0.0.1 http://127.0.0.1:18099/health >/dev/null && break
  sleep 0.5
done
curl -fs --noproxy 127.0.0.1 http://127.0.0.1:18099/completion \
  -d '{"prompt":"Once upon a time","n_predict":8}' | grep -q '"content"' || {
  tail -20 "$models/log"
  bad "The model's program doesn't answer"
}
echo "It answers."

echo "नमस्ते, आज NEPSE २७०० छ।" |
  "$out/voice/piper$exe" --model "$voice" --output-file - >"$models/said.wav" 2>"$models/log" || {
  cat "$models/log"
  bad "The voice doesn't speak"
}
# A voice, not noise: numbers from -1 to 1, as Sajilo gets them. How many there
# are isn't known when the header is written, so that can't be compared.
said=$models/said.wav
if [ $system = windows ]; then said=$(cygpath -m "$said"); fi
perl - "$said" $system <<'PERL' || bad "The voice says nothing, or only noise"
my ($file, $system) = @ARGV;
open my $from, '<:raw', $file or die "$file: $!\n";
my $sound = do { local $/; <$from> };
# What Windows puts in and Sajilo takes out: `as_made` in assistant/model/voice.rs.
$sound =~ s/\r\n/\n/g if $system eq 'windows' && $sound !~ /(?<!\r)\n/;
my ($riff, $wave, $kind, $channels, $bits, $data) =
  unpack 'a4 x4 a8 x4 v v x10 v a4', $sound;
"$riff $wave $data" eq 'RIFF WAVEfmt  data' && "$kind $channels $bits" eq '3 1 32'
  or die "This isn't the sound Sajilo expects.\n";
my $numbers = substr $sound, 44;
length($numbers) > 40000 or die "It is too short.\n";
length($numbers) % 4 == 0 or die "The last number is cut off.\n";
my ($wrong, $loudest) = (0, 0);
for (unpack 'f<*', $numbers) {
  if (!(abs $_ <= 1)) { $wrong++ } elsif (abs $_ > $loudest) { $loudest = abs $_ }
}
$wrong == 0 or die "$wrong of ", length($numbers) / 4, " numbers can't be sound.\n";
$loudest > 0.05 or die "It is silent.\n";
PERL
echo "It speaks."
