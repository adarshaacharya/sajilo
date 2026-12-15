import type { EditorView } from "@codemirror/view";
import type { IconName } from "../../../shared/components/icon";
import type { useSettings } from "../../../shared/context/settings-context";
import {
  DIVIDER,
  insertBlock,
  insertCodeBlock,
  insertTable,
  insertText,
  linkNote,
  setLineKind,
  toggleWrap,
} from "./editor-format";
import type { SlashCommand } from "./editor-slash";

type T = ReturnType<typeof useSettings>["t"];

/**
 * Everything a note can be told to do, in one list: the format bar shows
 * the ones with an icon, the slash menu the ones with a glyph. Keywords are
 * in both languages, so `/list` and `/सूची` both find a list whichever
 * language the app is in.
 */
export interface NoteCommand extends SlashCommand {
  /** On the format bar, with this icon. */
  icon?: IconName;
  /** Kept off the slash menu: marks for selected words, not blocks. */
  inline?: boolean;
}

export function noteCommands({
  t,
  today,
  pickImage,
  addToPlans,
}: {
  t: T;
  /** Today's date as the note writes it, once the shell has said. */
  today: string | null;
  pickImage: (view: EditorView) => void;
  addToPlans: (view: EditorView) => void;
}): NoteCommand[] {
  const commands: NoteCommand[] = [
    {
      id: "h1",
      label: t("notes.cmd-heading"),
      hint: "#",
      glyph: "H1",
      keywords: ["heading", "title", "h1", "शीर्षक"],
      run: (view) => setLineKind(view, "h1"),
    },
    {
      id: "h2",
      label: t("notes.cmd-subheading"),
      hint: "##",
      glyph: "H2",
      icon: "heading",
      keywords: ["subheading", "heading", "h2", "उपशीर्षक"],
      run: (view) => setLineKind(view, "h2"),
    },
    {
      id: "bold",
      label: t("notes.format-bold"),
      hint: "⌘B",
      glyph: "B",
      icon: "bold",
      inline: true,
      keywords: [],
      run: (view) => toggleWrap(view, "**"),
    },
    {
      id: "italic",
      label: t("notes.format-italic"),
      hint: "⌘I",
      glyph: "I",
      icon: "italic",
      inline: true,
      keywords: [],
      run: (view) => toggleWrap(view, "*"),
    },
    {
      id: "bullet",
      label: t("notes.cmd-bullet"),
      hint: "-",
      glyph: "•",
      icon: "listBullet",
      keywords: ["bullet", "list", "unordered", "सूची", "बुँदा"],
      run: (view) => setLineKind(view, "bullet"),
    },
    {
      id: "number",
      label: t("notes.cmd-number"),
      hint: "1.",
      glyph: "1.",
      icon: "listNumber",
      keywords: ["numbered", "list", "ordered", "steps", "क्रम", "सूची"],
      run: (view) => setLineKind(view, "number"),
    },
    {
      id: "task",
      label: t("notes.format-checklist"),
      hint: "[ ]",
      glyph: "☐",
      icon: "checklist",
      keywords: ["checklist", "todo", "task", "check", "काम", "जाँचसूची"],
      run: (view) => setLineKind(view, "task"),
    },
    {
      id: "quote",
      label: t("notes.cmd-quote"),
      hint: ">",
      glyph: "❝",
      keywords: ["quote", "blockquote", "उद्धरण"],
      run: (view) => setLineKind(view, "quote"),
    },
    {
      id: "divider",
      label: t("notes.cmd-divider"),
      hint: DIVIDER,
      glyph: "—",
      keywords: ["divider", "rule", "line", "separator", "रेखा"],
      run: (view) => insertBlock(view, DIVIDER),
    },
    {
      id: "code",
      label: t("notes.cmd-code"),
      hint: "```",
      glyph: "{}",
      keywords: ["code", "snippet", "कोड"],
      run: insertCodeBlock,
    },
    {
      id: "table",
      label: t("notes.cmd-table"),
      hint: "| |",
      glyph: "▦",
      keywords: ["table", "grid", "columns", "तालिका"],
      run: (view) => insertTable(view, t("notes.cmd-table-column")),
    },
    {
      id: "image",
      label: t("notes.cmd-image"),
      hint: "",
      glyph: "▣",
      keywords: ["image", "picture", "photo", "screenshot", "तस्बिर", "फोटो"],
      run: pickImage,
    },
    {
      id: "link",
      label: t("notes.format-link"),
      hint: "[[ ]]",
      glyph: "↗",
      icon: "link",
      keywords: ["link", "note", "wiki", "लिङ्क"],
      run: linkNote,
    },
    {
      id: "plan",
      label: t("notes.cmd-plan"),
      hint: "",
      glyph: "◷",
      keywords: ["plan", "remind", "reminder", "calendar", "योजना", "सम्झना"],
      run: addToPlans,
    },
  ];
  if (today) {
    commands.splice(commands.length - 1, 0, {
      id: "date",
      label: t("notes.cmd-date"),
      hint: today,
      glyph: "@",
      keywords: ["date", "today", "now", "मिति", "आज"],
      run: (view) => insertText(view, today),
    });
  }
  return commands;
}

/** The slash menu's share of the list. */
export const slashCommands = (commands: NoteCommand[]) =>
  commands.filter((command) => !command.inline);

/** The format bar's, in its order. */
export const TOOLBAR = ["h2", "bold", "italic", "bullet", "number", "task", "link"] as const;
