# The assistant's programs

What the assistant needs besides Sajilo itself, each a program of its own that
Sajilo starts and ends:

| Folder | Program | What it does |
|---|---|---|
| `model/` | `llama-server` from [llama.cpp](https://github.com/ggml-org/llama.cpp) | runs the model that picks what to do |
| `speech/` | `sajilo-listener`, in `listener/` here, with [transcribe.cpp](https://crates.io/crates/transcribe-cpp) | turns what was said into words |
| `voice/` | `piper` from [Piper](https://github.com/OHF-Voice/piper1-gpl) | reads answers aloud |

They come with the installer. The models they open are downloaded later, by
people who want the assistant (`assistant/parts.rs` in the desktop app).

```bash
engine/build.sh              # build them into engine/out/
engine/check.sh              # would they run on another computer?
engine/check.sh --for-real   # and do they answer and speak? Downloads 65 MB
```

`build.sh` says at its top what it needs. The first build takes 10 to 40
minutes, later ones only build what changed. On a Linux newer than Ubuntu
22.04, say so: `GLIBC=2.39 engine/check.sh`.

To put them in an installer you build yourself:

```bash
cd apps/desktop
bun run tauri build --config src-tauri/tauri.engine.conf.json
```

To try them in a development build, name them; see `assistant/programs.rs`.

## Why they are built here

- **They must run on older computers.** Built as usual, llama.cpp and
  transcribe.cpp use every instruction of the processor they are built on, and
  crash on one that lacks some. Here they carry one library for each kind of
  processor and pick at the start.
- **Nothing extra to install.** Every library they ask for is beside them or
  part of the system, which `check.sh` looks up file by file.
- **Always the same source.** `build.sh` names the exact commits. To move to a
  newer one, change it there, and let the `The assistant's programs` workflow
  build and try it on every system.

## Licences

llama.cpp, transcribe.cpp and ONNX Runtime are MIT. **Piper is GPL 3**, so it
must stay a program that Sajilo starts: never link it, or anything of it, into
Sajilo. `build.sh` puts all licences in `out/licenses/`, with where to find
Piper's exact source, and the installer carries that folder.

## The oldest systems

Sajilo itself starts on older ones than these programs do:

- **macOS 13.3**, the oldest that llama.cpp and ONNX Runtime are built for.
- **Windows 10 version 2004**, only for the voice: ONNX Runtime asks for
  [`dxcore.dll`](https://learn.microsoft.com/windows/win32/dxcore/dxcore),
  which came with it.
- **Linux with glibc 2.35**, as in Ubuntu 22.04, the same as Sajilo.
