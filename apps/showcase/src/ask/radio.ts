/**
 * The app's radio with nothing to hear. A page has no business calling a radio
 * station for someone who only scrolled past, so a station here starts, plays
 * and stops as far as the app can tell, in silence.
 */
export const SILENCE = "data:audio/mpeg;base64,";
const TUNES_IN_MS = 700;

export function silenceTheRadio() {
  const playing = new WeakSet<HTMLMediaElement>();
  const media = HTMLMediaElement.prototype;
  Object.defineProperties(media, {
    readyState: { configurable: true, get: () => HTMLMediaElement.HAVE_ENOUGH_DATA },
    paused: {
      configurable: true,
      get(this: HTMLMediaElement) {
        return !playing.has(this);
      },
    },
  });
  media.load = () => {};
  media.play = async function () {
    playing.add(this);
    setTimeout(() => {
      if (playing.has(this)) this.dispatchEvent(new Event("playing"));
    }, TUNES_IN_MS);
  };
  media.pause = function () {
    if (playing.delete(this)) this.dispatchEvent(new Event("pause"));
  };
}
