/**
 * Sajilo's own voice on the site's page: what the app would say, by the voice
 * the app downloads (the woman's), recorded with `scripts/record-voice.ts`.
 *
 * The date and the time are in what is said, so a whole answer can't be one
 * recording. It is put together of pieces that end where a speaker pauses.
 */

/** Where one piece ends and the next begins, and how long is waited there. */
const PAUSES = [
  [/।$/, 0.28],
  [/गते,$/, 0.04],
  [/बजेर$/, 0.02],
] as const;

export const piecesOf = (text: string): string[] =>
  text.split(/(?<=।|गते,|बजेर)\s+/).filter(Boolean);

/** A piece's file, named after its words (FNV-1a). */
export function fileOf(piece: string): string {
  let hash = 0x811c9dc5;
  for (const byte of new TextEncoder().encode(piece)) {
    hash = Math.imul(hash ^ byte, 0x01000193) >>> 0;
  }
  return `${hash.toString(16).padStart(8, "0")}.mp3`;
}

export const VOICE_RATE = 22_050;
const HEADER_BYTES = 44;
const STEP_SECONDS = 0.06;

async function sounding(piece: string): Promise<Float32Array> {
  const response = await fetch(`/assets/voices/sajilo/${fileOf(piece)}`);
  if (!response.ok) throw new Error(`Not recorded: ${piece}`);
  const reader = new OfflineAudioContext(1, 1, VOICE_RATE);
  return (await reader.decodeAudioData(await response.arrayBuffer())).getChannelData(0);
}

/** `text` said, as the WAV file the app's own voice would have made. */
export async function said(text: string): Promise<ArrayBuffer> {
  const pieces = piecesOf(text);
  const sounds = await Promise.all(pieces.map(sounding));
  const waits = pieces.map((piece, at) =>
    at === pieces.length - 1 ? 0 : (PAUSES.find(([end]) => end.test(piece))?.[1] ?? 0),
  );
  const starts: number[] = [];
  let length = 0;
  sounds.forEach((sound, at) => {
    starts.push(length);
    length += sound.length + Math.round((waits[at] ?? 0) * VOICE_RATE);
  });
  const file = new ArrayBuffer(HEADER_BYTES + length * 2);
  const view = new DataView(file);
  const write = (at: number, letters: string) =>
    [...letters].forEach((letter, i) => view.setUint8(at + i, letter.charCodeAt(0)));
  write(0, "RIFF");
  view.setUint32(4, 36 + length * 2, true);
  write(8, "WAVEfmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, VOICE_RATE, true);
  view.setUint32(28, VOICE_RATE * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  write(36, "data");
  view.setUint32(40, length * 2, true);
  sounds.forEach((sound, at) => {
    sound.forEach((value, i) => {
      const whole = Math.round(Math.max(-1, Math.min(1, value)) * 32_767);
      view.setInt16(HEADER_BYTES + ((starts[at] ?? 0) + i) * 2, whole, true);
    });
  });
  return file;
}

/** How loud such a file is from step to step, 0 to 1. */
function loudnessOf(file: ArrayBuffer): number[] {
  const samples = new Int16Array(file, HEADER_BYTES);
  const step = Math.round(STEP_SECONDS * VOICE_RATE);
  const steps: number[] = [];
  for (let at = 0; at < samples.length; at += step) {
    const part = samples.subarray(at, at + step);
    steps.push(Math.sqrt(part.reduce((sum, value) => sum + value * value, 0) / part.length));
  }
  const most = Math.max(1, ...steps);
  return steps.map((loud) => loud / most);
}

export type ToPlay = { sound: string; loudness: number[] };

/** Stands in for the window's `Audio`: a browser lets a sound play only where
 * it was pressed for, and that press was on the page around this frame. So
 * the page plays it, and tells when it is over. */
export function playOnThePage(play: (what: ToPlay) => void, stop: () => void): () => void {
  let now: OnThePage | null = null;
  class OnThePage {
    onended: (() => void) | null = null;
    onpause: (() => void) | null = null;
    onerror: (() => void) | null = null;
    error = null;
    constructor(readonly address: string) {}
    async play() {
      now = this;
      const file = await (await fetch(this.address)).arrayBuffer();
      // Stopped before it began.
      if (now === this) play({ sound: this.address, loudness: loudnessOf(file) });
    }
    pause() {
      if (now !== this) return;
      now = null;
      stop();
      this.onpause?.();
    }
  }
  window.Audio = OnThePage as unknown as typeof Audio;
  return () => {
    const over = now;
    now = null;
    over?.onended?.();
  };
}
