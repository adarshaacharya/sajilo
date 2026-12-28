import { useEffect, useState } from "react";
import { DhakaStrip } from "../../../shared/components/dhaka-strip";
import { useSettings } from "../../../shared/context/settings-context";
import { openExternalLink } from "../../../shared/lib/external-link";
import { api } from "../../../shared/lib/ipc";
import { digits } from "../../../shared/lib/numerals";

/** eSewa, Khalti and connectIPS in Nepal, cards from anywhere else. */
const MOMO_URL = "https://buymemomo.com/adarsha";

/**
 * The app's one ask, after three weeks of use. The shell decides when it is
 * due and lets it go by itself; either button here ends it for good.
 */
export function MomoAsk() {
  const { t } = useSettings();
  const [days, setDays] = useState<number | null>(null);
  const [answered, setAnswered] = useState(false);

  // Asked again each time the popover comes back, since it is hidden rather
  // than closed. Not through SWR: its saved copy would flash a card already
  // answered the next time Sajilo starts.
  useEffect(() => {
    const load = () =>
      api
        .momoAsk()
        .then(setDays)
        .catch(() => setDays(null));
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, []);

  if (!days || answered) return null;

  const answer = () => {
    setAnswered(true);
    void api.momoAskAnswered().catch(() => {});
  };

  return (
    <section className="surface-card momo-ask">
      <DhakaStrip />
      <div className="flex items-center gap-3 px-3 pt-2.5 pb-[11px]">
        <MomoPlate />
        <div className="min-w-0 flex-1">
          {/* A Nepali sentence in either language, so always Nepali digits. */}
          <p lang="ne" className="text-[14px] font-semibold leading-[1.45]">
            {t("momo.title").replace("{n}", digits(days, "devanagari"))}
          </p>
          <p className="text-[11px] leading-[1.45] text-text-secondary">{t("momo.body")}</p>
          <div className="mt-2 flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => {
                answer();
                void openExternalLink(MOMO_URL);
              }}
              className="settings-btn settings-btn--accent"
            >
              {t("momo.yes")}
            </button>
            <button type="button" onClick={answer} className="momo-ask-no">
              {t("momo.no")}
            </button>
          </div>
        </div>
      </div>
    </section>
  );
}

/** Three momo and their achar on a steel plate, as on the website. */
function MomoPlate() {
  return (
    <svg className="w-[78px] shrink-0" viewBox="0 18 104 47" aria-hidden="true">
      <ellipse cx="52" cy="50" rx="50" ry="14" fill="#8d929c" />
      <ellipse cx="52" cy="47.5" rx="50" ry="14" fill="#d3d6db" />
      <ellipse cx="52" cy="47.5" rx="42" ry="10.5" fill="#b9bdc5" />
      {["13 21", "45 21", "29 26"].map((at) => (
        <g key={at} transform={`translate(${at})`} strokeLinecap="round" strokeLinejoin="round">
          <path
            d="M0 18C0 9 8 6 13 1.5q1-1.5 2 0C20 6 28 9 28 18c0 5-6 8-14 8S0 23 0 18Z"
            fill="#f6ead5"
            stroke="#b9986a"
            strokeWidth="1.4"
          />
          <path
            d="M13 3C10 8 6 10 4.5 17M13.5 3C12 9 10.5 12 10.5 19M14.5 3c1.5 6 3 9 3 16M15 3c3 5 7 7 8.5 14"
            fill="none"
            stroke="#cfb185"
            strokeWidth="1.3"
          />
        </g>
      ))}
      <path d="M73 40h22c0 9-4 14-11 14s-11-5-11-14Z" fill="#9aa0aa" />
      <ellipse cx="84" cy="40" rx="11" ry="4.2" fill="#d3d6db" />
      <ellipse cx="84" cy="40.3" rx="8.6" ry="2.9" fill="#d9532c" />
    </svg>
  );
}
