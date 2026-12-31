#!/usr/bin/env bash
# Puts right what installed copies read to update themselves, once every
# system's build is attached to the draft release.
#
# Tauri signs the AppImage as it makes it, and release-desktop.yml repairs that
# file afterwards. The signature then no longer fits, so every AppImage
# downloaded the new version, refused it, and tried again half an hour later.
# This signs the repaired file, and checks each signature the way an installed
# Sajilo does before anything can be published.
#
#   .github/scripts/finish-update-list.sh <folder with the release's files> <version>
#
# Needs minisign, the desktop app's node_modules and TAURI_SIGNING_PRIVATE_KEY.
set -euo pipefail

files=$(cd "$1" && pwd)
version=$2
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

appimage="$files/Sajilo_${version}_amd64.AppImage"
test -f "$appimage"
rm -f "$appimage.sig"
(cd "$root/apps/desktop" && bunx tauri signer sign --app-version "$version" "$appimage") >/dev/null
test -s "$appimage.sig"

python3 - "$files" "$version" "${SAJILO_UPDATER_CONF:-$root/apps/desktop/src-tauri/tauri.conf.json}" <<'PY'
import base64, json, os, subprocess, sys, tarfile, tempfile

folder, version, conf = sys.argv[1:]
listed = os.path.join(folder, "latest.json")
with open(listed) as held:
    update = json.load(held)
if update["version"] != version:
    sys.exit(f"::error::latest.json is for {update['version']}, not {version}")

platforms = update["platforms"]
# What an installed copy looks for. Each system's build adds its own to the
# list, and two that finish together can lose one of them.
wanted = {
    "darwin-aarch64", "darwin-x86_64", "windows-x86_64",
    "linux-x86_64", "linux-x86_64-deb", "linux-x86_64-rpm",
}
if missing := sorted(wanted - platforms.keys()):
    sys.exit(f"::error::latest.json has nothing for {', '.join(missing)}")

appimage = f"Sajilo_{version}_amd64.AppImage"
with open(os.path.join(folder, appimage + ".sig")) as held:
    signature = held.read().strip()
for platform in platforms.values():
    if platform["url"].endswith("/" + appimage):
        platform["signature"] = signature

with open(conf) as held:
    key = json.load(held)["plugins"]["updater"]["pubkey"]
with tempfile.TemporaryDirectory() as work:
    with open(os.path.join(work, "key"), "wb") as out:
        out.write(base64.b64decode(key))
    for name, platform in sorted(platforms.items()):
        file = platform["url"].rsplit("/", 1)[1]
        with open(os.path.join(work, "signature"), "wb") as out:
            out.write(base64.b64decode(platform["signature"]))
        checked = subprocess.run(
            ["minisign", "-V", "-q", "-m", os.path.join(folder, file),
             "-x", os.path.join(work, "signature"), "-p", os.path.join(work, "key")],
            capture_output=True, text=True,
        )
        if checked.returncode:
            sys.exit(f"::error::{name} would refuse {file}: {checked.stderr.strip()}")
        print(f"{name}: {file} is signed as it is")

# A Mac updates from an archive of its own, not from the .dmg that the build
# looked into.
programs = ("engine/model/llama-server", "engine/speech/sajilo-listener", "engine/voice/piper")
for file in sorted({platform["url"].rsplit("/", 1)[1] for platform in platforms.values()}):
    if not file.endswith(".app.tar.gz"):
        continue
    with tarfile.open(os.path.join(folder, file)) as archive:
        can_run = [each.name for each in archive if each.isfile() and each.mode & 0o100]
    for program in programs:
        if not any(name.endswith("/Resources/" + program) for name in can_run):
            sys.exit(f"::error::{file} has no {program} that can be started")
    print(f"{file} has the assistant's programs")

with open(listed, "w") as out:
    json.dump(update, out, indent=2)
PY
