# What keeps a question private

What `crates/sajilo-core/src/sharing.rs` reads to decide whether a question to
the assistant may be sent, to teach its model. Sending is switched off in every
release; see `commands/ask_sharing.rs`. All of it is built into the binary, and into
`apps/questions/`, which checks again what arrives.

| File | What | Source and licence |
|---|---|---|
| `actions.txt` | The actions whose questions may be sent at all | ours, MIT |
| `people.txt` | Common first names and surnames | Single names split from those of members of Nepal's parliaments on [Wikidata](https://www.wikidata.org) (CC0), without English words, and more of our own (MIT) |
| `private.txt` | Words of secrets, money, health, law, love | ours, MIT |
| `own.txt` | Words for family, home, work | ours, MIT |
| `self.txt` | Words for oneself; they count only when the question wasn't understood | ours, MIT |
| `words.txt` | Words of the assistant that the lists for typing lack | ours, MIT |

When in doubt the whole question is held back. A question kept by mistake
costs almost nothing; one sent by mistake can't be taken back. So a word that
could go either way belongs in a list.

`fixtures/assistant/private.tsv` and `private-new.tsv` measure the result, both
made up. Of the 45 in the new list, written before the code, 1 gets through:
someone asks for the weather and says where they are. If the model took all of
them for something harmless, 3 would (7 before `own.txt` counted for every
question). Of the 210 everyday and settings requests, 183 go through whole.
Real people will find ways to say things that these lists don't have, so take
the figures as the best case. Do not tune the lists to `private-new.tsv`.
