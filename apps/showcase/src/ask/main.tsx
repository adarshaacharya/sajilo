/**
 * The assistant's own window, and the card of a reminder, as the site's page
 * about the assistant shows them. `?surface=assistant` or `?surface=reminder`
 * picks which, as in the app; `core.ts` answers what they ask of the shell.
 */
import React from "react";
import ReactDOM from "react-dom/client";
import { AssistantWindow } from "../../../desktop/src/features/assistant/assistant-window";
import { ReminderCard } from "../../../desktop/src/features/reminders/reminder-card";
import { ErrorBoundary } from "../../../desktop/src/shared/components/error-boundary";
import { SettingsProvider } from "../../../desktop/src/shared/context/settings-context";
import "./ask.css";
import { keepTheKeyboard, listenToPage } from "./page";

if (navigator.userAgent.includes("Windows")) document.documentElement.dataset.platform = "windows";

const reminder = new URLSearchParams(window.location.search).get("surface") === "reminder";
const root = document.getElementById("root");
if (!root) throw new Error("index.html is missing #root");
keepTheKeyboard();
ReactDOM.createRoot(root).render(
  <React.StrictMode>
    <ErrorBoundary>
      <SettingsProvider>{reminder ? <ReminderCard /> : <AssistantWindow />}</SettingsProvider>
    </ErrorBoundary>
  </React.StrictMode>,
);
listenToPage();
