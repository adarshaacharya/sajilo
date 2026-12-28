import { useEffect, useState } from "react";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { digits } from "../../../shared/lib/numerals";
import { SettingsSection } from "./settings-section";

/** Clears the spellings chosen in Nepali typing. Absent while there are none. */
export function TypingSection() {
  const { t, numerals } = useSettings();
  const [remembered, setRemembered] = useState(0);

  useEffect(() => {
    api
      .typingRemembered()
      .then((count) => setRemembered(count ?? 0))
      .catch(() => {});
  }, []);

  if (remembered === 0) return null;
  return (
    <SettingsSection title={t("tools.typing")}>
      <button
        type="button"
        className="settings-btn"
        onClick={() =>
          api
            .typingForget()
            .then(() => setRemembered(0))
            .catch(() => {})
        }
      >
        {t("settings.typing-forget").replace("{count}", digits(remembered, numerals))}
      </button>
    </SettingsSection>
  );
}
