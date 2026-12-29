# Nepali typing word lists

What `crates/sajilo-core/src/tools/typing` reads to turn `ma office janchu`
into `म office जान्छु`. All of it is built into the binary.

| File | What | Source and licence |
|---|---|---|
| `nepali-words.tsv` | The 20,000 most common words on Nepali Wikipedia, with counts | [Nepali Wikipedia](https://ne.wikipedia.org) contributors, dump of 1 December 2026. Made by `scripts/build-nepali-words.py`, which keeps single words and counts only. The list is under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); that covers the list, not the app. |
| `english-words.txt` | English words to leave alone | [SCOWL](http://wordlist.aspell.net/) 2020.12.07, sizes 10–35, small-letter words. See `SCOWL-COPYRIGHT.txt`. |
| `everyday-words.txt` | Spoken words and names an encyclopedia lacks | ours, MIT |
| `verbs.txt` | Verb stems; the engine makes the forms | ours, MIT |
| `chat-spellings.tsv` | Spellings that sound alone would read wrongly | ours, MIT |
| `both-languages.txt` | English words read as Nepali (`din`, `man`) | ours, MIT |
| `english-extra.txt` | Names of services, short forms | ours, MIT |

A word that comes out wrong is usually fixed by adding its Nepali spelling to
`everyday-words.txt`, which covers every way of typing it. Use
`chat-spellings.tsv` only when the sound itself misleads.

`fixtures/typing/` measures the result. Do not tune the lists to
`held-out.tsv`: it is there to show how unseen sentences do.
