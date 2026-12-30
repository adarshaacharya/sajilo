# What the assistant's model is told

| File | What |
|---|---|
| `instructions.txt` | The system text, as in the model's training but for its last sentence, see below. No newline at the end: it would be sent too |
| `tools.json` | Every action the model can name, one a line, in the order of its training, and what was added since |

**These belong to the model, not to the app.** The model learned to choose by
reading exactly these words, so a better wording here makes it worse. Change
them only together with a model that was trained or tested on the new words.
`assistant::model::asking` has a test that pins what is sent.

A downloaded model can bring its own: a release with a `words` file is asked
with those instead of these, see `docs/remote-config.md`. An action that only a
newer Sajilo knows needs a `minApp` in that release.

The last sentence of the instructions is such a change. The training said to
reply `several` when a message holds two different requests. Now Sajilo does
them one after the other, and the same model was tested on the new sentence:
it does no worse on messages that ask for one thing.

Two actions are later than the training, so the model picks them by their
description alone:

- `save_number`. How often it is right is in
  `fixtures/assistant/numbers-new.tsv`, and what it copies is looked for again
  in the request, see `assistant::numbers`.
- `arrange_screen`, for the tab bar and the cards on Today.

`change_setting` was in the training under other words: it now names the
working hours and the user's own sign too, and `get_rashifal` says that it only
reads, so that "mesh rashi lai star gara" isn't taken for a wish to read it. The
wording was chosen with `fixtures/assistant/settings.tsv`; how often it is right on
requests nobody tuned it to is in `settings-new.tsv` beside it. Before keeping a
new wording, ask all the lists again: a word more in one description moves the
answers to requests that have nothing to do with it.

An action here is not a promise that Sajilo does it by itself. What each one
comes to is in `apps/desktop/src-tauri/src/assistant/model/reading.rs`: an
answer, a card that waits for a yes, or the page where the user can do it. A
test there fails when an action in this list comes to nothing. What can be
changed in Sajilo itself, and what it can be changed to, is decided in
`assistant::own`, never by the model.
