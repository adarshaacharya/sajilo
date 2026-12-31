# Questions to the assistant

A Cloudflare Worker that receives, once a day, the questions people asked the
assistant, and the voice they asked with, to teach its models. It has been on
since 31 December 2026, at `https://sajilo-questions.adarshx.workers.dev`. The
app sends to it from 1.0.0, and the privacy and terms pages say so.

It is apart from `apps/telemetry/` on purpose: another database, and a random
id of its own, so questions can't be joined to the usage counts.

## What it does

| | |
|---|---|
| `POST /v1/questions` | Stores a day's batch, 50 questions at most. The shape is in `src/batch.ts` |
| `POST /v1/clip` | Stores the voice behind one stored question: Opus in Ogg, 15 seconds and 64 KB at most, with `x-clip: sender/batch/position` |
| `POST /v1/forget` | `{"sender": "…"}` deletes all that id ever sent |
| Every night | Deletes a week as soon as a day of it is two years old, its voices after one year |

Nothing can be read through it, and nothing that arrives is logged.

The app has already held back what is private (`sajilo_core::sharing`). Each
question is looked at a second time here, over the same lists in
`data/sharing/`: an old Sajilo has old lists, and anyone can send anything to an
open address. What fails is thrown away and only counted, in `weeks.held`. If
that grows, the app's check is missing something. By itself, taking every
question for a harmless kind, this second look stops all 40 private questions
in `fixtures/assistant/private.tsv` and 41 of 45 in `private-new.tsv`.

A clip is taken only when its question is already here, was spoken, was
understood and has no gap. So the app sends the batch first, then the clips.
What was heard is checked, not the sound: a name that was misheard, or someone
talking in the background, is still in the clip. Listen to each before
training on it.

Voices are in the database and not in a file store (R2), which would keep the
minute each file arrived and could keep a voice whose question was deleted.

Only the week is stored, never the day, the time, the country or the address a
batch came from.

| Answer | What the app should do |
|---|---|
| 204 | Forget the batch. Also when it was stored before, so a lost answer is no harm |
| 404, for a clip | Throw it away; its question was not kept |
| 429 | Keep it and try the next day with the same `batch` id |
| 5xx, or none | Keep it and try the next hour, the same |
| 400, 413, 422 | Throw it away; it will never be accepted |

Nothing in the app calls `forget`. It is there for someone who writes to ask,
with the id from "Copy my ID" in the assistant's settings. Before 1.0.1 it is
only in `questions/waiting.json` on their computer. If the app ever does
call it, it has to take a new id and drop what waits, or a batch on its way
would bring the old one back.

## Known limits

- The address will be in the open source, so rubbish can be sent. One id can
  store 200 questions a week, and everyone together 20,000 and 8 MB of voice. Someone set on it can
  use up the week, and then real questions wait. It is the price of keeping no
  IP address. Read every row before training on it.
- Cloudflare can [bring a D1 database back to any minute of the last 7
  days](https://developers.cloudflare.com/d1/reference/time-travel/) on the free
  plan, so what is deleted here is gone for good only a week later. The privacy
  page says that. On the paid plan it is 30 days and can't be made shorter, so
  the page has to change before the plan does.
- Take a fresh copy for each training. A copy kept from before still has what
  people have since deleted.

## Checks

```bash
bun install
bun run check   # types
bun test        # rules, limits and deleting, on a database on this computer
bun run dev     # the whole Worker on this computer
```

With that last one running, from the root of the repo:

```bash
export SAJILO_QUESTIONS_SERVER=http://localhost:8787
# keeps and sends two made-up questions with a clip each
cargo test -p sajilo-desktop --features speech --lib -- --ignored a_day_with_a_real_server
# or by hand: ask, close the window, start the app again
cd apps/desktop && bun run tauri dev
```

Only a development build reads that variable.

## Running it

Everything here needs a sign-in to the Cloudflare account (`bunx wrangler
login`). There is no other way to read what is stored.

```bash
# read the latest questions
bunx wrangler d1 execute sajilo-questions --remote \
  --command "SELECT * FROM questions ORDER BY week DESC LIMIT 50"

# listen to one clip
bunx wrangler d1 execute sajilo-questions --remote --json \
  --command "SELECT hex(sound) AS sound FROM clips WHERE sender = '…' AND batch = '…' AND position = 0" \
  | jq -r '.[0].results[0].sound' | xxd -r -p > clip.ogg

# delete all that one person sent
curl -d '{"sender": "…"}' https://sajilo-questions.adarshx.workers.dev/v1/forget

# after a change here
bunx wrangler d1 migrations apply sajilo-questions --remote
bunx wrangler deploy
```

What is read or saved from it is private: keep it out of this repo.

**To turn it off**, set `workers_dev` to `false` in `wrangler.jsonc` and deploy,
or switch the workers.dev address off in the dashboard, under the Worker's
Settings › Domains & Routes. Nothing arrives any more, what is stored stays, and
the nightly deleting goes on. Don't delete the Worker for this: that would stop
the deleting too. While it is off, `forget` is off as well.

It costs nothing: the account is on the free plan, where Cloudflare
[refuses what is over the limits](https://developers.cloudflare.com/d1/platform/pricing/)
and doesn't charge for it. Those limits are shared with the account's other
Workers.
