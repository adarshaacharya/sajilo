/** Whether something is a short voice clip: Opus in an Ogg file, as the app records it. */

export const MAX_CLIP_BYTES = 65_536;
const MAX_SECONDS = 15;
/** Opus counts at this rate whatever it was recorded at. */
const RATE = 48_000;
/** Page header up to its list of segments. */
const HEADER = 27;

function says(bytes: Uint8Array, at: number, word: string): boolean {
  return [...word].every((letter, i) => bytes[at + i] === letter.charCodeAt(0));
}

/**
 * How long it plays, or `null` when it isn't such a clip from its first byte to
 * its last. The pages are walked, so nothing can be hidden after the sound.
 */
export function clipSeconds(bytes: Uint8Array): number | null {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = 0;
  let preSkip: number | null = null;
  let end = 0n;
  while (at < bytes.length) {
    if (at + HEADER > bytes.length || !says(bytes, at, "OggS")) return null;
    const segments = view.getUint8(at + 26);
    const body = at + HEADER + segments;
    if (body > bytes.length) return null;
    const next = bytes.subarray(at + HEADER, body).reduce((sum, length) => sum + length, body);
    if (next > bytes.length) return null;
    if (preSkip === null) {
      if (next - body < 19 || !says(bytes, body, "OpusHead")) return null;
      preSkip = view.getUint16(body + 10, true);
    }
    // -1 stands for a page on which nothing ends.
    const position = view.getBigInt64(at + 6, true);
    if (position > end) end = position;
    at = next;
  }
  return preSkip === null ? null : (Number(end) - preSkip) / RATE;
}

export function isClip(bytes: Uint8Array): boolean {
  const seconds = clipSeconds(bytes);
  return seconds !== null && seconds > 0 && seconds <= MAX_SECONDS;
}
