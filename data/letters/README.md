# Which words are English

What `crates/sajilo-core/src/letters.rs` holds a spoken sentence against before
it shows a word of it in English letters ("मिटिङ" → "meeting"). Built into the
binary.

| File | What | Source and licence |
|---|---|---|
| `nepali-words.txt` | 2,988 Nepali words that are never changed: each stands 10 times or more in the sentences of Google's Nepali recordings, counted without endings and without the English words in them | [OpenSLR 54](https://www.openslr.org/54/), copyright 2016, 2017, 2018 Google, Inc. The list is under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); that covers the list, not the app. |
| `rude-words.txt` | 81 English words that never take the place of a Nepali one | [SCOWL](http://wordlist.aspell.net/) 2020.12.07, its `profane` and `offensive` lists. See `../typing/SCOWL-COPYRIGHT.txt`. |

What counts as a common English word is in `../typing/`: `english-words.txt` and
`english-extra.txt`.

These lists, the limits in the code and the way it compares sounds belong
together. They were measured on 1,646 recordings that the limits weren't chosen
with: 147 of 201 English words that the model had never seen came out right and
161 of 212 everyday ones, and 10 of 1,000 sentences with no English in them were
changed. The English list was picked after that test had been looked at, so the
numbers may be a little kind to it. Whoever changes any of this has to measure
again. No Nepali reader has checked the counts yet.

`fixtures/assistant/letters.jsonl` has 68 sentences with what the models made of
them, to test the code: 60 from the same recordings, under the same licence, and
8 made up.
