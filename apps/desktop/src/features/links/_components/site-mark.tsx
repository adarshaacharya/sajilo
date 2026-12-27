import type { Mark } from "../../notes/_lib/link-label";

/** A site's mark, or two links of a chain for a site without one. Drawn from
 * what ships with the app: nothing is fetched to show a link. */
export function SiteMark({ mark, className }: { mark: Mark | null; className?: string }) {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" className={className}>
      {mark ? (
        <path d={mark.path} fill="currentColor" />
      ) : (
        <path
          d="M10 14a4.5 4.5 0 0 0 6.4 0l3-3a4.5 4.5 0 0 0-6.4-6.4l-1.2 1.2M14 10a4.5 4.5 0 0 0-6.4 0l-3 3a4.5 4.5 0 0 0 6.4 6.4l1.2-1.2"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.2"
          strokeLinecap="round"
        />
      )}
    </svg>
  );
}
