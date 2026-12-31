/** The hills, drawn from left to right. */
const RIDGE = "M2 25 L13 12 L19 18 L30 3 L38 14 L42 10 L50 25";

/**
 * In an answer's place while it is being fetched: what is being looked at, and
 * a light going along a ridge. An answer that is there at once never shows it.
 */
export function Checking({ about, doing }: { about?: string; doing: string }) {
  return (
    <section aria-live="polite" aria-busy="true">
      {about && <p className="text-text-secondary">{about}</p>}
      <p className="flex h-[42px] animate-[assistant-fade_200ms_ease-out_300ms_backwards] items-center gap-3 text-text-secondary">
        <svg
          viewBox="0 0 52 28"
          className="w-[52px] shrink-0 overflow-visible"
          fill="none"
          stroke="currentColor"
          strokeWidth={2.5}
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d={RIDGE} opacity={0.22} />
          <path d={RIDGE} pathLength={100} className="assistant__light" />
        </svg>
        {doing}
      </p>
    </section>
  );
}
