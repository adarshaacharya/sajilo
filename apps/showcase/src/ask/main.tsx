/**
 * The assistant's own window, the app it works, and the card of a reminder, as
 * the site's page about the assistant shows them. `?surface=assistant`, `app`
 * or `reminder` picks which; `core.ts` answers what they ask of the shell.
 */
import React, { lazy, Suspense } from "react";
import ReactDOM from "react-dom/client";
import { AssistantWindow } from "../../../desktop/src/features/assistant/assistant-window";
import { ReminderCard } from "../../../desktop/src/features/reminders/reminder-card";
import { ErrorBoundary } from "../../../desktop/src/shared/components/error-boundary";
import { SettingsProvider } from "../../../desktop/src/shared/context/settings-context";
import "./ask.css";
import { keepTheKeyboard, listenToPage, speakThroughThePage } from "./page";
import { silenceTheRadio } from "./radio";

if (navigator.userAgent.includes("Windows")) document.documentElement.dataset.platform = "windows";

/** The app itself is ten times the assistant's window, so it comes after it. */
const App = lazy(() =>
  import("../../../desktop/src/App").then(({ App }) => {
    silenceTheRadio();
    return { default: App };
  }),
);

const surface = new URLSearchParams(window.location.search).get("surface");
document.documentElement.dataset.surface = surface ?? "";
const root = document.getElementById("root");
if (!root) throw new Error("index.html is missing #root");
keepTheKeyboard();
if (surface === "assistant") speakThroughThePage();
ReactDOM.createRoot(root).render(
  <React.StrictMode>
    <ErrorBoundary>
      {surface === "app" ? (
        <Suspense>
          <App />
        </Suspense>
      ) : (
        <SettingsProvider>
          {surface === "reminder" ? <ReminderCard /> : <AssistantWindow />}
        </SettingsProvider>
      )}
    </ErrorBoundary>
  </React.StrictMode>,
);
listenToPage();
