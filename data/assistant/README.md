# What the assistant's model is told

| File | What |
|---|---|
| `instructions.txt` | The system text, exactly as in the model's training. No newline at the end: it would be sent too |
| `tools.json` | Every action the model can name, one a line, in the order of its training |

**These belong to the model, not to the app.** The model learned to choose by
reading exactly these words, so a better wording here makes it worse. Change
them only together with a model that was trained or tested on the new words.
`assistant::model::asking` has a test that pins what is sent.

An action here is not a promise that Sajilo does it by itself. What each one
comes to is in `apps/desktop/src-tauri/src/assistant/model/reading.rs`: an
answer, a card that waits for a yes, or the page where the user can do it. A
test there fails when an action in this list comes to nothing.
