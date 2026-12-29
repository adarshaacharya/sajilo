import { useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { Icon } from "../../../shared/components/icon";
import { Toggle } from "../../../shared/components/toggle";
import { useSettings } from "../../../shared/context/settings-context";
import { DOWNLOAD_URL, STALLED, useUpdater } from "../../../shared/context/updater-context";
import { useAssistant } from "../../../shared/lib/assistant";
import { openExternalLink } from "../../../shared/lib/external-link";
import { api, type NotificationOptions } from "../../../shared/lib/ipc";
import { progressLabel } from "../../../shared/lib/update-progress";
import { useLinkOffer } from "../../../shared/lib/use-link-offer";
import { triggerSetupPreview } from "../../calendar/_components/setup-card";
import { SOURCES } from "../notifications";
import { ContentSection } from "./content-section";
import { SettingsSection } from "./settings-section";
import { ShortcutSection } from "./shortcut-section";
import { TypingSection } from "./typing-section";

export function SystemTab() {
  const { t, numerals } = useSettings();
  const navigate = useNavigate();
  const assistant = useAssistant();
  const {
    enabled: updaterEnabled,
    installKind,
    state: updateState,
    version: updateVersion,
    progress: updateProgress,
    error: updateError,
    checkForUpdates,
    installUpdate,
    restartToUpdate,
  } = useUpdater();
  const [options, setOptions] = useState<NotificationOptions | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [usageInsightsEnabled, setUsageInsightsEnabled] = useState(false);
  const [linkOffer, setLinkOffer] = useLinkOffer();

  useEffect(() => {
    api
      .getNotificationOptions()
      .then(setOptions)
      .catch(() => {});
    api
      .usageInsightsEnabled()
      .then((enabled) => setUsageInsightsEnabled(enabled === true))
      .catch(() => {});
  }, []);

  const reminderSummary = !options
    ? ""
    : options.pausedUntil && new Date(options.pausedUntil) > new Date()
      ? t("notifications.summary-paused")
      : t("notifications.summary")
          .replace("{on}", String(SOURCES.filter((source) => options[source]).length))
          .replace(
            "{style}",
            t(
              options.style === "card"
                ? "notifications.style-card"
                : "notifications.style-notification",
            ),
          );

  const setUsageInsights = (enabled: boolean) => {
    setUsageInsightsEnabled(enabled);
    api.setUsageInsightsEnabled(enabled).catch(() => setUsageInsightsEnabled(!enabled));
  };

  const exportData = async () => {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const path = await save({
      defaultPath: "Sajilo-backup.db",
      filters: [{ name: "Sajilo SQLite backup", extensions: ["db"] }],
    });
    if (!path) return;
    await api.exportBackup(path);
    setMessage(t("settings.export-data"));
  };

  const importData = async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({
      multiple: false,
      filters: [{ name: "Sajilo SQLite backup", extensions: ["db"] }],
    });
    if (typeof path !== "string") return;
    await api.importBackup(path);
    setMessage(t("settings.backup-imported"));
  };

  // The version number is the part of this line a reader is actually looking
  // for, so it is picked out rather than left to dissolve into grey.
  const version = (value: string) => (
    <span className="font-medium tabular-nums text-accent">{value}</span>
  );

  const updateNote = {
    idle: null,
    checking: t("settings.update-checking"),
    "up-to-date": t("settings.update-up-to-date"),
    available: updateVersion ? (
      <>
        {t("settings.update-found")} {version(updateVersion)}
      </>
    ) : (
      t("settings.update-checking")
    ),
    downloading: updateVersion ? (
      <>
        {t("settings.update-available")} {version(updateVersion)}…
        {updateProgress && (
          <span className="tabular-nums"> {progressLabel(updateProgress, t, numerals)}</span>
        )}
      </>
    ) : (
      t("settings.update-checking")
    ),
    installed: t("settings.update-installed"),
    failed:
      updateError === STALLED ? (
        <>
          {t("updater.stalled")}{" "}
          <button
            type="button"
            onClick={() => openExternalLink(DOWNLOAD_URL)}
            className="font-medium text-accent underline-offset-2 hover:underline"
          >
            {t("updater.download-instead")}
          </button>
        </>
      ) : updateError ? (
        `${t("settings.update-failed")} — ${updateError}`
      ) : (
        t("settings.update-failed")
      ),
  }[updateState];

  return (
    <div className="space-y-2.5">
      {updaterEnabled && (
        <SettingsSection title={t("settings.updates")} footnote={updateNote ?? undefined}>
          {updateState === "installed" ? (
            <button
              type="button"
              onClick={() => restartToUpdate()}
              className="settings-btn settings-btn--accent"
            >
              <Icon name="refresh" className="size-3 shrink-0" />
              {t("settings.update-restart")}
            </button>
          ) : updateState === "available" ? (
            <button
              type="button"
              onClick={() => installUpdate()}
              disabled={!updateVersion}
              className="settings-btn settings-btn--accent"
            >
              <Icon name="refresh" className="size-3 shrink-0" />
              {installKind === "manual" ? t("updater.download") : t("settings.install-update")}
            </button>
          ) : (
            <button
              type="button"
              onClick={() => checkForUpdates()}
              disabled={updateState === "checking" || updateState === "downloading"}
              className="settings-btn"
            >
              <Icon name="refresh" className="size-3 shrink-0" />
              {t("settings.check-for-updates")}
            </button>
          )}
        </SettingsSection>
      )}

      <ContentSection />

      <SettingsSection title={t("settings.reminders")}>
        <button
          type="button"
          onClick={() => navigate("/settings/notifications")}
          className="flex w-full items-center justify-between gap-3 text-left"
        >
          <span className="min-w-0">
            <span className="block text-[12px]">{t("screen.notifications")}</span>
            <span className="mt-0.5 block text-[10px] text-text-muted">{reminderSummary}</span>
          </span>
          <Icon name="chevronRight" className="size-3 shrink-0 text-text-muted" />
        </button>
      </SettingsSection>

      <ShortcutSection target="quickNote" />
      {assistant && (
        <SettingsSection title={t("assistant.ask")}>
          <button
            type="button"
            onClick={() => navigate("/settings/assistant")}
            className="flex w-full items-center justify-between gap-3 text-left"
          >
            <span className="text-[12px]">{t("assistant.settings-row")}</span>
            <Icon name="chevronRight" className="size-3 shrink-0 text-text-muted" />
          </button>
        </SettingsSection>
      )}

      <TypingSection />

      <SettingsSection title={t("settings.privacy")}>
        <Toggle
          label={t("settings.usage-insights")}
          note={t("settings.usage-insights-note")}
          checked={usageInsightsEnabled}
          onChange={setUsageInsights}
        />
        {linkOffer !== null && (
          <Toggle
            label={t("settings.link-offer")}
            note={t("settings.link-offer-note")}
            checked={linkOffer}
            onChange={setLinkOffer}
          />
        )}
      </SettingsSection>

      {import.meta.env.DEV && (
        <SettingsSection title={t("settings.developer")}>
          <button
            type="button"
            className="settings-btn"
            onClick={() => {
              triggerSetupPreview();
              navigate("/");
            }}
          >
            {t("setup.preview-dev")}
          </button>
        </SettingsSection>
      )}

      <SettingsSection title={t("settings.backup")} footnote={t("settings.backup-note")}>
        <div className="flex flex-wrap gap-1.5">
          <button
            type="button"
            onClick={() => exportData().catch((error) => setMessage(String(error)))}
            className="settings-btn"
          >
            <Icon name="export" className="size-3 shrink-0" />
            {t("settings.export-data")}
          </button>
          <button
            type="button"
            onClick={() => importData().catch((error) => setMessage(String(error)))}
            className="settings-btn"
          >
            <Icon name="import" className="size-3 shrink-0" />
            {t("settings.import-data")}
          </button>
        </div>
        {message && <p className="text-[10px] text-positive">{message}</p>}
      </SettingsSection>
    </div>
  );
}
