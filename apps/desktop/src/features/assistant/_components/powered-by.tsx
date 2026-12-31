import { MODELS_URL, openExternalLink } from "../../../shared/lib/external-link";
import { useWords } from "../_lib/use-words";

/** The models behind the assistant, by name and mark. */
export function PoweredBy() {
  const { t } = useWords();
  const [before, after] = t("assistant.powered-by").split("{models}");
  const looks = "mx-0.5 font-semibold text-text-secondary";
  return (
    <p className="pt-2 text-center text-[11px] text-text-muted">
      {before}
      {MODELS_URL ? (
        <button
          type="button"
          className={`${looks} underline-offset-2 hover:underline`}
          onClick={() => MODELS_URL && openExternalLink(MODELS_URL)}
        >
          <Karnali />
        </button>
      ) : (
        <span className={looks}>
          <Karnali />
        </span>
      )}
      {after}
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
