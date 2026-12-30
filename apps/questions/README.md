# Questions to the assistant

A Cloudflare Worker that is to receive, once a day, the questions people asked
the assistant, to teach its model. **It isn't deployed, it has no database, and
Sajilo doesn't send anything to it.** That waits for a privacy page and a terms
page that say so.

It is apart from `apps/telemetry/` on purpose: another database, and a random
id of its own, so questions can't be joined to the usage counts.

## What it does

| | |
|---|---|
| `POST /v1/questions` | Stores a day's batch, 50 questions at most. The shape is in `src/batch.ts` |
| `POST /v1/forget` | `{"sender": "…"}` deletes all that id ever sent |
| Every night | Deletes a week as soon as a day of it is two years old |

Nothing can be read through it, and nothing that arrives is logged.

The app has already held back what is private (`sajilo_core::sharing`). Each
question is looked at a second time here, over the same lists in
`data/sharing/`: an old Sajilo has old lists, and anyone can send anything to an
open address. What fails is thrown away and only counted, in `weeks.held`. If
that grows, the app's check is missing something. By itself, taking every
question for a harmless kind, this second look stops all 40 private questions
in `fixtures/assistant/private.tsv` and 41 of 45 in `private-new.tsv`.

Only the week is stored, never the day, the time, the country or the address a
batch came from.

| Answer | What the app should do |
|---|---|
| 204 | Forget the batch. Also when it was stored before, so a lost answer is no harm |
| 429, 5xx | Keep it and try the next day with the same `batch` id |
| 400, 413, 422 | Throw it away; it will never be accepted |

After `forget` the app has to take a new id and drop what waits, or a batch on
its way would bring the old one back.

## Known limits

- The address will be in the open source, so rubbish can be sent. One id can
  store 200 questions a week, and everyone together 20,000. Someone set on it can
  use up the week, and then real questions wait. It is the price of keeping no
  IP address. Read every row before training on it.
- Cloudflare can [bring a D1 database back to any minute of the last 7
  days](https://developers.cloudflare.com/d1/reference/time-travel/) on the free
  plan, so what is deleted here is gone for good only a week later. The privacy
  page has to say that.
- Take a fresh copy for each training. A copy kept from before still has what
  people have since deleted.

## Checks

```bash
bun install
bun run check   # types
bun test        # rules, limits and deleting, on a database on this computer
bun run dev     # the whole Worker on this computer
```

## Turning it on

Not before the privacy and terms pages are live. Then once: `bunx wrangler d1
create sajilo-questions`, its `database_id` into `wrangler.jsonc`, `bunx wrangler
d1 migrations apply sajilo-questions --remote`, and `bunx wrangler deploy`.
