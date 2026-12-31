import { MODELS_URL, openExternalLink } from "../../../shared/lib/external-link";
import { useWords } from "../_lib/use-words";

/** The models behind the assistant, by name and mark. Opens their page. */
export function PoweredBy() {
  const { t } = useWords();
  const [before, after] = t("assistant.powered-by").split("{models}");
  return (
    <p className="-mb-1 pt-1 text-center text-[11px] text-text-muted">
      {/* All of the line, so that it is easy to hit. */}
      <button
        type="button"
        className="group rounded-md px-2 py-1 transition-colors duration-120 hover:text-text-secondary focus-visible:outline-2 focus-visible:outline-accent-mark"
        onClick={() => void openExternalLink(MODELS_URL)}
      >
        {before}
        <span className="mx-0.5 font-semibold text-accent underline decoration-current/35 underline-offset-[3px] group-hover:decoration-current">
          <Karnali />
        </span>
        {after}
      </button>
    </p>
  );
}

/** A name, and so the same in both languages. */
function Karnali() {
  return (
    <>
      <svg
        viewBox="40 40 432 432"
        className="mr-1 inline size-[1em] align-[-0.125em]"
        aria-hidden="true"
      >
        <path
          fill="currentColor"
          d="M68 64H160V448H68ZM348 64H420C420 192 290 164 290 232C290 295 448 314 448 448H292C292 370 194 349 194 236C194 104 348 134 348 64Z"
        />
      </svg>
      Karnali
    </>
  );
}
