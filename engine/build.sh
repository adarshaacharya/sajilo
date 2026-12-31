#!/usr/bin/env bash
# Builds the programs the assistant runs, from fixed versions of their source,
# into engine/out/. See README.md.
#
#   engine/build.sh             for this computer
#   engine/build.sh x86_64      on a Mac with Apple's processor, for Intel ones
#
# Needs git, CMake 3.26 or newer, Rust and a C++ compiler; on Windows, Visual
# Studio with Ninja and clang, and Git Bash to run it in.
set -euo pipefail

LLAMA_REPO=https://github.com/ggml-org/llama.cpp
LLAMA_COMMIT=5ddea817bd72a4963cc769c8c81ca11a7e0a6b40 # b13726
PIPER_REPO=https://github.com/OHF-Voice/piper1-gpl
PIPER_COMMIT=30dbae43de808be99772ec9b5563dde1b3cec483 # after 1.9.3

# The oldest macOS these run on. Sajilo itself runs on older ones.
export MACOSX_DEPLOYMENT_TARGET=13.3

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
work="$here/work"
out="$here/out"
arch="${1:-$(uname -m)}"
case "$(uname -s)" in
  Darwin) system=mac jobs=$(sysctl -n hw.logicalcpu) exe= ;;
  Linux) system=linux jobs=$(nproc) exe= ;;
  *) system=windows jobs=${NUMBER_OF_PROCESSORS:-4} exe=.exe ;;
esac
[ "$arch" = "aarch64" ] && arch=arm64

rm -rf "$out"
mkdir -p "$work" "$out/model" "$out/speech" "$out/voice"

# Exactly this commit, whatever has moved since.
source_of() { # <repo> <commit> <folder>
  if [ "$(git -C "$3" rev-parse HEAD 2>/dev/null)" != "$2" ] || [ ! -d "$3/.git" ]; then
    rm -rf "$3"
    git init -q "$3"
    git -C "$3" fetch -q --depth 1 "$1" "$2"
    git -C "$3" -c advice.detachedHead=false checkout -q FETCH_HEAD
  fi
}

# On Windows the compilers are only found from Visual Studio's own prompt.
visual_studio() { # <command> <argument>...
  local vswhere vs bat
  vswhere="$(cygpath "${PROGRAMFILES_X86:-C:\\Program Files (x86)}")/Microsoft Visual Studio/Installer/vswhere.exe"
  vs=$("$vswhere" -latest -products '*' -property installationPath | tr -d '\r')
  bat="$work/run.bat"
  {
    printf '@call "%s\\VC\\Auxiliary\\Build\\vcvarsall.bat" x64 >nul || exit /b 1\r\n' "$vs"
    printf '@'
    printf '"%s" ' "$@"
    printf '\r\n'
  } >"$bat"
  MSYS2_ARG_CONV_EXCL='*' cmd.exe /d /c "$(cygpath -w "$bat")"
}
in_shell() { if [ $system = windows ]; then visual_studio "$@"; else "$@"; fi; }
# As a path the tools of this system take.
path() { if [ $system = windows ]; then cygpath -m "$1"; else printf '%s' "$1"; fi; }

mac=()
if [ $system = mac ]; then
  # Also for what Piper builds of others, which isn't told the options below.
  export CMAKE_OSX_ARCHITECTURES="$arch"
  if [ "$arch" != "$(uname -m)" ]; then
    mac+=(-DCMAKE_SYSTEM_NAME=Darwin -DCMAKE_SYSTEM_PROCESSOR="$arch")
  fi
fi
# Libraries are looked for beside the program.
beside=(-DCMAKE_BUILD_WITH_INSTALL_RPATH=ON)
[ $system = linux ] && beside+=('-DCMAKE_INSTALL_RPATH=$ORIGIN')
[ $system = mac ] && beside+=(-DCMAKE_INSTALL_RPATH=@loader_path)

echo "== The program that runs the model =="
source_of $LLAMA_REPO $LLAMA_COMMIT "$work/llama.cpp"
llama=(
  -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON
  # Not for the processor of the computer that builds it, but one library for
  # each kind there is, picked at the start.
  -DGGML_NATIVE=OFF -DGGML_BACKEND_DL=ON -DGGML_CPU_ALL_VARIANTS=ON
  # Its own threads instead of another library to ship.
  -DGGML_OPENMP=OFF
  # Sajilo asks it on this computer, and downloads the model itself.
  -DLLAMA_OPENSSL=OFF -DLLAMA_BUILD_UI=OFF -DLLAMA_USE_PREBUILT_UI=OFF
  -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_APP=OFF
)
if [ $system = mac ]; then
  if [ "$arch" = arm64 ]; then
    llama+=(-DGGML_METAL=ON -DGGML_METAL_EMBED_LIBRARY=ON)
  else
    llama+=(-DGGML_METAL=OFF) # Slower than the processor on Intel's graphics.
  fi
fi
[ $system = windows ] && llama+=(-G Ninja "-DCMAKE_TOOLCHAIN_FILE=cmake/x64-windows-llvm.cmake")
cd "$work/llama.cpp"
in_shell cmake -S . -B build "${llama[@]}" ${mac[@]+"${mac[@]}"} "${beside[@]}"
in_shell cmake --build build --config Release -j "$jobs" --target llama-server
cp -RL build/bin/. "$out/model/"

echo "== The program that listens =="
cd "$here/listener"
if [ $system = mac ]; then
  target=$([ "$arch" = arm64 ] && echo aarch64 || echo x86_64)-apple-darwin
  cargo build --release --locked --target "$target"
  cp "target/$target/release/sajilo-listener" "$out/speech/"
else
  cargo build --release --locked
  cp "target/release/sajilo-listener$exe" "$out/speech/"
  if [ $system = windows ]; then
    cp target/release/*.dll "$out/speech/"
  else
    cp target/release/*.so* "$out/speech/"
  fi
fi

echo "== The program that speaks =="
source_of $PIPER_REPO $PIPER_COMMIT "$work/piper"
cd "$work/piper/libpiper"
cmake -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$(path "$work/piper-out")" \
  ${mac[@]+"${mac[@]}"} "${beside[@]}"
rm -rf "$work/piper-out"
cmake --build build --config Release -j "$jobs"
cmake --install build --config Release
cp "$work/piper-out/bin/piper_exe$exe" "$out/voice/piper$exe"
if [ $system = windows ]; then
  cp "$work"/piper-out/bin/*.dll "$out/voice/"
else
  cp -RL "$work"/piper-out/lib/. "$out/voice/"
fi
# It knows a hundred languages. Nepali needs its own words, and English ones
# for what stands between them in English letters.
from="$work/piper-out/share/espeak-ng-data" to="$out/voice/espeak-ng-data"
mkdir -p "$to/lang/inc" "$to/lang/gmw"
cp "$from"/{phontab,phonindex,phondata,intonations,ne_dict,en_dict} "$to/"
cp "$from/lang/inc/ne" "$to/lang/inc/"
cp "$from"/lang/gmw/en* "$to/lang/gmw/"

echo "== Only what is needed =="
cd "$out"
rm -f voice/libonnxruntime_providers_shared.* voice/onnxruntime_providers_shared.dll
find . -type f \( -name '*.pdb' -o -name '*.lib' -o -name '*.exp' -o -name '*.a' \) -delete
if [ $system = windows ]; then
  # Without it, Windows gives the voice its paths in an older encoding, and one
  # through a folder with a Nepali name can't be opened. The others ask for
  # them as they are.
  in_shell mt.exe -nologo -manifest "$(cygpath -w "$here/utf8.manifest")" \
    "-outputresource:$(cygpath -w "$out/voice/piper.exe");#1"
  # Not on every computer, and may be shipped beside a program.
  cat >"$work/runtime.cmake" <<'CMAKE'
file(GLOB found "$ENV{VCToolsRedistDir}/x64/Microsoft.VC*.CRT/msvcp140.dll"
  "$ENV{VCToolsRedistDir}/x64/Microsoft.VC*.CRT/msvcp140_1.dll"
  "$ENV{VCToolsRedistDir}/x64/Microsoft.VC*.CRT/vcruntime140.dll"
  "$ENV{VCToolsRedistDir}/x64/Microsoft.VC*.CRT/vcruntime140_1.dll")
if(NOT found)
  message(FATAL_ERROR "Visual Studio's runtime isn't there")
endif()
foreach(part model speech voice)
  file(COPY ${found} DESTINATION "${OUT}/${part}")
endforeach()
CMAKE
  in_shell cmake "-DOUT=$(path "$out")" -P "$(path "$work/runtime.cmake")"
else
  # `libx.so`, `libx.so.0` and `libx.so.0.1` are one library. The one that
  # programs ask for is the name it carries inside.
  find . -type f \( -name '*.so*' -o -name '*.dylib' \) | while read -r file; do
    if [ $system = mac ]; then
      name=$(otool -D "$file" | sed -n 2p)
    else
      name=$(readelf -d "$file" | sed -n 's/.*(SONAME).*\[\(.*\)\]/\1/p')
    fi
    if [ -n "$name" ] && [ "$(basename "$name")" != "$(basename "$file")" ]; then rm "$file"; fi
  done
  find . -type f \( -name '*.so*' -o -name '*.dylib' -o -perm -u+x \) | while read -r file; do
    if [ $system = mac ]; then
      strip -x "$file" 2>/dev/null
      codesign --force --sign - "$file" 2>/dev/null
    else
      strip --strip-unneeded "$file"
    fi
  done
  chmod 755 model/llama-server speech/sajilo-listener voice/piper
fi

echo "== Licences =="
mkdir licenses
cp "$work/llama.cpp/LICENSE" licenses/llama.cpp.txt
cp "$work/piper/COPYING" licenses/piper-GPL-3.0.txt
cp "$work"/piper/libpiper/lib/onnxruntime-*/LICENSE licenses/onnxruntime.txt
cp "$work"/piper/libpiper/lib/onnxruntime-*/ThirdPartyNotices.txt licenses/onnxruntime-third-party.txt
cp "$here"/licenses/* licenses/
# What is built into those programs, as their own source brings it.
together() { # <new file> <folder>
  find "$2" -type f \( -iname 'license*' -o -iname 'copying*' \) ! -name '*.rtf' | LC_ALL=C sort |
    while read -r text; do
      printf '\n=== %s ===\n\n' "${text#"$2"/}"
      cat "$text"
    done >"$1"
  [ -s "$1" ]
}
together licenses/llama.cpp-third-party.txt "$work/llama.cpp/vendor"
cat "$work"/llama.cpp/licenses/* >>licenses/llama.cpp-third-party.txt
together licenses/piper-third-party.txt "$work/piper/libpiper/build"
cat >licenses/README.txt <<TEXT
The programs in this folder run Sajilo's assistant on your computer. Each is a
program of its own that Sajilo starts, with its own licence:

model/   llama.cpp, MIT. $LLAMA_REPO at $LLAMA_COMMIT
speech/  Sajilo's, MIT, with transcribe.cpp, MIT.
voice/   Piper with espeak-ng and Open JTalk, GNU GPL 3 or later, with ONNX
         Runtime, MIT. The exact source of Piper is
         $PIPER_REPO/tree/$PIPER_COMMIT
         which names and fetches the source of the others. It is built, unchanged,
         by https://github.com/adarshaacharya/sajilo/blob/main/engine/build.sh
TEXT

"$here/check.sh"
du -sh "$out" "$out"/*
