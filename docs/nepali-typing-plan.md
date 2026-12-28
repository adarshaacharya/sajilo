# Nepali typing: words, not just letters — plan

Status: all three steps built and tried in the desktop app on macOS (29 December
2026). Not yet tried on Windows or Linux.

How step 2 settled: a pick changes the word clicked and becomes the spelling
for that word from then on, in the typing tool and in Notes. Other uses of the
word in the same text follow it, except ones already picked by hand. `ma` and
`pani` change only where clicked, since their sentence decides them. Picking
the usual spelling again forgets the word.

How step 3 settled: a click on a word turned since the note was opened, or
⌘. / Ctrl+. with the cursor by it, opens the menu while Nepali typing is on.
The cursor stays in the note and typing on closes the menu. A note is plain
text, so words from before it was opened offer nothing.

What step 1 measured: 98.9% of words right first time on `everyday.tsv`, which
the lists were tuned on, and 96.5% on `held-out.tsv`, which they were not. Both
were written by one hand and total 345 words, so real use will score lower.

Changed from the plan while building: the chat list is entirely our own, with
nothing taken from NepType's; verb forms are made from a list of stems; and
`ma` and `pani` look at the word before them.

## Why

Today `crates/sajilo-core/src/tools/nepali.rs` turns letters into letters. It
only gives the right word when the typist knows the scheme:

| Typed | Today | Wanted |
|---|---|---|
| `janchu` | जन्चु | जान्छु |
| `ramro` | रम्रो | राम्रो |
| `khana` | खन | खाना |
| `office` | ओफ्फिचे | office |
| `pani` | पनि, no other choice | पनि, with पानी one click away |

People type Nepali the way they chat. The tool should read that.

## What we build

Our own engine in `sajilo-core`, offline, the same on macOS, Windows and Linux.
It improves the typing tool, Notes and quick note together.

Not in this plan: a keyboard that types into other apps. That needs a separate
native input method for each system, with its own installer and signing.

## How a word is read

In order; the first that answers wins, and the rest become suggestions.

1. **The user's own pick** for this spelling, if they chose one before.
2. **Exact scheme.** A capital after the first letter, or `~`, means the typist
   is spelling it out (`paTak`, `chaa~d`). Letter rules only, as today.
3. **Chat list.** Hand-written spellings of everyday words: `cha` छ,
   `tapai` तपाईं, `bhetau` भेटौँ.
4. **English word**, when "Keep English" is on: left as typed. Words that are
   both (`din`, `man`, `ram`) are on a short list that reads as Nepali.
5. **Nepali word list, by sound.** The typed word and every listed word are
   reduced to the same rough sound (`chh`/`ch`, `T`/`t`, `sh`/`s`, long and
   short vowels and the silent `a` all fold together). Words that match are
   ordered by how common they are.
6. **Letter rules**, as today. They always answer, so nothing is ever blank.

No AI model and no network.

## What a quick trial showed

A throwaway version of step 5 alone, against 1,808 everyday chat spellings
from NepType's MIT-licensed list:

| | Right first time | Right in top 5 |
|---|---|---|
| Letter rules today | 14% | – |
| Sound matching alone | 35% | 43% |

- Only 66% of the wanted words were in the word list at all. It comes from
  Wikipedia, which is formal and lacks chat verbs. So the chat list (step 3)
  matters as much as the matching.
- That set leans towards words people reported as wrong, so everyday text
  should score higher. It is a yardstick, not a forecast.
- `janchu`, `ramro`, `malai`, `garna` and `nepal` came out right. `khana` gave
  खान before खाना, and `bhetau` found nothing. The chat list fixes both.

## Word data

New folder `data/typing/`, built into the binary, with a README giving each
source and licence.

| File | Source | Licence |
|---|---|---|
| `nepali-words.tsv` | 20,000 most common words on Nepali Wikipedia | CC BY-SA 4.0: credit it, and keep the list itself under that licence |
| `chat-spellings.tsv`, `everyday-words.txt`, `verbs.txt` | our own | ours |
| `english-words.txt` | SCOWL common words | permissive: keep the notice |
| `both-languages.txt` | our own | ours |

- 20,000 words is about 420 KB and covers 89% of the words on Nepali Wikipedia.
  40,000 would double the size for 5 points more.
- NepType's Aksharantar data and the large index and model built around it are
  **not used**. Their own notices say the Aksharantar rights are unresolved.
- NepType's engine code is not used either. Its dictionary pack is 287 MB
  unpacked, far too heavy for a tray app.
- We should build the Wikipedia list ourselves from the public dump, with a
  small script in the repo, so its origin is clear.

## What the user sees

**Typing tool**
- The Nepali text stays where it is. Clicking a word opens its other spellings,
  with the typed English last. Picking one changes that word and is remembered.
- One switch, **Keep English words**, on by default.
- The letter guide stays, folded, for exact spelling.

**Notes and quick note**
- Same typing, better first answer. English words stay English.
- In the note editor, clicking a just-turned word offers its other spellings.
  Quick note stays one plain line, with no suggestions.

**Rashifal search**
- Stays on letter rules. It needs a name's first sound, and a person called
  "Rose" must not be kept as English.

## Code

- `sajilo-core/src/tools/typing/`: `sound.rs` (folding), `words.rs` (lists and
  index, built once on first use), `mod.rs` (the order above). `nepali.rs`
  stays as the letter rules.
- One new command, `typing_read(text, keep_english, here)`, returns the text as
  pieces: what was typed, what it became, and its other spellings. The
  frontend only draws them.
- `notes_transliterate` keeps its shape and uses the new engine. Rashifal gets
  its own call to the letter rules.
- Remembered picks live in a small SQLite table on the device, newest 500, with
  "Forget chosen spellings" in Settings › System. They are never sent anywhere.

## Steps

1. **Engine and data.** Lists, sound matching, chat list, Keep English. Typing
   tool and Notes improve with no new screens.
2. **Suggestions in the typing tool.** Click a word, pick, remember.
3. **Suggestions in the note editor.**

Each step is useful alone and can ship alone.

## Done when

- Every row in the table at the top gives the wanted result.
- A test file of at least 300 everyday sentences and words, written by us and
  not copied from the chat list, passes 85% right first time and 95% in the
  top 5. The numbers are a target; step 1 reports the real ones.
- Existing exact-scheme tests still pass unchanged.
- A word is read in under 5 ms, and the first use adds no visible pause.
- The binary grows by less than 1.5 MB.
- Both themes and all three systems are checked for steps 2 and 3.

## Risks

- **Wrong guesses in Notes.** Text changes as you type, so a bad guess is more
  annoying than in the tool. Undo must bring back the typed word in one press.
- **Words in both languages.** `man` or `pet` will sometimes go the wrong way.
  Suggestions in step 2 are the fix.
- **The chat list is hand work.** It decides quality and needs a Nepali
  speaker's eye.
