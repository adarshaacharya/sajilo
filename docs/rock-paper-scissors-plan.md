# Rock paper scissors: plan

Status: built.

## What we build

One more game in Games, under **Play**: you against the computer, first to 3.
Offline, no timer, no accounts, about half a minute a match.

The idea in one line: **two arms over a table, and they really throw.** The
hands pump three times, open together, and the winner knocks the loser back.

## Taken from the reference site, and not

Reference: nothing-but-rockpaperscissors.com.

| There | Here |
|---|---|
| Big illustrated arms seen from above, hard shadows | Yes, drawn by us, with Dhaka-pattern cuffs |
| Each side's past hands on screen, to read the opponent | Yes, the last 4 |
| First to 2 wins, draws replay | First to 3: rounds are quicker here |
| Drag a card up, or tap it twice | One click. Nothing is at stake, so nothing to confirm |
| 20 seconds a round | No timer. Nobody is waiting |
| Sign-in, rating, rankings, friend matches | None |

Colours, art and layout are our own: a deep blue table, not their green felt.

## The match screen

Top to bottom, inside the 380 × 560 popover without scrolling:

1. **Table.** Computer's arm from the top, yours from the bottom. Score as
   three dots a side. Past hands on the right, lost ones dimmed.
2. **One line of words.** "Pick your hand", then the count, then the result
   and why: "You win · Paper covers rock".
3. **Three cards.** Each shows your own hand in that shape, its name, and its
   key. They never move, so you can play without looking down.

The table keeps its blue in both themes, like the Jhandi Burja mat. Everything
around it uses the app's colours.

## One round, about 1.3 seconds

| Time | What happens |
|---|---|
| 0 ms | Click. The card lifts; both hands become fists |
| 0–750 ms | Three pumps, one word each: Rock, Paper, Scissors |
| 750 ms | Both hands open together, fingers unfolding, not swapping pictures |
| 940 ms | Winner lunges, loser is knocked back, a dot fills, the line says why |
| 1200 ms | Cards are ready again. No "next round" button |

- **A pick during the pumps** is ignored, so a double click can't play twice.
- **Draws** have their own moment: two rocks bump fists, two papers high-five,
  two scissors cross. Then throw again.
- **Match point** gets one slower last pump. Nothing else changes speed.
- **Match over** uses the shared `GameOver` card: result, record, play again.

## Controls

- Click a card, or press `1` `2` `3`. Tab and Enter also work.
- Enter plays again after a match, as in the other games.
- Screen readers hear one sentence a round: both hands and the result.
- Reduced motion: no pumps and no lunge. The hands change at once.

## The computer

It **locks its hand before you pick**, in Rust. The screen is told only that a
hand is locked, never which, so it can't cheat and a test proves it.

| Level | How it plays |
|---|---|
| Easy | Has a habit you can spot: often throws the same hand again |
| Medium | Fair chance, a third each. Nobody can beat it over time, or lose to it |
| Hard | Looks for your habits: what you throw after a win, a loss, or the last two hands. Guesses, then plays what beats it |

Hard keeps a random share of its throws, so it can't be baited. A match is only
a few throws, too few to learn from, so it remembers your last 200 on the
device. It will feel only slightly tougher at first and sharpen with play.

When a Hard match ends, one line says what it noticed, only if it is true and
seen often enough: "After losing, you often throw rock."

## Record

Won and lost matches per level, and best run of round wins. Shown on the start
and finish screens only. A match left halfway is kept, so the lobby says
Continue.

## Code

- `sajilo-core/src/games/rps.rs`: rules, levels, habits, saved state. Uses the
  existing `Rng`. No I/O.
- `sajilo-api/src/games.rs`: `RpsView`, without the locked hand.
- `commands/games.rs`: `rps_get`, `rps_new(level)`, `rps_throw(hand)`, saved
  under `games.rps.v1`. The result is saved before the animation starts, so
  closing the popover mid-throw loses nothing.
- `features/games/_components/rps.tsx`, plus `rps-hand.tsx` for the drawn hand:
  one SVG of palm, thumb and four fingers. Table, cards and past hands all use
  it. Animated with `motion`, already in the app.
- Joins the lists: `games.tsx`, `lobby.tsx`, `games-data.ts`, `ipc.ts`,
  `icon.tsx`, both i18n files, the `tab.games.rps` name in `telemetry.rs`.
- Site: a line in the games doc and a recorded state in `showcase-data`.

## Steps

1. **Hand and motion.** Final art for three shapes and the throw, in both
   themes. This decides whether the game feels good, so it comes first.
2. **Engine.** Rules, three levels, saved state, tests.
3. **Whole game.** Start screen, match, draws, finish, record, keyboard,
   reduced motion.
4. **Polish and site.** Check on macOS, Windows and Linux; docs and showcase.

## Done when

- A round takes 1.3 seconds or less from click to ready.
- The match screen fits without scrolling, in English and Nepali.
- Tests show, over 4,000 decided rounds: Medium comes out even against any player;
  Hard clearly beats players who repeat, cycle, or switch after a loss; and
  Hard comes out even against a random player.
- A test shows the view never contains the locked hand.
- Both themes are checked by screenshot, and all three systems by hand.

## Left out

- **Sound.** The other games are silent and people play at work. If wanted, add
  it to all games with one switch.
- **Lizard and Spock, best-of choices, skins.** More to choose, not more fun.

## Name

**Rock Paper Scissors**, and **रक पेपर सिजर** in Nepali: people in Nepal use the
English name, so it is not translated.
