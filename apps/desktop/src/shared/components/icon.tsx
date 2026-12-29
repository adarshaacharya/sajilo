import type { ComponentType } from "react";
import { SFAirplane } from "sf-symbols-lib/monochrome/SFAirplane";
import { SFArrowClockwise } from "sf-symbols-lib/monochrome/SFArrowClockwise";
import { SFArrowDownRightAndArrowUpLeft } from "sf-symbols-lib/monochrome/SFArrowDownRightAndArrowUpLeft";
import { SFArrowLeftArrowRight } from "sf-symbols-lib/monochrome/SFArrowLeftArrowRight";
import { SFArrowUp } from "sf-symbols-lib/monochrome/SFArrowUp";
import { SFArrowUpForward } from "sf-symbols-lib/monochrome/SFArrowUpForward";
import { SFArrowUpLeftAndArrowDownRight } from "sf-symbols-lib/monochrome/SFArrowUpLeftAndArrowDownRight";
import { SFBag } from "sf-symbols-lib/monochrome/SFBag";
import { SFBanknote } from "sf-symbols-lib/monochrome/SFBanknote";
import { SFBell } from "sf-symbols-lib/monochrome/SFBell";
import { SFBellSlash } from "sf-symbols-lib/monochrome/SFBellSlash";
import { SFBold } from "sf-symbols-lib/monochrome/SFBold";
import { SFBolt } from "sf-symbols-lib/monochrome/SFBolt";
import { SFBook } from "sf-symbols-lib/monochrome/SFBook";
import { SFBookClosed } from "sf-symbols-lib/monochrome/SFBookClosed";
import { SFBriefcase } from "sf-symbols-lib/monochrome/SFBriefcase";
import { SFBuilding2 } from "sf-symbols-lib/monochrome/SFBuilding2";
import { SFBuildingColumns } from "sf-symbols-lib/monochrome/SFBuildingColumns";
import { SFCalendar } from "sf-symbols-lib/monochrome/SFCalendar";
import { SFCalendarBadgeCheckmark } from "sf-symbols-lib/monochrome/SFCalendarBadgeCheckmark";
import { SFCar } from "sf-symbols-lib/monochrome/SFCar";
import { SFChartLineUptrendXyaxis } from "sf-symbols-lib/monochrome/SFChartLineUptrendXyaxis";
import { SFChecklist } from "sf-symbols-lib/monochrome/SFChecklist";
import { SFCheckmark } from "sf-symbols-lib/monochrome/SFCheckmark";
import { SFCheckmarkShield } from "sf-symbols-lib/monochrome/SFCheckmarkShield";
import { SFChevronDown } from "sf-symbols-lib/monochrome/SFChevronDown";
import { SFChevronLeft } from "sf-symbols-lib/monochrome/SFChevronLeft";
import { SFChevronRight } from "sf-symbols-lib/monochrome/SFChevronRight";
import { SFChevronUp } from "sf-symbols-lib/monochrome/SFChevronUp";
import { SFCircleHexagongridFill } from "sf-symbols-lib/monochrome/SFCircleHexagongridFill";
import { SFClock } from "sf-symbols-lib/monochrome/SFClock";
import { SFCloudSun } from "sf-symbols-lib/monochrome/SFCloudSun";
import { SFCpu } from "sf-symbols-lib/monochrome/SFCpu";
import { SFCupAndSaucer } from "sf-symbols-lib/monochrome/SFCupAndSaucer";
import { SFDesktopcomputer } from "sf-symbols-lib/monochrome/SFDesktopcomputer";
import { SFDocument } from "sf-symbols-lib/monochrome/SFDocument";
import { SFDocumentBadgeClock } from "sf-symbols-lib/monochrome/SFDocumentBadgeClock";
import { SFDotRadiowavesLeftAndRight } from "sf-symbols-lib/monochrome/SFDotRadiowavesLeftAndRight";
import { SFDrop } from "sf-symbols-lib/monochrome/SFDrop";
import { SFEllipsis } from "sf-symbols-lib/monochrome/SFEllipsis";
import { SFEnvelope } from "sf-symbols-lib/monochrome/SFEnvelope";
import { SFExclamationmarkCircle } from "sf-symbols-lib/monochrome/SFExclamationmarkCircle";
import { SFEye } from "sf-symbols-lib/monochrome/SFEye";
import { SFFigureWalk } from "sf-symbols-lib/monochrome/SFFigureWalk";
import { SFFlag } from "sf-symbols-lib/monochrome/SFFlag";
import { SFFolder } from "sf-symbols-lib/monochrome/SFFolder";
import { SFFolderBadgePlus } from "sf-symbols-lib/monochrome/SFFolderBadgePlus";
import { SFForkKnife } from "sf-symbols-lib/monochrome/SFForkKnife";
import { SFFuelpump } from "sf-symbols-lib/monochrome/SFFuelpump";
import { SFGamecontroller } from "sf-symbols-lib/monochrome/SFGamecontroller";
import { SFGearshape } from "sf-symbols-lib/monochrome/SFGearshape";
import { SFGlobe } from "sf-symbols-lib/monochrome/SFGlobe";
import { SFGraduationcap } from "sf-symbols-lib/monochrome/SFGraduationcap";
import { SFHouse } from "sf-symbols-lib/monochrome/SFHouse";
import { SFInfoCircle } from "sf-symbols-lib/monochrome/SFInfoCircle";
import { SFIphone } from "sf-symbols-lib/monochrome/SFIphone";
import { SFItalic } from "sf-symbols-lib/monochrome/SFItalic";
import { SFKeyboard } from "sf-symbols-lib/monochrome/SFKeyboard";
import { SFLeaf } from "sf-symbols-lib/monochrome/SFLeaf";
import { SFLightbulb } from "sf-symbols-lib/monochrome/SFLightbulb";
import { SFLine3Horizontal } from "sf-symbols-lib/monochrome/SFLine3Horizontal";
import { SFLink } from "sf-symbols-lib/monochrome/SFLink";
import { SFListBullet } from "sf-symbols-lib/monochrome/SFListBullet";
import { SFListNumber } from "sf-symbols-lib/monochrome/SFListNumber";
import { SFMagnifyingglass } from "sf-symbols-lib/monochrome/SFMagnifyingglass";
import { SFMap } from "sf-symbols-lib/monochrome/SFMap";
import { SFMappinAndEllipse } from "sf-symbols-lib/monochrome/SFMappinAndEllipse";
import { SFMicrophone } from "sf-symbols-lib/monochrome/SFMicrophone";
import { SFMinus } from "sf-symbols-lib/monochrome/SFMinus";
import { SFMoon } from "sf-symbols-lib/monochrome/SFMoon";
import { SFMoonStarsFill } from "sf-symbols-lib/monochrome/SFMoonStarsFill";
import { SFMoonZzz } from "sf-symbols-lib/monochrome/SFMoonZzz";
import { SFNewspaper } from "sf-symbols-lib/monochrome/SFNewspaper";
import { SFPauseFill } from "sf-symbols-lib/monochrome/SFPauseFill";
import { SFPawprint } from "sf-symbols-lib/monochrome/SFPawprint";
import { SFPercent } from "sf-symbols-lib/monochrome/SFPercent";
import { SFPersonCropRectangle } from "sf-symbols-lib/monochrome/SFPersonCropRectangle";
import { SFPersonTextRectangle } from "sf-symbols-lib/monochrome/SFPersonTextRectangle";
import { SFPhone } from "sf-symbols-lib/monochrome/SFPhone";
import { SFPills } from "sf-symbols-lib/monochrome/SFPills";
import { SFPin } from "sf-symbols-lib/monochrome/SFPin";
import { SFPinFill } from "sf-symbols-lib/monochrome/SFPinFill";
import { SFPlayFill } from "sf-symbols-lib/monochrome/SFPlayFill";
import { SFPlus } from "sf-symbols-lib/monochrome/SFPlus";
import { SFPower } from "sf-symbols-lib/monochrome/SFPower";
import { SFQuestionmarkCircle } from "sf-symbols-lib/monochrome/SFQuestionmarkCircle";
import { SFRotateRight } from "sf-symbols-lib/monochrome/SFRotateRight";
import { SFSliderHorizontal3 } from "sf-symbols-lib/monochrome/SFSliderHorizontal3";
import { SFSofa } from "sf-symbols-lib/monochrome/SFSofa";
import { SFSpeakerSlash } from "sf-symbols-lib/monochrome/SFSpeakerSlash";
import { SFSpeakerWave2 } from "sf-symbols-lib/monochrome/SFSpeakerWave2";
import { SFSquareAndArrowDown } from "sf-symbols-lib/monochrome/SFSquareAndArrowDown";
import { SFSquareAndArrowUp } from "sf-symbols-lib/monochrome/SFSquareAndArrowUp";
import { SFSquareAndPencil } from "sf-symbols-lib/monochrome/SFSquareAndPencil";
import { SFSquareGrid2x2 } from "sf-symbols-lib/monochrome/SFSquareGrid2x2";
import { SFSquareGrid3x3 } from "sf-symbols-lib/monochrome/SFSquareGrid3x3";
import { SFSquareOnSquare } from "sf-symbols-lib/monochrome/SFSquareOnSquare";
import { SFStar } from "sf-symbols-lib/monochrome/SFStar";
import { SFStarFill } from "sf-symbols-lib/monochrome/SFStarFill";
import { SFSteeringwheel } from "sf-symbols-lib/monochrome/SFSteeringwheel";
import { SFStopFill } from "sf-symbols-lib/monochrome/SFStopFill";
import { SFStopwatch } from "sf-symbols-lib/monochrome/SFStopwatch";
import { SFStorefront } from "sf-symbols-lib/monochrome/SFStorefront";
import { SFSunMax } from "sf-symbols-lib/monochrome/SFSunMax";
import { SFSunriseFill } from "sf-symbols-lib/monochrome/SFSunriseFill";
import { SFSunsetFill } from "sf-symbols-lib/monochrome/SFSunsetFill";
import { SFTextDocument } from "sf-symbols-lib/monochrome/SFTextDocument";
import { SFTextformat } from "sf-symbols-lib/monochrome/SFTextformat";
import { SFTextformatSize } from "sf-symbols-lib/monochrome/SFTextformatSize";
import { SFTextPadHeader } from "sf-symbols-lib/monochrome/SFTextPadHeader";
import { SFTrash } from "sf-symbols-lib/monochrome/SFTrash";
import { SFWifi } from "sf-symbols-lib/monochrome/SFWifi";
import { SFWrenchAndScrewdriver } from "sf-symbols-lib/monochrome/SFWrenchAndScrewdriver";
import { SFXmark } from "sf-symbols-lib/monochrome/SFXmark";

type SFComp = ComponentType<{ size?: number; className?: string }>;

/** The assistant: a speech bubble with a voice in it. SF Symbols' nearest is
 * a waveform alone, which reads as the radio. Drawn on the same 24-unit box,
 * stroked in `currentColor`. */
function AskGlyph({ size = 16, className }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <path d="M5 4h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-7l-4.5 3.5V17H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z" />
      <path d="M8.5 9.5v2M12 8v5M15.5 9.5v2" />
    </svg>
  );
}

/** A chungi in the air over a kicking foot: SF Symbols has none. Drawn on
 * the same 24-unit box, stroked in `currentColor`. */
function ChungiGlyph({ size = 16, className }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <circle cx="12" cy="7" r="4" />
      <path d="M8.5 5.5l7 3M8.5 8.5l7-3M12 3V1.5" />
      <path d="M4 20c0-2 1.5-3 4-3h7c2.5 0 4 1 4 2.5S17.5 21 15 21H6c-1.2 0-2-.4-2-1z" />
      <path d="M12 13v2" strokeDasharray="1 2" />
    </svg>
  );
}

/** Two dice for झन्डी बुर्जा, a crown on the one in front: SF Symbols has
 * no such dice. Drawn on the same 24-unit box, stroked in `currentColor`. */
function JhandiGlyph({ size = 16, className }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <path d="M9 5.5V5a2.5 2.5 0 0 1 2.5-2.5h7A2.5 2.5 0 0 1 21 5v7a2.5 2.5 0 0 1-2.5 2.5H18" />
      <rect x="3" y="8" width="12" height="13" rx="2.5" />
      <path d="M6 17.5l-.6-5 2.4 1.8L9 11.5l1.2 2.8 2.4-1.8-.6 5z" />
      <circle cx="17.5" cy="6" r=".6" fill="currentColor" />
    </svg>
  );
}

/** A hand throwing scissors: SF Symbols has none. Drawn on the same 24-unit
 * box, stroked in `currentColor`. */
function ScissorsHand({ size = 16, className }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <path d="M8.3 12.5L5.6 4.6a1.6 1.6 0 0 1 3-1L11.4 11" />
      <path d="M11.4 11l1.9-7.4a1.6 1.6 0 0 1 3.1.8l-1.8 7" />
      <path d="M14.6 11.4a1.55 1.55 0 0 1 2.6 1.1 1.5 1.5 0 0 1 2.3 1.3V16a5.5 5.5 0 0 1-5.5 5.5h-1.6A5.5 5.5 0 0 1 7 17.6l-.9-2.9a1.7 1.7 0 0 1 2.9-1.6l2.8 2.6" />
    </svg>
  );
}

/** A ladder with a snake across it: SF Symbols has neither. Drawn on the
 * same 24-unit box, stroked in `currentColor`. */
function SnakesLadders({ size = 16, className }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <path d="M6 3v18M12 3v18M6 7h6M6 12h6M6 17h6" />
      <path d="M20 4c-3 1-1 5-4 6s-1 5-4 6-2 4-5 4" />
      <circle cx="20" cy="4" r="1" fill="currentColor" />
    </svg>
  );
}

/** A tic-tac-toe board with an X and an O: SF Symbols has no such glyph.
 * Drawn on the same 24-unit box, stroked in `currentColor`. */
function TicTacToe({ size = 16, className }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.7}
      strokeLinecap="round"
      className={className}
      aria-hidden="true"
    >
      <path d="M9 3v18M15 3v18M3 9h18M3 15h18" />
      <path d="M4.2 4.2l2.6 2.6M6.8 4.2L4.2 6.8" />
      <circle cx="18" cy="18" r="1.9" />
    </svg>
  );
}

/**
 * Named glyphs mapped to the same SF Symbols the Swift app uses
 * (`newspaper`, `storefront`, `moon.stars.fill`, …).
 *
 * Monochrome + `currentColor` so active/hover colors flow from the parent.
 */
const GLYPHS: Record<IconName, SFComp> = {
  today: SFHouse,
  news: SFNewspaper,
  bazar: SFStorefront,
  rashifal: SFMoonStarsFill,
  radio: SFDotRadiowavesLeftAndRight,
  tools: SFWrenchAndScrewdriver,
  directory: SFBook,
  government: SFBuildingColumns,
  office: SFBuilding2,
  flag: SFFlag,
  globe: SFGlobe,
  place: SFMappinAndEllipse,
  airplane: SFAirplane,
  mobileApp: SFIphone,
  keeper: SFCalendarBadgeCheckmark,
  // A chiya cup: "take a break" is "chiya break" in Nepal.
  focus: SFCupAndSaucer,
  eye: SFEye,
  walk: SFFigureWalk,
  meal: SFForkKnife,
  sleep: SFMoonZzz,
  mic: SFMicrophone,
  fullscreen: SFArrowUpLeftAndArrowDownRight,
  moon: SFMoon,
  sun: SFSunMax,
  bell: SFBell,
  bellOff: SFBellSlash,
  sofa: SFSofa,
  settings: SFGearshape,
  sliders: SFSliderHorizontal3,
  power: SFPower,
  search: SFMagnifyingglass,
  display: SFDesktopcomputer,
  modules: SFSquareGrid2x2,
  system: SFCpu,
  upcoming: SFCalendar,
  calendar: SFCalendar,
  festival: SFCalendar,
  holiday: SFCalendarBadgeCheckmark,
  gold: SFCircleHexagongridFill,
  fuel: SFFuelpump,
  vegetables: SFLeaf,
  land: SFMap,
  weight: SFBag,
  percent: SFPercent,
  interest: SFChartLineUptrendXyaxis,
  weather: SFCloudSun,
  forex: SFBanknote,
  refresh: SFArrowClockwise,
  swap: SFArrowLeftArrowRight,
  chevronDown: SFChevronDown,
  chevronUp: SFChevronUp,
  chevronRight: SFChevronRight,
  chevronLeft: SFChevronLeft,
  copy: SFSquareOnSquare,
  checkmark: SFCheckmark,
  lightbulb: SFLightbulb,
  openExternal: SFArrowUpForward,
  play: SFPlayFill,
  pause: SFPauseFill,
  pin: SFPin,
  pinFill: SFPinFill,
  shrink: SFArrowDownRightAndArrowUpLeft,
  expand: SFArrowUpLeftAndArrowDownRight,
  stop: SFStopFill,
  stopwatch: SFStopwatch,
  speaker: SFSpeakerWave2,
  speakerMute: SFSpeakerSlash,
  star: SFStar,
  starFill: SFStarFill,
  export: SFSquareAndArrowUp,
  import: SFSquareAndArrowDown,
  sunrise: SFSunriseFill,
  sunset: SFSunsetFill,
  clock: SFClock,
  warning: SFExclamationmarkCircle,
  plus: SFPlus,
  trash: SFTrash,
  info: SFInfoCircle,
  link: SFLink,
  pencil: SFSquareAndPencil,
  send: SFArrowUp,
  minus: SFMinus,
  close: SFXmark,
  rotate: SFRotateRight,
  idCitizenship: SFPersonTextRectangle,
  idCard: SFPersonCropRectangle,
  document: SFTextDocument,
  passport: SFBookClosed,
  steeringWheel: SFSteeringwheel,
  car: SFCar,
  shield: SFCheckmarkShield,
  wrench: SFWrenchAndScrewdriver,
  documentBlank: SFDocument,
  bolt: SFBolt,
  drop: SFDrop,
  wifi: SFWifi,
  phone: SFPhone,
  house: SFHouse,
  banknote: SFBanknote,
  graduation: SFGraduationcap,
  pills: SFPills,
  ellipsis: SFEllipsis,
  grip: SFLine3Horizontal,
  mail: SFEnvelope,
  notes: SFTextPadHeader,
  folder: SFFolder,
  folderPlus: SFFolderBadgePlus,
  compose: SFSquareAndPencil,
  checklist: SFChecklist,
  bold: SFBold,
  italic: SFItalic,
  listBullet: SFListBullet,
  listNumber: SFListNumber,
  heading: SFTextformatSize,
  keyboard: SFKeyboard,
  briefcase: SFBriefcase,
  bills: SFDocumentBadgeClock,
  games: SFGamecontroller,
  wordGame: SFTextformat,
  quiz: SFQuestionmarkCircle,
  sudoku: SFSquareGrid3x3,
  baghChal: SFPawprint,
  katakuti: TicTacToe,
  rockPaperScissors: ScissorsHand,
  saapSidhi: SnakesLadders,
  chungi: ChungiGlyph,
  ask: AskGlyph,
  jhandi: JhandiGlyph,
};

export type IconName =
  | "today"
  | "news"
  | "bazar"
  | "rashifal"
  | "radio"
  | "tools"
  | "directory"
  | "government"
  | "office"
  | "flag"
  | "globe"
  | "place"
  | "airplane"
  | "mobileApp"
  | "keeper"
  | "focus"
  | "eye"
  | "walk"
  | "meal"
  | "sleep"
  | "mic"
  | "fullscreen"
  | "moon"
  | "sun"
  | "bell"
  | "bellOff"
  | "sofa"
  | "settings"
  | "sliders"
  | "power"
  | "search"
  | "display"
  | "modules"
  | "system"
  | "upcoming"
  | "calendar"
  | "festival"
  | "holiday"
  | "gold"
  | "fuel"
  | "vegetables"
  | "land"
  | "weight"
  | "percent"
  | "interest"
  | "weather"
  | "forex"
  | "refresh"
  | "swap"
  | "chevronDown"
  | "chevronUp"
  | "chevronRight"
  | "chevronLeft"
  | "copy"
  | "checkmark"
  | "lightbulb"
  | "openExternal"
  | "play"
  | "pause"
  | "pin"
  | "pinFill"
  | "shrink"
  | "expand"
  | "stop"
  | "stopwatch"
  | "speaker"
  | "speakerMute"
  | "star"
  | "starFill"
  | "export"
  | "import"
  | "sunrise"
  | "sunset"
  | "clock"
  | "warning"
  | "plus"
  | "trash"
  | "info"
  | "link"
  | "pencil"
  | "send"
  | "minus"
  | "close"
  | "rotate"
  | "idCitizenship"
  | "idCard"
  | "document"
  | "passport"
  | "steeringWheel"
  | "car"
  | "shield"
  | "wrench"
  | "documentBlank"
  | "bolt"
  | "drop"
  | "wifi"
  | "phone"
  | "house"
  | "banknote"
  | "graduation"
  | "pills"
  | "ellipsis"
  | "grip"
  | "mail"
  | "notes"
  | "folder"
  | "folderPlus"
  | "compose"
  | "checklist"
  | "bold"
  | "italic"
  | "listBullet"
  | "listNumber"
  | "heading"
  | "keyboard"
  | "briefcase"
  | "bills"
  | "games"
  | "wordGame"
  | "quiz"
  | "sudoku"
  | "baghChal"
  | "katakuti"
  | "rockPaperScissors"
  | "saapSidhi"
  | "chungi"
  | "ask"
  | "jhandi";

function sizeFromClass(className: string | undefined): number | undefined {
  if (!className) return undefined;
  const bracket = className.match(/(?:^|\s)size-\[(\d+(?:\.\d+)?)px?\]/);
  if (bracket) return Number(bracket[1]);
  // Tailwind's own scale (1 unit = 4px, .5 steps = 2px) — kept complete so an
  // icon's rendered stroke weight always matches the box its className sizes
  // it to, whichever step gets used next.
  const preset: Record<string, number> = {
    "size-1": 4,
    "size-1.5": 6,
    "size-2": 8,
    "size-2.5": 10,
    "size-3": 12,
    "size-3.5": 14,
    "size-4": 16,
    "size-5": 20,
    "size-6": 24,
    "size-7": 28,
    "size-8": 32,
    "size-10": 40,
    "size-11": 44,
    "size-14": 56,
    "size-16": 64,
  };
  for (const [token, px] of Object.entries(preset)) {
    if (className.split(/\s+/).includes(token)) return px;
  }
  return undefined;
}

export function Icon({
  name,
  className = "size-4",
  size,
}: {
  name: IconName;
  className?: string;
  size?: number;
}) {
  const Comp = GLYPHS[name];
  const px = size ?? sizeFromClass(className) ?? 16;
  const optical = OPTICAL.has(name) ? " icon-optical" : "";
  return <Comp size={px} className={`${className}${optical}`} />;
}

/** Glyphs drawn edge to edge in their box, where the rest leave a margin:
 * shown a little smaller, so a tick sits at the size of the text beside it
 * wherever it is used. */
const OPTICAL = new Set<IconName>(["checkmark"]);
