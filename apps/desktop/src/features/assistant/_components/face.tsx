import type { Speaker } from "../_lib/use-sample";

/** Who speaks. Drawn here and no emoji: those look different on every system,
 * and some Linux ones have none at all. The man wears a Dhaka topi. */
export function Face({ speaker }: { speaker: Speaker }) {
  return (
    <svg viewBox="0 0 40 40" className="size-8 shrink-0" aria-hidden="true">
      <clipPath id={`face-${speaker}`}>
        <circle cx="20" cy="20" r="20" />
      </clipPath>
      <g clipPath={`url(#face-${speaker})`}>
        <rect width="40" height="40" fill={speaker === "man" ? "#3f5f6e" : "#7a4657"} />
        {speaker === "man" ? (
          <>
            <path d="M5 42c0-8.5 6.5-12 15-12s15 3.5 15 12z" fill="#e8e2d4" />
            <path d="M20 37l-4.5-6.5h9z" fill="#b97f58" />
            <rect x="16.5" y="25" width="7" height="7.5" rx="3" fill="#b97f58" />
            <circle cx="11.7" cy="20.5" r="2" fill="#c98f67" />
            <circle cx="28.3" cy="20.5" r="2" fill="#c98f67" />
            <path d="M12 15h16v6.5a8 8 0 0 1-16 0z" fill="#d39b72" />
            <path d="M11.5 14.5h17v4.2h-1.3l-.8-2.2H13.6l-.8 2.2h-1.3z" fill="#241d1b" />
            <path d="M11 15.5l1.7-8.7c3.8-2.6 11.8-3.3 15.6-.6L29 15.5z" fill="#c4473a" />
            <path d="M11 15.5l.5-2.7h17.3l.2 2.7z" fill="#8f2f28" />
            <path
              d="M15 8.5l1.5 1.7-1.5 1.7-1.5-1.7zM20 7.6l1.5 1.7L20 11l-1.5-1.7zM25 8.1l1.5 1.7-1.5 1.7-1.5-1.7z"
              fill="#f1dfb0"
            />
            <path
              d="M16.3 25q3.7 1.5 7.4 0"
              stroke="#7c3f30"
              strokeWidth="1.3"
              strokeLinecap="round"
              fill="none"
            />
          </>
        ) : (
          <>
            <path
              d="M9.5 20c0-9 4-13.5 10.5-13.5S30.5 11 30.5 20c0 5 .8 9 2.2 12H7.3c1.4-3 2.2-7 2.2-12z"
              fill="#241d1b"
            />
            <path d="M5 42c0-8.5 6.5-12 15-12s15 3.5 15 12z" fill="#d9a441" />
            <path d="M20 35.5l-5-5.3h10z" fill="#bd835c" />
            <rect x="16.7" y="25" width="6.6" height="7" rx="3" fill="#bd835c" />
            <path d="M12.5 16h15v5.5a7.5 7.5 0 0 1-15 0z" fill="#dba67d" />
            <path d="M12 19c0-6 3-9 8-9s8 3 8 9c-2.5-1-6-3-8-6-2 3-5.5 5-8 6z" fill="#241d1b" />
            <circle cx="20" cy="16.3" r="1" fill="#c4473a" />
            <path
              d="M16.5 24.7q3.5 2.4 7 0"
              stroke="#a63d3d"
              strokeWidth="1.5"
              strokeLinecap="round"
              fill="none"
            />
          </>
        )}
        <circle cx="16.7" cy="20.5" r="1.1" fill="#241d1b" />
        <circle cx="23.3" cy="20.5" r="1.1" fill="#241d1b" />
      </g>
    </svg>
  );
}
