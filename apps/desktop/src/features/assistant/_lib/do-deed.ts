import { radio } from "../../../shared/lib/radio-remote";
import * as stopwatch from "../../../shared/lib/stopwatch";
import type { AssistantDeed } from "../../../types/api/AssistantDeed";
import type { AssistantWatch } from "../../../types/api/AssistantWatch";

const WATCH: Record<AssistantWatch, () => void> = {
  start: stopwatch.start,
  pause: stopwatch.pause,
  lap: stopwatch.lap,
  reset: stopwatch.reset,
};

/** Does what was asked for, at once. How it went shows on `DeedAnswer`. */
export function doDeed(deed: AssistantDeed) {
  switch (deed.kind) {
    case "playRadio":
      return radio.play(deed.slug, deed.name);
    case "stopRadio":
      return radio.stop();
    case "radioVolume":
      return radio.volume(deed.volume);
    case "stopwatch":
      void stopwatch.ready().then(WATCH[deed.action]);
  }
}
