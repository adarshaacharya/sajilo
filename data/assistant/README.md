# What the assistant's model is told

| File | What |
|---|---|
| `instructions.txt` | The system text, as in the model's training but for its last sentence, see below. No newline at the end: it would be sent too |
| `tools.json` | Every action the model can name, one a line, in the order of its training |

**These belong to the model, not to the app.** The model learned to choose by
reading exactly these words, so a better wording here makes it worse. Change
them only together with a model that was trained or tested on the new words.
`assistant::model::asking` has a test that pins what is sent.

The last sentence of the instructions is such a change. The training said to
reply `several` when a message holds two different requests. Now Sajilo does
them one after the other, and the same model was tested on the new sentence:
it does no worse on messages that ask for one thing.

An action here is not a promise that Sajilo does it by itself. What each one
comes to is in `apps/desktop/src-tauri/src/assistant/model/reading.rs`: an
answer, a card that waits for a yes, or the page where the user can do it. A
test there fails when an action in this list comes to nothing.
