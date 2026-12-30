import { openExternalLink, TERMS_URL } from "../../../shared/lib/external-link";
import { useWords } from "../_lib/use-words";

/** What pressing the button under it agrees to. */
export function Agree() {
  const { t } = useWords();
  const [before, after] = t("assistant.agree").split("{terms}");
  return (
    <p className="mb-2.5 text-center text-[12px] leading-5 text-text-secondary">
      {before}
      <button
        type="button"
        className="underline underline-offset-2 hover:text-accent"
        onClick={() => openExternalLink(TERMS_URL)}
      >
        {t("assistant.terms")}
      </button>
      {after}
    </p>
  );
}
