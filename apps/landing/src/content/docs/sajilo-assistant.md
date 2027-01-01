---
title: Sajilo Assistant
description: Just ask, in Nepali, English or both together. How to get Sajilo Assistant, open it from any app, and what you can ask it.
section: features
order: 1.5
assistant: true
tryAsking:
  - aaja kati gate ho
  - bholi 5 baje aama lai phone garnu xa
  - holi kaile ho
also: [ask, ai, voice, microphone, speak, chatbot, karnali, language model]
---

**Sajilo Assistant** is an AI assistant for Nepali and English that runs on your own computer. Type or say what you want, the way you'd say it to a friend. It tells you the date, the price of gold or tomorrow's weather, and it can save a reminder or play the radio for you.

It's powered by [Karnali](https://karnali.adarsha.dev), our open-weight models that understand Nepali. [Karnali Transcribe](https://karnali.adarsha.dev/transcribe) writes down what you say, and [Karnali Action](https://karnali.adarsha.dev/action) picks what to do. Both are free, and anyone can build them into their own app.

The AI runs on your computer, but your questions are also used to train it: see [what it shares](#what-it-shares).

## Get it

It's an optional download. The rest of Sajilo works without it.

1. Open **Settings › System › Sajilo Assistant**.
2. Press **Download Sajilo Assistant**. It's about **2.5 GB**. Only want to type? Press the small options button beside it first and switch off speaking and hearing: then it's **2 GB**.
3. Keep using Sajilo while it downloads. **Today** tells you when it's ready.

### What your computer needs

The assistant needs at least:

- **macOS 13.3**, **Windows 10** (version 2004) or **Ubuntu 22.04**, or newer
- **8 GB** of RAM
- **3 GB** of free disk space

It can use about 3 GB of RAM while you use it, and gives it back after about 5 minutes without a question. Sajilo without the assistant needs much less.

## Open it from any app

| | Press |
|---|---|
| **macOS** | <kbd>Option</kbd> <kbd>Shift</kbd> <kbd>Space</kbd> |
| **Windows and Linux** | <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>Space</kbd> |

Or click its icon at the top of Sajilo.

- **To type:** write your question and press <kbd>Enter</kbd>.
- **To speak:** press the shortcut again, or the microphone. Stop talking when you're done.

What you ask aloud is also answered aloud, in Nepali. What you type is answered only on the screen.

## Things to ask

| Ask | You get |
|---|---|
| “aaja kati gate ho” | Today's date |
| “holi kaile ho” | When the festival is |
| “aaja sun ko bhau kati cha” | The price of gold |
| “nabil ko share price” | The share's price |
| “भोलि पानी पर्छ” | Tomorrow's weather |
| “qatar ma ahile kati bajyo” | The time in Qatar |
| “bijuli ko bill kati aayo” | Your electricity bill, once it's in [Bills](/docs/bills) |
| “police ko number” | The phone number |

It can also do things:

| Say | What happens |
|---|---|
| “bhare 7 baje ausadhi khana samjhau” | A reminder for 7 this evening |
| “dentist lai parsi sara” | Moves your Dentist plan to the day after tomorrow |
| “nabil 520 pugyo bhane khabar gara” | An alert when the share reaches Rs 520 |
| “radio kantipur bajau” | Plays the station |
| “dark mode on gara” | Turns Sajilo dark |

You can ask for two things at once: “aaja kati gate ho ani kathmandu ko mausam kasto cha”.

It knows only what's in Sajilo. It doesn't chat, answer general questions or control other apps. Prices, weather and news need the internet.

## It asks before it saves

Before Sajilo Assistant saves, changes or removes anything, it shows you a card. **Read the day and the time**, because it can misunderstand you. Then press the button to say yes, or <kbd>Esc</kbd> to leave everything as it was.

Changed your mind? Press **Undo** right after.

Only things that save nothing, like playing the radio or starting the stopwatch, happen at once.

## Voice, shortcut and updates

All of it is in **Settings › System › Sajilo Assistant**:

- **Voice:** a man or a woman. Press one to hear it.
- **Shortcut:** choose other keys, or none.
- **English words in English letters:** when you speak, writes “office मा meeting”, not “अफिसमा मिटिङ”. It can get a word wrong.
- **Downloads:** what's on your computer, and **Get better versions by itself**. Small updates come on their own; a large one asks you first.

## What it shares

It works out what you want on your own computer. **The questions you ask are also sent to us, and so is the recording when you speak**, to train the models behind it. There is no switch for this.

Questions that look private are left out, but that check can miss something. **Don't put passwords or card numbers in a question.** The [privacy policy](/privacy#assistant) says what is sent and how long it's kept.

## Remove it

In **Settings › System › Sajilo Assistant**, open **Downloads** and press **Remove everything**. Nothing more is sent, and your notes and plans stay.

Uninstalling Sajilo? Do this first, or the downloads can stay on your disk.

## If something goes wrong

<details>
<summary>The shortcut does nothing</summary>

Another app may use the same keys. Choose others in **Settings › System › Sajilo Assistant**.

On Linux with Wayland, add a shortcut in your system's keyboard settings that runs:

```bash
sajilo-desktop --ask
```

</details>

<details>
<summary>It doesn't hear me</summary>

Check that your microphone is on and that Sajilo is allowed to use it: on a Mac in **System Settings › Privacy & Security › Microphone**, on Windows in **Settings › Privacy & security › Microphone**. A Mac may ask again after Sajilo updates.

You can always type instead.

</details>

<details>
<summary>It misunderstood me</summary>

Click your words at the top, put them right and press <kbd>Enter</kbd>. When you speak, talk a little slower. Short and plain works best.

</details>

<details>
<summary>The first answer is slow</summary>

It's getting ready, and the first time takes longer. The next answers are faster.

</details>
