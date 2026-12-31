"""Spoken everyday questions: what the listening model writes, and what Sajilo makes of it. Computer voices only.
  python spoken.py clips VOICES WORK A.tsv B.tsv NAMES.txt     python spoken.py hear SPEECH.gguf WORK NAMES.txt nepali-words.tsv
  python spoken.py second SPEECH.gguf WORK NAMES.txt nepali-words.tsv [set]     python spoken.py count WORK [set]
Between them the real model answers WORK/texts.json into WORK/came.json (the ignored Rust test)."""
import json, random, re, sys
from pathlib import Path
import numpy as np
R = 16000
load = lambda p: json.loads(Path(p).read_text("utf-8"))
save = lambda p, x: Path(p).write_text(json.dumps(x, ensure_ascii=False, indent=0), "utf-8")
lines = lambda p: [l.strip() for l in Path(p).read_text("utf-8").splitlines() if l.strip() and not l.startswith("#")]

def noisy(a, rng, others):
    "a room's echo, a cheap microphone, and hiss, a fan or people talking 5 to 20 dB below the voice"
    n = int(rng.uniform(.15, .5) * R); h = np.zeros(n + 400); h[0] = 1
    for _ in range(5): h[rng.integers(20, 400)] += rng.uniform(.1, .4) * rng.choice([-1, 1])
    t = rng.standard_normal(n) * 10 ** (-3 * np.arange(n) / n); h[400:] += t / np.sqrt((t ** 2).sum()) * 10 ** (-rng.uniform(4, 14) / 20)
    m = 1 << int(np.ceil(np.log2(len(a) + len(h)))); out = np.fft.irfft(np.fft.rfft(a, m) * np.fft.rfft(h, m), m)[:len(a)]
    f = np.fft.rfftfreq(len(a), 1 / R); out = np.fft.irfft(np.fft.rfft(out) / np.sqrt(1 + (rng.uniform(60, 250) / np.maximum(f, 1)) ** 4) / np.sqrt(1 + (f / rng.uniform(3800, 8000)) ** 12), len(a))
    kind = rng.integers(3)
    if kind == 0: b = np.fft.irfft(np.fft.rfft(rng.standard_normal(len(a))) / np.maximum(f, 40) ** rng.uniform(.2, 1), len(a))
    elif kind == 1: b = sum(rng.uniform(.2, 1) / k * np.sin(2 * np.pi * 50 * k * np.arange(len(a)) / R + k) for k in (1, 2, 3, 5)) + .3 * rng.standard_normal(len(a))
    else: b = sum(np.resize(np.roll(o, int(rng.integers(len(o)))), len(a)) for o in (others[int(rng.integers(len(others)))] for _ in range(4)))
    out = out + b / max(1e-9, b.std()) * out.std() * 10 ** (-rng.uniform(5, 20) / 20)
    return out / np.abs(out).max() * rng.uniform(.1, .9)

def edges(a):
    on = np.flatnonzero(np.abs(a) > .03 * np.abs(a).max()); return on[0], on[-1]

def clips(voices, work, a, b, names):
    import soundfile as sf, soxr
    from piper_tts import PiperVoice
    from piper_tts.config import SynthesisConfig
    V = {"man": PiperVoice.load(f"{voices}/ne_NP-chitwan-medium.onnx"), "women": PiperVoice.load(f"{voices}/ne_NP-google-medium.onnx")}
    r = random.Random(29); rng = np.random.default_rng(29); work = Path(work); (work / "clips").mkdir(parents=True, exist_ok=True)
    def say(text, who, pace):
        v = V["man" if who == "man" else "women"]
        c = SynthesisConfig(speaker_id=None if who == "man" else int(who), length_scale=pace)
        x = np.concatenate([p.audio_float_array for p in v.synthesize(text, c)]).astype("float64")
        x = soxr.resample(x, v.config.sample_rate, R); g = np.zeros(R * 3 // 20); return np.concatenate([g, x / np.abs(x).max() * .7, g])
    deck, rows, clean = [], [], []
    def who():
        if not deck: deck.extend(["man"] * 2 + [str(i) for i in range(18)]); r.shuffle(deck)
        return deck.pop()
    def put(row, x):
        row["id"] = f"c{len(rows):04}"; sf.write(work / "clips" / (row["id"] + ".wav"), x.astype("float32"), R); rows.append(row)
    for part, file in (("a", a), ("b", b)):
        for q, line in enumerate(lines(file)):
            text, want = line.split("\t")
            for turn in range(2):
                w, pace = who(), r.uniform(.8, 1.1); x = say(text, w, pace); clean.append(x)
                base = dict(part=part, right=text, want=want, voice=w)
                put({**base, "how": "clean"}, x); put({**base, "how": "noisy"}, noisy(x, rng, clean))
                kind = ("twice", "hole", "late", "early")[(q + 2 * turn) % 4]; s, e = edges(x); y = x.copy()
                if kind == "twice":
                    ws = text.split(); i = r.randrange(len(ws)); y = say(" ".join(ws[:i + 1] + ws[i:]), w, pace)
                elif kind == "hole": i = r.randrange(s + (e - s) // 5, e - (e - s) // 5); y[i:i + int(.08 * R)] = 0
                elif kind == "late": y = x[s + int(.12 * R):]
                else: y = x[:e - int(.12 * R)]
                put({**base, "how": "broken", "kind": kind}, y)
    for n in r.sample([n for n in lines(names) if re.fullmatch(r"[\u0900-\u097F]{4,}", n)], 80):
        x = say(f"{n}को मौसम कस्तो छ", who(), r.uniform(.85, 1.1))
        put(dict(part="names", right=n, want="", how="clean"), x); put(dict(part="names", right=n, want="", how="noisy"), noisy(x, rng, clean))
    save(work / "clips.json", rows); print(len(rows), "clips")

def ears(model):
    import transcribe_cpp, soundfile as sf
    s = transcribe_cpp.Model(model).session()
    def hear(x, hints): return (s.run(np.ascontiguousarray(x, "float32"), vocabulary=hints) if hints else s.run(np.ascontiguousarray(x, "float32"))).text.strip()
    return hear, lambda work, row: sf.read(f"{work}/clips/{row['id']}.wav", dtype="float32")[0]

def hint_lists(names, words):
    names = lines(names); words = [l.split("\t")[0] for l in lines(words)][:1500]; words = [w for w in words if len(w) > 2]
    return {"names": names, "none": None, "names+words": names + words, "words": words}

def hear(model, work, names, words):
    run, sound = ears(model); rows = load(f"{work}/clips.json")
    for name, hints in hint_lists(names, words).items():
        for row in rows: row.setdefault("heard", {})[name] = run(sound(work, row), hints)
        print(name, "done", flush=True)
    save(f"{work}/clips.json", rows)
    save(f"{work}/texts.json", sorted({t for x in rows if x["part"] != "names" for t in [*x["heard"].values(), x["right"]] if t}))

units = lambda w: re.findall(r"[\u0915-\u0939]\u094d|.", w)
def near(a, b):
    "at most one letter apart: one more, one less or another"
    if abs(len(a) - len(b)) > 1: return False
    i = 0
    while i < min(len(a), len(b)) and a[i] == b[i]: i += 1
    return a[i + 1:] == b[i + 1:] or a[i + 1:] == b[i:] or a[i:] == b[i + 1:]

def repairs(text, known, most=3):
    "the text with one unknown word turned into the commonest words one letter away"
    ws, out = text.rstrip("।?.! ").split(), []
    for i, w in enumerate(ws):
        if w in known or not re.fullmatch(r"[\u0900-\u097F]{2,}", w): continue
        u = units(w); close = sorted((k for k, (n, ku) in known.items() if n >= 150 and near(u, ku)), key=lambda k: -known[k][0])[:most]
        out += [" ".join(ws[:i] + [c] + ws[i + 1:]) for c in close]
    return out[:4]

def second(model, work, names, words, part="a"):
    import soxr
    run, sound = ears(model); rows, came = load(f"{work}/clips.json"), load(f"{work}/came.json"); H = lines(names)
    known = {}
    for l in lines(words):
        w, n = l.split("\t")[:2]; known[w] = (int(n), units(w))
    for n in H: known.setdefault(n, (0, []))
    rng = np.random.default_rng(1); texts = set()
    for row in rows:
        if row["part"] != part or came.get(row["heard"]["names"], "nothing") != "nothing": continue
        x = sound(work, row).astype("float64"); g = np.zeros(int(.3 * R))
        row["again"] = {"slower": run(soxr.resample(x, R, R * 1.08), H), "faster": run(soxr.resample(x, R, R * .93), H), "silence": run(np.concatenate([g, x, g]), H),
                        "hiss": run(x + rng.standard_normal(len(x)) * x.std() * 10 ** (-25 / 20), H), "no names": row["heard"]["none"]}
        row["repair"] = repairs(row["heard"]["names"], known); texts |= {t for t in [*row["again"].values(), *row["repair"]] if t and t not in came}
    save(f"{work}/clips.json", rows); save(f"{work}/texts.json", sorted(texts)); print(len(texts), "new texts to ask")

shows = lambda c: c.split()[0] in ("day", "time", "bill", "page", "festival")
plain = lambda t: re.sub(r"[।?.!,\s]+", " ", t).strip().replace("ँ", "ं")
def count(work, part="a"):
    rows, came = load(f"{work}/clips.json"), load(f"{work}/came.json"); C = lambda t: came.get(t, "nothing") if t else "nothing"
    Q = [x for x in rows if x["part"] == part]
    print("typed right:", sum(C(t) == w for t, w in {(x["right"], x["want"]) for x in Q}), "of", len({x["right"] for x in Q}))
    ways = {h: (lambda x, h=h: C(x["heard"][h])) for h in ("names", "none", "names+words", "words")}
    def then(*keys):
        def go(x):
            first = C(x["heard"]["names"])
            if first != "nothing" or "again" not in x: return first
            for k in keys:
                for t in (x["repair"] if k == "repair" else [x["again"][k]]):
                    if shows(C(t)): return C(t)
            return first
        return go
    if any("again" in x for x in Q):
        for k in ("no names", "slower", "faster", "silence", "hiss", "repair"): ways["then " + k] = then(k)
        ways["then all sounds"] = then("no names", "slower", "faster", "silence", "hiss"); ways["then repair, sounds"] = then("repair", "no names", "slower", "faster", "silence", "hiss"); ways["then sounds, repair"] = then("no names", "slower", "faster", "silence", "hiss", "repair")
    for name, way in ways.items():
        for how in ("clean", "noisy", "broken"):
            T = {}
            for x in Q:
                if x["how"] != how: continue
                c = way(x); exact = plain(x["heard"].get(name, x["heard"]["names"])) == plain(x["right"])
                key = ("right" if exact else "wrong") + (" ok" if c == x["want"] else " nothing" if c == "nothing" else " other")
                T[key] = T.get(key, 0) + 1
            print(f"{name:22}{how:8}", dict(sorted(T.items())))
    for h in ("names", "none", "names+words", "words"):
        N = [x for x in rows if x["part"] == "names"]; print("names heard right,", h, {how: sum(plain(x["right"]) in plain(x["heard"][h]) for x in N if x["how"] == how) for how in ("clean", "noisy")}, "of 80 each")
    if part == "a":
        for x in Q:
            if C(x["heard"]["names"]) != x["want"]: print(x["id"], x["how"], x.get("kind", ""), "|", x["right"], "|", x["heard"]["names"], "|", C(x["heard"]["names"]), "| again:", {k: [t, C(t)] for k, t in x.get("again", {}).items()}, "| repair:", [[t, C(t)] for t in x.get("repair", [])])

if __name__ == "__main__": globals()[sys.argv[1]](*sys.argv[2:])
