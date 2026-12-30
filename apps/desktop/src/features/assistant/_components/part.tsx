import { type ReactNode, useEffect, useMemo, useRef } from "react";
import { Say, Tell, TellEach, type Tells } from "../_lib/use-voice";
import { Alone } from "./copy";

/**
 * One thing a request came to, among the others. Only the newest speaks and
 * tells what it found; the ones above it stay as they are to be read.
 */
export function Part({
  alone,
  say,
  tells,
  children,
}: {
  alone: boolean;
  say: ((sentence: string) => void) | null;
  tells: Tells | null;
  children: ReactNode;
}) {
  const part = useRef<HTMLDivElement>(null);
  // Under others it can begin below the edge of the window.
  // biome-ignore lint/correctness/useExhaustiveDependencies: where it appears
  useEffect(() => {
    if (!alone) part.current?.scrollIntoView({ block: "nearest" });
  }, []);
  const tell = useMemo(() => tells && ((result: string) => tells.found(0, result)), [tells]);
  return (
    <div
      ref={part}
      className="animate-[assistant-in_240ms_ease-out_40ms_both] border-divider px-4 pt-1 pb-3.5 in-data-up:border-b in-data-up:pt-3.5 in-data-up:pb-2.5"
    >
      <Alone value={alone}>
        <Say value={say}>
          <TellEach value={tells}>
            <Tell value={tell}>{children}</Tell>
          </TellEach>
        </Say>
      </Alone>
    </div>
  );
}
