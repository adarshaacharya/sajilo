import { Channel, invoke } from "@tauri-apps/api/core";
import type { AnnouncementResponse } from "../../types/api/AnnouncementResponse";
import type { AssistantHeard } from "../../types/api/AssistantHeard";
import type { AssistantInfo } from "../../types/api/AssistantInfo";
import type { AssistantMicrophone } from "../../types/api/AssistantMicrophone";
import type { AssistantPart } from "../../types/api/AssistantPart";
import type { AssistantParts } from "../../types/api/AssistantParts";
import type { AssistantReply } from "../../types/api/AssistantReply";
import type { AssistantYes } from "../../types/api/AssistantYes";
import type { BaghLevel } from "../../types/api/BaghLevel";
import type { BaghPiece } from "../../types/api/BaghPiece";
import type { BaghView } from "../../types/api/BaghView";
import type { BoidAccount } from "../../types/api/BoidAccount";
import type { BoidReport } from "../../types/api/BoidReport";
import type { ChungiMode } from "../../types/api/ChungiMode";
import type { ChungiView } from "../../types/api/ChungiView";
import type { CryptoChart } from "../../types/api/CryptoChart";
import type { CryptoCoin } from "../../types/api/CryptoCoin";
import type { CryptoSearchHit } from "../../types/api/CryptoSearchHit";
import type { CryptoSnapshot } from "../../types/api/CryptoSnapshot";
import type { DirectoryResponse } from "../../types/api/DirectoryResponse";
import type { DividendSnapshot } from "../../types/api/DividendSnapshot";
import type { ElectricityStatement } from "../../types/api/ElectricityStatement";
import type { ForexHistory } from "../../types/api/ForexHistory";
import type { ForexSnapshot } from "../../types/api/ForexSnapshot";
import type { FuelPriceSnapshot } from "../../types/api/FuelPriceSnapshot";
import type { GlobalShortcut } from "../../types/api/GlobalShortcut";
import type { IndexIntraday } from "../../types/api/IndexIntraday";
import type { InternetAccount } from "../../types/api/InternetAccount";
import type { InternetStatus } from "../../types/api/InternetStatus";
import type { IpoSnapshot } from "../../types/api/IpoSnapshot";
import type { JhandiView } from "../../types/api/JhandiView";
import type { JobDetailPart } from "../../types/api/JobDetailPart";
import type { JobSource } from "../../types/api/JobSource";
import type { JobSourceInfo } from "../../types/api/JobSourceInfo";
import type { JobVacancy } from "../../types/api/JobVacancy";
import type { KataLevel } from "../../types/api/KataLevel";
import type { KataView } from "../../types/api/KataView";
import type { LandUnit } from "../../types/api/LandUnit";
import type { LinkCardView } from "../../types/api/LinkCardView";
import type { LinkSaved } from "../../types/api/LinkSaved";
import type { LinksList } from "../../types/api/LinksList";
import type { LoadState } from "../../types/api/LoadState";
import type { MetalHistory } from "../../types/api/MetalHistory";
import type { MetalRateSnapshot } from "../../types/api/MetalRateSnapshot";
import type { MutualFundSnapshot } from "../../types/api/MutualFundSnapshot";
import type { NavHistory } from "../../types/api/NavHistory";
import type { NeaAccount } from "../../types/api/NeaAccount";
import type { NeaOffice } from "../../types/api/NeaOffice";
import type { NewsDigest } from "../../types/api/NewsDigest";
import type { NewsFollowMode } from "../../types/api/NewsFollowMode";
import type { NewsFollows } from "../../types/api/NewsFollows";
import type { NewsSourceInfo } from "../../types/api/NewsSourceInfo";
import type { NoteDocument } from "../../types/api/NoteDocument";
import type { NoteImage } from "../../types/api/NoteImage";
import type { NoteSaved } from "../../types/api/NoteSaved";
import type { NoteSearchHit } from "../../types/api/NoteSearchHit";
import type { NoteSticky } from "../../types/api/NoteSticky";
import type { NotesList } from "../../types/api/NotesList";
import type { NoteTask } from "../../types/api/NoteTask";
import type { NoteTrashed } from "../../types/api/NoteTrashed";
import type { OfficesResponse } from "../../types/api/OfficesResponse";
import type { Place } from "../../types/api/Place";
import type { PlanTime } from "../../types/api/PlanTime";
import type { PriceAlert } from "../../types/api/PriceAlert";
import type { PriceAlertInput } from "../../types/api/PriceAlertInput";
import type { QuickLink } from "../../types/api/QuickLink";
import type { QuizCategory } from "../../types/api/QuizCategory";
import type { QuizDaily } from "../../types/api/QuizDaily";
import type { QuizView } from "../../types/api/QuizView";
import type { RadioDirectory } from "../../types/api/RadioDirectory";
import type { RashifalPeriod } from "../../types/api/RashifalPeriod";
import type { RashifalSnapshot } from "../../types/api/RashifalSnapshot";
import type { Recurrence } from "../../types/api/Recurrence";
import type { RemoteConfigStatus } from "../../types/api/RemoteConfigStatus";
import type { RpsHand } from "../../types/api/RpsHand";
import type { RpsLevel } from "../../types/api/RpsLevel";
import type { RpsView } from "../../types/api/RpsView";
import type { SaapView } from "../../types/api/SaapView";
import type { ShabdaView } from "../../types/api/ShabdaView";
import type { ShortcutTarget } from "../../types/api/ShortcutTarget";
import type { SipStatus } from "../../types/api/SipStatus";
import type { StockAcquisitionSource } from "../../types/api/StockAcquisitionSource";
import type { StockChart } from "../../types/api/StockChart";
import type { StockFundamentals } from "../../types/api/StockFundamentals";
import type { StockMarketSnapshot } from "../../types/api/StockMarketSnapshot";
import type { StockPortfolio } from "../../types/api/StockPortfolio";
import type { StockPrice } from "../../types/api/StockPrice";
import type { StockTradeEstimate } from "../../types/api/StockTradeEstimate";
import type { StockTransactionKind } from "../../types/api/StockTransactionKind";
import type { SudokuLevel } from "../../types/api/SudokuLevel";
import type { SudokuView } from "../../types/api/SudokuView";
import type { TypingPiece } from "../../types/api/TypingPiece";
import type { VegetableMarketSnapshot } from "../../types/api/VegetableMarketSnapshot";
import type { WeatherSnapshot } from "../../types/api/WeatherSnapshot";
import type { WeightUnit } from "../../types/api/WeightUnit";
import type { WorldLinkAccount } from "../../types/api/WorldLinkAccount";
import type { WorldPlace } from "../../types/api/WorldPlace";

/** `auto`: installs quietly. `prompt`: a Linux package that asks for the
 * admin password, so it installs only when clicked. `manual`: the app can't
 * install it here (e.g. the AUR package); the user updates by hand. */
export type UpdateInstallKind = "auto" | "prompt" | "manual";

/** Mirrors `commands::bazar::Bazar`. */
export interface Bazar {
  metals: LoadState<MetalRateSnapshot>;
  fuel: LoadState<FuelPriceSnapshot>;
  vegetables: LoadState<VegetableMarketSnapshot>;
}

/** Mirrors `sajilo_core::NepaliDate`. */
export interface NepaliDate {
  year: number;
  month: number;
  day: number;
}

export interface Today {
  nepali: NepaliDate;
  gregorian: string;
  nepaliMonthName: string;
  englishMonthName: string;
  weekday: number;
}

export interface CalendarDay {
  id: string;
  date: NepaliDate | null;
  adDay: number | null;
  isToday: boolean;
  isHoliday: boolean;
  eventName: string | null;
  tithi: string | null;
}

export interface CalendarMonth {
  firstDate: NepaliDate;
  title: string;
  monthName: string;
  days: CalendarDay[];
}

export interface CalendarEvent {
  name: string | null;
  tithi: string | null;
  is_public_holiday: boolean;
  /** Auspicious days (saait) from the official calendar. */
  marriage?: boolean;
  bratabandha?: boolean;
}

export interface UpcomingEvent {
  date: NepaliDate;
  gregorian: string;
  name: string;
  is_public_holiday: boolean;
  /** A public holiday that isn't simply a Saturday. */
  is_extra_day_off: boolean;
  days_away: number;
}

/** When a festival falls; mirrors `FestivalAnswer` in `sajilo-core`. */
export interface FestivalAnswer {
  /** `notPublished`: it has passed, and next year's calendar isn't out. */
  status: "found" | "notPublished" | "notInCalendar";
  name: string;
  nameNe: string | null;
  /** The next one; for `notPublished`, the last there was. */
  date: UpcomingEvent | null;
  /** Every day of it still to come, for a festival that lasts several. */
  days: UpcomingEvent[];
}

export interface Conversion {
  nepali: NepaliDate;
  gregorian: string;
  nepaliMonthName: string;
  englishMonthName: string;
  weekday: number;
  /** Saturday, or Sunday while that rule lasts. Decided in Rust. */
  weeklyHoliday?: "saturday" | "sunday" | null;
}

export interface SupportedRange {
  firstYear: number;
  lastYear: number;
  firstEventYear: number;
  lastEventYear: number;
}

/** Mirrors `sajilo_core::calendar::panchanga::Panchanga`. Computed for Kathmandu. */
/** A panchang element in both languages, and when it gives way to the next. */
export interface AlmanacName {
  index: number;
  en: string;
  ne: string;
  ends: string | null;
}

export interface Almanac {
  tithi: AlmanacName;
  paksha: AlmanacName;
  nakshatra: AlmanacName;
  yoga: AlmanacName;
  karana: AlmanacName;
  moon: {
    phase: AlmanacName;
    /** Share of the disc lit, 0–1. */
    illumination: number;
    waxing: boolean;
    rashi: AlmanacName;
    rise: string | null;
    set: string | null;
  };
  ritu: AlmanacName;
  ayan: AlmanacName;
  nepalSambat: string;
}

export interface Chaughadiya {
  start: string;
  end: string;
  name: AlmanacName;
  quality: "good" | "neutral" | "bad";
}

export interface Panchanga {
  sunrise: string;
  sunset: string;
  rahuKaalStart: string | null;
  rahuKaalEnd: string | null;
  daylightSeconds: number;
  /** Absent outside the bundled calendar, and in recordings made before it. */
  almanac?: Almanac | null;
  chaughadiyaDay?: Chaughadiya[];
  chaughadiyaNight?: Chaughadiya[];
}

export type { PlanTime };
export type PlanRecurrence = Recurrence;

export interface DayPlan {
  id: string;
  date: NepaliDate;
  title: string;
  time: PlanTime | null;
  reminder: number | null;
  note: string;
  recurrence: PlanRecurrence;
  createdAt: string;
  /** The days it was ticked off; a repeating plan is ticked per day. */
  done: NepaliDate[];
}

/** One occurrence in "My plans"; mirrors `UpcomingPlan` in `sajilo-core`. */
export interface UpcomingPlan {
  plan: DayPlan;
  /** The day this occurrence falls on; for a repeat, not the plan's own date. */
  date: NepaliDate;
  gregorian: string;
  /** Negative is overdue, 0 today, 1 tomorrow. */
  days_away: number;
}

/** A part of a one-line plan picked out by `quick_plan`. */
export type QuickKind = "day" | "time" | "reminder" | "repeat";

/** A plan typed as one line, read by the shell: title, and what it found. */
export interface QuickPlan {
  title: string;
  /** The day the words named ("tomorrow", "Friday"), when not today. */
  date: NepaliDate | null;
  time: PlanTime | null;
  reminder: number | null;
  recurrence: PlanRecurrence;
  parts: { kind: QuickKind; text: string }[];
  assumedTime: boolean;
}

export type BreakKind =
  | "eyes"
  | "move"
  | "water"
  | "custom"
  | "endOfDay"
  | "breakfast"
  | "lunch"
  | "dinner"
  | "bedtime";

export interface BreakRule {
  enabled: boolean;
  everyMinutes: number;
}

export interface FocusSettings {
  eyes: BreakRule;
  move: BreakRule;
  water: BreakRule;
  /** How long the eye and stand-up countdowns run, in seconds. */
  eyesSeconds: number;
  moveSeconds: number;
  /** Millilitres a day. */
  waterGoalMl: number;
  /** When the stop-work nudge comes, on a work day. */
  /** Breaks come between this and `stopWorkAt`; meals and bedtime keep
   * their own times. */
  startWorkAt: PlanTime;
  stopWorkAt: PlanTime;
  /** Sunday first. Days not ticked, and public holidays, are days off. */
  workDays: boolean[];
  /** What a day off does to breaks. */
  daysOff: DaysOff;
  /** The moments a due break waits out. */
  hold: HoldRules;
  style: ReminderStyle;
  /** Every notification off in Settings › Notifications; the shell keeps it in step. */
  muted: boolean;
  chime: boolean;
  /** A rotating joke on the break card instead of the plain instruction. */
  jokes: boolean;
  /** The user's own reminder; off while it has no words. */
  custom: CustomBreak;
  /** The user's own words for these cards, in place of Sajilo's; empty is Sajilo's. */
  messages: BreakMessages;
  /** The user's changes to each deck of jokes, by kind. */
  jokeEdits: Record<string, DeckEdits>;
  /** One card at the stop-work time on a work day, if still at the computer. */
  endOfDay: boolean;
  /** Meals and bedtime, each at the user's own time. */
  routine: Routine;
  /** Whether "when do you eat and sleep?" has been asked yet. */
  routineAsked: boolean;
}

/** One line, in both languages; the user's may leave one empty. */
export interface Joke {
  en: string;
  ne: string;
}

/** The user's changes to one deck: Sajilo's lines are named by their English. */
export interface DeckEdits {
  off: string[];
  edited: Record<string, Joke>;
  added: Joke[];
}

/** A deck of jokes as Sajilo ships it. */
export interface JokeDeck {
  kind: BreakKind;
  lines: Joke[];
}

export interface BreakMessages {
  eyes: string;
  move: string;
  water: string;
}

export interface TimedRule {
  enabled: boolean;
  at: PlanTime;
}

export interface Routine {
  breakfast: TimedRule;
  lunch: TimedRule;
  dinner: TimedRule;
  bedtime: TimedRule;
}

export interface CustomBreak {
  enabled: boolean;
  everyMinutes: number;
  label: string;
}

export type ReminderStyle = "card" | "notification";

/** Lighter: eyes, water and the user's own reminder; normal: every break;
 * off: no interval breaks. Meals and bedtime keep their times either way. */
export type DaysOff = "lighter" | "normal" | "off";

export interface HoldRules {
  calls: boolean;
  fullscreen: boolean;
  doNotDisturb: boolean;
}

export type HoldReason = "call" | "fullscreen" | "doNotDisturb";

export type DayOffKind = "weekly" | "publicHoliday";

/** A hold that just ended, mentioned on the break it kept back. */
export interface AfterHold {
  reason: HoldReason;
  minutes: number;
  until: string;
}

export interface ActiveBreak {
  kind: BreakKind;
  startedAt: string;
  /** Countdown length; 0 for water, which waits for a button. */
  seconds: number;
  /** An example opened from the Routine tab; closing it counts for nothing. */
  preview: boolean;
  /** The engine's joke for this card, said in place of the instruction;
   * null with jokes off, or for the user's own reminder. */
  joke: Joke | null;
  /** The engine's line for once the break is taken; null with jokes off. */
  cheer: Joke | null;
  /** Whether "later" is on offer: once per reminder, never for a look away. */
  canSnooze: boolean;
  /** What "later" means on this card: 5 min of use for a break, 15 on the
   * clock for a meal or bedtime. */
  snoozeMinutes: number;
  /** The call or fullscreen stretch this break waited out, when long enough to say. */
  afterHold: AfterHold | null;
  /** Other breaks folded into this card, named under it. */
  also: BreakKind[];
}

/** One joke in both of the app's languages; the card shows the one set. */
export interface Joke {
  en: string;
  ne: string;
}

export type BreakOutcome = "done" | "skip" | "snooze" | "drank" | "drankBottle";

export interface BreakCount {
  reminded: number;
  taken: number;
}

export interface FocusDay {
  /** The computer's own calendar day, `YYYY-MM-DD`. */
  date: string;
  screenSeconds: number;
  waterMl: number;
  eyes: BreakCount;
  move: BreakCount;
  /** Longest time at the computer without stepping away. */
  longestStretchSeconds: number;
}

/** One day's bar on the week chart; `weekday` is 0 for Sunday. */
export interface WeekBar {
  date: string;
  weekday: number;
  screenSeconds: number;
  today: boolean;
  /** One of the user's work days; days off are drawn lighter. */
  workDay: boolean;
}

/** The week in a few numbers, added up by the engine. */
export interface WeekSummary {
  days: WeekBar[];
  trackedDays: number;
  /** Work days with screen time, and their average. */
  workDaysTracked: number;
  averageScreenSeconds: number;
  /** Days off with screen time, and their own average. */
  offDaysTracked: number;
  offAverageScreenSeconds: number;
  breaksReminded: number;
  breaksTaken: number;
  waterGoalDays: number;
  longestStretch: { weekday: number; today: boolean; seconds: number } | null;
}

export type FocusStatus =
  | "off"
  | "muted"
  | "paused"
  | "held"
  | "dayOff"
  | "afterHours"
  | "away"
  | "active";

export interface NextBreak {
  kind: BreakKind;
  enabled: boolean;
  everyMinutes: number;
  /** The interval the editor accepts, in minutes. */
  minMinutes: number;
  maxMinutes: number;
  /** How long its countdown runs and what the editor accepts, in seconds;
   * all zero for a break with no countdown. */
  breakSeconds: number;
  minBreakSeconds: number;
  maxBreakSeconds: number;
  /** Minutes of computer use until due; null while nothing counts down. */
  minutesLeft: number | null;
  /** Switched on, but resting because today is a day off. */
  restsToday: boolean;
}

export interface FocusSnapshot {
  settings: FocusSettings;
  status: FocusStatus;
  today: FocusDay;
  breaks: NextBreak[];
  pausedUntil: string | null;
  /** Paused with no end of its own, until the user resumes. */
  pausedUntilResumed: boolean;
  idleSupported: boolean;
  /** What one tap on + logs, and the goal's limits, in millilitres. */
  waterStepMl: number;
  /** What the break card's second water button logs. */
  waterBottleMl: number;
  waterGoalMinMl: number;
  waterGoalMaxMl: number;
  /** What "later" on a break card means, in minutes of use. */
  snoozeMinutes: number;
  activeBreak: ActiveBreak | null;
  /** The last seven days, oldest first, ending today; unrecorded days are empty. */
  week: FocusDay[];
  summary: WeekSummary;
  /** What holds breaks back right now, while the status is "held". */
  hold: HoldReason | null;
  /** Why today is a day off, if it is. */
  dayOff: DayOffKind | null;
  /** The average screen time of the recorded days before today. */
  usualScreenSeconds: number | null;
  /** Which holds this computer can see at all. */
  holdSupport: HoldRules;
  /** The microphone or camera has been on longer than a call lasts, so it no
   * longer holds breaks. */
  callIgnored: boolean;
}

export type PauseChoice = "halfHour" | "hour" | "restOfDay" | "untilResumed" | "resume";

export interface KeeperPerson {
  id: string;
  name: string;
  relationship: string;
  createdAt: string;
}

export interface KeeperDateInput {
  calendar: "ad" | "bs";
  year: number;
  month: number;
  day: number;
}

export interface KeeperDate extends KeeperDateInput {
  ad: string;
  /** `monthName` is the engine's Nepali month name, e.g. भदौ. */
  bs: { year: number; month: number; day: number; monthName: string };
}

export interface KeeperChecklistItem {
  id: string;
  label: string;
  checked: boolean;
}

export interface KeeperItem {
  id: string;
  personId: string | null;
  title: string;
  category: string;
  status: "active" | "completed" | "archived";
  /** Null for things with no deadline of their own (a citizenship
   * application). Undated items never notify. */
  dueDate: KeeperDate | null;
  recurrence: "none" | "monthly" | "monthlyBs" | "yearlyAd" | "yearlyBs";
  remindDays: number[];
  note: string;
  officialUrl: string;
  officeLocation: string;
  fee: string;
  applicationStatus: string;
  checklist: KeeperChecklistItem[];
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
  /** The template it was started from, if any; groups reminders of a kind. */
  template: string | null;
}

export type KeeperDocumentType =
  | "citizenship"
  | "passport"
  | "drivingLicence"
  | "nid"
  | "pan"
  | "bluebook"
  | "insurance"
  | "warranty"
  | "custom";

/** A label/value pair the user added to a custom document. */
export interface KeeperField {
  label: string;
  value: string;
}

export type KeeperRecurrence =
  | "none"
  | "monthly"
  | "monthlyBs"
  | "quarterly"
  | "halfYearly"
  | "yearlyAd"
  | "yearlyBs";

/** A document the household holds. Its own date (expiry, tax due, premium
 * due) notifies directly — there's no separate reminder behind it. */
export interface KeeperRecord {
  id: string;
  documentType: KeeperDocumentType;
  /** Whose document; null for the user / household. */
  personId: string | null;
  number: string;
  issuedDate: KeeperDate | null;
  /** When it next needs action; null for documents that never expire. */
  expiryDate: KeeperDate | null;
  /** How `expiryDate` moves when marked paid or renewed. */
  recurrence: KeeperRecurrence;
  remindDays: number[];
  office: string;
  note: string;
  /** Type-specific fields, e.g. `chassisNumber`, `insurer`, `product`. */
  details: Record<string, string>;
  /** Ids of records this one points at. Stored one way. */
  links: string[];
  customFields: KeeperField[];
  createdAt: string;
  updatedAt: string;
}

export interface KeeperRecordInput {
  id: string;
  documentType: KeeperDocumentType;
  personId: string | null;
  number: string;
  /** Sent as full KeeperDate objects; the backend only reads the
   * calendar/year/month/day fields and recomputes ad/bs itself. */
  issuedDate: KeeperDate | null;
  expiryDate: KeeperDate | null;
  recurrence: KeeperRecurrence;
  remindDays: number[];
  office: string;
  note: string;
  details: Record<string, string>;
  links: string[];
  customFields: KeeperField[];
  createdAt: string;
}

export type KeeperOwnerKind = "record" | "item";

/** A photo on a document or reminder. The full image is fetched separately. */
export interface KeeperAttachment {
  id: string;
  ownerKind: KeeperOwnerKind;
  ownerId: string;
  width: number;
  height: number;
  /** A small JPEG as a data URL, ready for an `<img>`. */
  thumbnail: string;
  createdAt: string;
}

/** One document's or reminder's photo count and first thumbnail. */
export interface KeeperAttachmentSummary {
  ownerId: string;
  count: number;
  thumbnail: string;
}

export interface KeeperSnapshot {
  people: KeeperPerson[];
  items: KeeperItem[];
  records: KeeperRecord[];
}

/** Mirrors `sajilo_core::tools::PreetiMode`. */
export type PreetiMode = "preetiToUnicode" | "unicodeToPreeti";

export type { LandUnit, WeightUnit };

export interface LandBreakdown {
  hill: { ropani: number; aana: number; paisa: number; daam: number };
  hillCompact: string;
  terai: { bigha: number; kattha: number; dhur: number };
  teraiCompact: string;
  squareFeet: number;
  squareMetres: number;
}

export interface VatBreakdown {
  base: number;
  vat: number;
  total: number;
}

export interface InterestResult {
  principal: number;
  interest: number;
  total: number;
}

export type PermissionState = "granted" | "denied" | "unknown";

/** One quiet line on a break card, and the screen it opens. */
export interface BreakTip {
  text: string;
  route: string;
}

export interface NotificationOptions {
  eveOfPublicHoliday: boolean;
  eveOfFestival: boolean;
  hour: number;
  ipoClosingDay: boolean;
  /** Master switch for SIP payment reminders; each fund's is opt-in. */
  sipPayment: boolean;
  /** Today's rashifal for the user's sign, at `rashifalTime`. Off until
   * asked for. */
  dailyRashifal: boolean;
  /** When the daily rashifal comes, or the first moment back at the computer
   * after it. `null` is 10:00. */
  rashifalTime: PlanTime | null;
  /** How every reminder arrives, Routine's included. */
  style: ReminderStyle;
  /** Day plans' reminders, all at once; each plan's is its own choice. */
  dayPlans: boolean;
  /** Keeper's due-date reminders, as a group. */
  keeper: boolean;
  /** Announcements from Sajilo, by kind. Tips and asks are opt-in. */
  sajiloNotices: boolean;
  sajiloGreetings: boolean;
  sajiloUpdates: boolean;
  sajiloTips: boolean;
  sajiloAsks: boolean;
  /** The quiz's question of the day, on a card. On by default. */
  dailyQuiz: boolean;
  /** Nothing arrives before this (ISO time); what comes due meanwhile is let go. */
  pausedUntil: string | null;
  /** Every notification off, breaks included, until switched back on. */
  allOff: boolean;
  /** The night, on this computer's clock: what comes due waits for the morning. */
  quiet: QuietHours;
}

export interface QuietHours {
  enabled: boolean;
  from: PlanTime;
  to: PlanTime;
}

export type PauseFor = "oneHour" | "oneDay" | "untilTomorrow";

export type ReminderKind =
  | "plan"
  | "festival"
  | "holiday"
  | "ipo"
  | "sip"
  | "keeper"
  | "rashifal"
  | "announcement"
  | "quiz"
  | "news"
  | "priceAlert"
  | "note";

/** The reminder card's contents: the reminder in front, and how many wait. */
export interface ReminderCardView {
  reminder: PlannedNotification;
  /** With news in front, the other news cards queued, shown on this one. */
  also: PlannedNotification[];
  waiting: number;
  preview: boolean;
}

export interface PlannedNotification {
  id: string;
  kind: ReminderKind;
  title: string;
  body: string;
  fireAt: string;
  /** The one web page this is about, opened by "Open" in its place. */
  link?: string;
}

/*
 * Every calendar computation is a command. The frontend owns no copy of the
 * year-length table, so there is nothing here that can drift from the engine.
 */
export const api = {
  today: () => invoke<Today>("today"),
  monthGrid: (year: number, monthNumber: number) =>
    invoke<CalendarMonth>("month_grid", { year, monthNumber }),
  shiftMonth: (year: number, monthNumber: number, offset: number) =>
    invoke<NepaliDate>("shift_month", { year, monthNumber, offset }),
  bsToAd: (year: number, monthNumber: number, day: number) =>
    invoke<Conversion>("bs_to_ad", { year, monthNumber, day }),
  adToBs: (year: number, monthNumber: number, day: number) =>
    invoke<Conversion>("ad_to_bs", { year, monthNumber, day }),
  eventsFor: (year: number, monthNumber: number, day: number) =>
    invoke<CalendarEvent | null>("events_for", { year, monthNumber, day }),
  upcomingEvents: (limit?: number, horizonDays?: number) =>
    invoke<UpcomingEvent[]>("upcoming_events", { limit, horizonDays }),
  /** By name in either script: "Dashain", "दशैं". */
  /** The English name of the festival an almanac entry is of. */
  festivalOf: (name: string) => invoke<string | null>("festival_of", { name }),
  findFestival: (name: string) => invoke<FestivalAnswer>("find_festival", { name }),
  /** The places in the world with that English name: "Doha", "Japan". */
  worldPlaces: (name: string) => invoke<WorldPlace[]>("world_places", { name }),
  /** The next holiday that isn't simply a Saturday; `null` past the calendar. */
  nextHoliday: () => invoke<UpcomingEvent | null>("next_holiday"),
  supportedRange: () => invoke<SupportedRange>("supported_range"),
  panchangaFor: (isoDate: string) => invoke<Panchanga>("panchanga_for", { isoDate }),

  listPlans: () => invoke<DayPlan[]>("list_plans"),
  /** "My plans": what's left from today on, overdue one-time plans first. */
  upcomingPlans: () => invoke<UpcomingPlan[]>("upcoming_plans_list"),
  plansForDay: (year: number, month: number, day: number) =>
    invoke<DayPlan[]>("plans_for_day", { year, month, day }),
  /** Days of a BS month with a plan on them, repeating plans included. */
  planDays: (year: number, month: number) => invoke<number[]>("plan_days", { year, month }),
  savePlan: (plan: DayPlan) => invoke<DayPlan[]>("save_plan", { plan }),
  deletePlan: (id: string) => invoke<DayPlan[]>("delete_plan", { id }),
  /** Ticks a plan off, or back on, for one day. */
  setPlanDone: (id: string, date: NepaliDate, done: boolean) =>
    invoke<DayPlan[]>("set_plan_done", {
      id,
      year: date.year,
      month: date.month,
      day: date.day,
      done,
    }),
  /** Reads "Call dai 3pm remind 15m" into a title and its parts; `ignore` keeps dismissed kinds as words. */
  quickPlan: (line: string, ignore: QuickKind[]) =>
    invoke<QuickPlan>("quick_plan", { line, ignore }),

  focusSnapshot: () => invoke<FocusSnapshot>("focus_snapshot"),
  setFocusSettings: (settings: FocusSettings) =>
    invoke<FocusSnapshot>("set_focus_settings", { settings }),
  enableRecommendedBreaks: () => invoke<FocusSnapshot>("enable_recommended_breaks"),
  disableBreaks: () => invoke<FocusSnapshot>("disable_breaks"),
  logFocusWater: (delta: 1 | -1) => invoke<FocusSnapshot>("log_focus_water", { delta }),
  pauseFocus: (choice: PauseChoice) => invoke<FocusSnapshot>("pause_focus", { choice }),
  previewFocusBreak: (kind: BreakKind) => invoke<FocusSnapshot>("preview_focus_break", { kind }),
  focusJokeDecks: () => invoke<JokeDeck[]>("focus_joke_decks"),

  /** Notes: folders and notes for the list, pinned first, newest first. */
  notesList: () => invoke<NotesList>("notes_list"),
  notesOpen: (id: string) => invoke<NoteDocument>("notes_open", { id }),
  /** Refused when `revision` is older than the note's: it changed elsewhere. */
  notesSave: (id: string, body: string, revision: number) =>
    invoke<NoteSaved>("notes_save", { id, body, revision }),
  notesRememberCursor: (id: string, cursor: number) =>
    invoke<void>("notes_remember_cursor", { id, cursor }),
  notesCreate: (folderId: string, body?: string) =>
    invoke<string>("notes_create", { folderId, body: body ?? null }),
  notesMove: (id: string, folderId: string) => invoke<void>("notes_move", { id, folderId }),
  notesReorderPinned: (ids: string[]) => invoke<void>("notes_reorder_pinned", { ids }),
  notesPin: (id: string, pinned: boolean) => invoke<void>("notes_pin", { id, pinned }),
  notesTrash: (id: string) => invoke<void>("notes_trash", { id }),
  notesRestore: (id: string) => invoke<void>("notes_restore", { id }),
  /** The Trash, most recently deleted first, with days left before each goes. */
  notesTrashList: () => invoke<NoteTrashed[]>("notes_trash_list"),
  /** Deletes one note in the Trash for good; with no id, empties the Trash. */
  notesDeleteForever: (id: string | null) => invoke<void>("notes_delete_forever", { id }),
  /** Today's note's id, made if it isn't there yet. */
  notesToday: () => invoke<string>("notes_today"),
  notesTodayLabel: () => invoke<string>("notes_today_label"),
  notesReminderAdd: (
    id: string,
    choice: { when: string; date?: string; time?: string; line?: string },
  ) =>
    invoke<void>("notes_reminder_add", {
      id,
      when: choice.when,
      date: choice.date ?? null,
      time: choice.time ?? null,
      line: choice.line ?? null,
    }),
  notesExport: (id: string, path: string) => invoke<void>("notes_export", { id, path }),
  notesExportAll: (dir: string) => invoke<number>("notes_export_all", { dir }),
  notesReminderRemove: (reminderId: string) =>
    invoke<void>("notes_reminder_remove", { reminderId }),
  /** Raw bytes as the body: a pasted screenshot. */
  notesImageAdd: (bytes: Uint8Array) => invoke<NoteImage>("notes_image_add", bytes),
  notesImageAddPaths: (paths: string[]) => invoke<NoteImage[]>("notes_image_add_paths", { paths }),
  /** The kept JPEG. */
  notesImage: (id: string) => invoke<ArrayBuffer>("notes_image", { id }),
  /** Adds a line to today's note under the time; resolves to its id. */
  notesJot: (text: string) => invoke<string>("notes_jot", { text }),
  notesSearch: (query: string, folderId: string | null) =>
    invoke<NoteSearchHit[]>("notes_search", { query, folderId }),
  notesAsText: (id: string) => invoke<string>("notes_as_text", { id }),
  notesRemoveTicked: (id: string, revision: number) =>
    invoke<NoteSaved>("notes_remove_ticked", { id, revision }),
  /** Every open checklist item across the notes, grouped by when it's due. */
  notesTasks: () => invoke<NoteTask[]>("notes_tasks"),
  /** Ticks or unticks an item from the Tasks list; refused if its line changed. */
  notesTaskToggle: (id: string, line: number, text: string) =>
    invoke<NoteSaved>("notes_task_toggle", { id, line, text }),
  /** The BS date an `@word` just typed means (`tomorrow` → `Poush 7`), or null. */
  notesDueWords: (word: string) => invoke<string | null>("notes_due_words", { word }),
  /** A new folder: one of Notes' own, or with `parent` (the Links folder's
   * id) one inside Links. */
  notesCreateFolder: (name: string, parent: string | null = null) =>
    invoke<string>("notes_create_folder", { name, parent }),
  notesRenameFolder: (id: string, name: string) =>
    invoke<void>("notes_rename_folder", { id, name }),
  notesDeleteFolder: (id: string) => invoke<void>("notes_delete_folder", { id }),
  /** Romanized Nepali to Devanagari; unfinished words are left alone.
   * `before` is the line up to `text`, when `text` is only part of it. */
  notesTransliterate: (text: string, finished: boolean, before = "") =>
    invoke<string>("notes_transliterate", { text, finished, before }),
  /** Adds a line to the end of a note (the quick note, aimed past today's). */
  notesAddLine: (id: string, text: string) => invoke<void>("notes_add_line", { id, text }),
  /** The Notes window, opened on `id` if given. */
  notesOpenWindow: (id?: string) => invoke<void>("notes_open_window", { id: id ?? null }),
  /** Puts a note on the desktop, or brings its sticky forward. */
  notesStick: (id: string) => invoke<NoteSticky>("notes_stick", { id }),
  notesUnstick: (id: string) => invoke<void>("notes_unstick", { id }),
  /** The note's sticky, or null when it isn't on the desktop. */
  notesSticky: (id: string) => invoke<NoteSticky | null>("notes_sticky", { id }),
  notesStickyUpdate: (
    id: string,
    change: { onTop?: boolean; collapsed?: boolean; color?: string },
  ) =>
    invoke<NoteSticky>("notes_sticky_update", {
      id,
      onTop: change.onTop ?? null,
      collapsed: change.collapsed ?? null,
      color: change.color ?? null,
    }),
  quickNoteOpen: () => invoke<void>("quick_note_open"),
  quickNoteHide: () => invoke<void>("quick_note_hide"),
  globalShortcut: (target: ShortcutTarget) => invoke<GlobalShortcut>("global_shortcut", { target }),
  /** Keys as recorded, or `off`; refused with a code when they can't be used. */
  setGlobalShortcut: (target: ShortcutTarget, keys: string) =>
    invoke<void>("set_global_shortcut", { target, keys }),
  /** While Settings records keys, pressing ones in use mustn't open anything. */
  globalShortcutsRecording: (recording: boolean) =>
    invoke<void>("global_shortcuts_recording", { recording }),

  /** What the assistant can do; null in a build without one. */
  assistantInfo: () => invoke<AssistantInfo | null>("assistant_info"),
  /** Its window, ready to type; where nothing is downloaded yet, the page that
   * offers it. */
  /** With `listen` it starts listening at once, where it can. */
  assistantOpen: (listen = false) => invoke<void>("assistant_open", { listen }),
  /** What of the assistant is on this computer, and what is on its way. */
  assistantParts: () => invoke<AssistantParts | null>("assistant_parts"),
  /** Downloads one part, or null for whatever is missing. Refused unless the
   * terms were `agreed` to, now or before. */
  assistantPartsGet: (part: AssistantPart | null, agreed: boolean) =>
    invoke<void>("assistant_parts_get", { part, agreed }),
  assistantPartsPause: () => invoke<void>("assistant_parts_pause"),
  assistantPartsResume: () => invoke<void>("assistant_parts_resume"),
  assistantPartsCancel: () => invoke<void>("assistant_parts_cancel"),
  assistantPartsRemove: (part: AssistantPart) => invoke<void>("assistant_parts_remove", { part }),
  /** Gets the newer release now, however large it is. */
  assistantUpdate: () => invoke<void>("assistant_update"),
  assistantUpdateStop: () => invoke<void>("assistant_update_stop"),
  /** Not told of this one on Today any more. */
  assistantUpdateHide: () => invoke<void>("assistant_update_hide"),
  /** Whether small updates come by themselves. */
  assistantUpdatesItself: (itself: boolean) => invoke<void>("assistant_updates_itself", { itself }),
  assistantEnglishLetters: (english: boolean) =>
    invoke<void>("assistant_english_letters", { english }),
  assistantVoice: (voice: AssistantPart) => invoke<void>("assistant_voice", { voice }),
  /** The offer to download it was turned down: it isn't made again. */
  assistantDecline: () => invoke<void>("assistant_decline"),
  /** It answered something, so nobody has to be shown how any more. */
  assistantMet: () => invoke<void>("assistant_met"),
  /** The computer's own page for a microphone that was `refused`, or for
   * choosing another one. Linux has none. */
  assistantSoundSettings: (refused: boolean) =>
    invoke<void>("assistant_sound_settings", { refused }),
  /** Listens for one spoken request; answers once it has ended, and says
   * what the microphone does until then. */
  assistantListen: (onMicrophone: (now: AssistantMicrophone) => void) => {
    const microphone = new Channel<AssistantMicrophone>();
    microphone.onmessage = onMicrophone;
    return invoke<AssistantHeard>("assistant_listen", { microphone });
  },
  /** The sound, a WAV file, of a voice saying it. */
  assistantSay: (text: string) => invoke<ArrayBuffer>("assistant_say", { text }),
  /** Ends it early: keep what was said, or forget it. */
  assistantListenEnd: (keep: boolean) => invoke<void>("assistant_listen_end", { keep }),
  assistantAsk: (request: string) => invoke<AssistantReply>("assistant_ask", { request }),
  /** The spoken request on screen with its English words in English letters,
   * or null when it stays as it is. */
  assistantInEnglishLetters: () => invoke<string | null>("assistant_in_english_letters"),
  /** What comes after the thing on screen, now that this came of it; null when
   * that was all. */
  assistantNext: (results: string[]) =>
    invoke<AssistantReply | null>("assistant_next", { results }),
  /** Makes a change that was offered, once; refused when none was. Answers
   * with what takes that one back. */
  assistantConfirm: (yes: AssistantYes) => invoke<number>("assistant_confirm", { yes }),
  /** An answer was of use: it was copied, or its page opened. */
  assistantUsed: () => invoke<void>("assistant_used"),
  /** The id this computer's questions are shared under; null when none ever
   * was. */
  assistantSharedId: () => invoke<string | null>("assistant_shared_id"),
  assistantUndo: (id: number) => invoke<void>("assistant_undo", { id }),
  assistantHide: () => invoke<void>("assistant_hide"),
  /** `true` when the window opens upwards, with its bar at the bottom. */
  assistantFit: (height: number, bar: number, smoothly: boolean) =>
    invoke<boolean>("assistant_fit", { height, bar, smoothly }),
  /** Puts frosted glass behind the window, dark or light, or null for what the
   * system has. Whether there is any: without it the page has to be solid. */
  assistantGlass: (dark: boolean | null) => invoke<boolean>("assistant_glass", { dark }),
  /** Whether a click somewhere else leaves the window where it is. */
  assistantKeep: (keep: boolean) => invoke<void>("assistant_keep", { keep }),
  /** Moves the window with the pointer, until the button is let go. */
  assistantDrag: () => invoke<void>("assistant_drag"),
  /** The saved links and the folders inside Links. */
  linksList: () => invoke<LinksList>("links_list"),
  /** Saves a web address with a few words, in a folder inside Links (null
   * keeps a link already saved where it is). Saving one already saved
   * changes its words and folder rather than making a second. */
  linksSave: (address: string, words: string, folder: string | null) =>
    invoke<LinkSaved>("links_save", { address, words, folder }),
  /** Changes a saved link's address, its words, or both. Rejects, with
   * words to show, for text that isn't a link or a link already saved. */
  linksEdit: (id: string, address: string, words: string) =>
    invoke<LinkSaved>("links_edit", { id, address, words }),
  /** Reads the clipboard, in the shell, and saves the link on it. The page
   * never sees what was copied unless it was a link that got saved. */
  linksSaveCopied: () => invoke<QuickLink>("links_save_copied"),
  /** The save card "Save copied link" opened: what it is about, or null
   * once it is closed. Each change below answers with the card as it now is. */
  linkCard: () => invoke<LinkCardView | null>("link_card"),
  /** Saves the link on offer, or one pasted into a card that had none. */
  linkCardSave: (text: string) => invoke<LinkCardView>("link_card_save", { text }),
  /** The words in the box, held by the shell and kept when the card closes. */
  linkCardWords: (id: string, words: string) => invoke<void>("link_card_words", { id, words }),
  linkCardMove: (folder: string) => invoke<LinkCardView>("link_card_move", { folder }),
  /** Makes a folder inside Links and moves the link into it. */
  linkCardNewFolder: (name: string) => invoke<LinkCardView>("link_card_new_folder", { name }),
  /** Sets the reminder to one of the card's times, or takes that one off. */
  linkCardRemind: (when: string) => invoke<LinkCardView>("link_card_remind", { when }),
  linkCardUndo: () => invoke<LinkCardView>("link_card_undo"),
  linkCardPutBack: () => invoke<LinkCardView>("link_card_put_back"),
  /** Closes the card, its words kept. */
  linkCardClose: () => invoke<void>("link_card_close"),
  /** Whether a link copied in any app brings up a card offering to save it.
   * Null where this system can't (Linux), so no switch is shown. */
  linkOfferEnabled: () => invoke<boolean | null>("link_offer_enabled"),
  setLinkOfferEnabled: (enabled: boolean) => invoke<void>("set_link_offer_enabled", { enabled }),
  finishFocusBreak: (outcome: BreakOutcome) =>
    invoke<FocusSnapshot>("finish_focus_break", { outcome }),

  keeperSnapshot: () => invoke<KeeperSnapshot>("keeper_snapshot"),
  resolveKeeperDate: (input: KeeperDateInput) =>
    invoke<KeeperDate>("resolve_keeper_date", { input }),
  saveKeeperPerson: (person: KeeperPerson) =>
    invoke<KeeperSnapshot>("save_keeper_person", { person }),
  deleteKeeperPerson: (id: string) => invoke<KeeperSnapshot>("delete_keeper_person", { id }),
  saveKeeperItem: (item: KeeperItem) => invoke<KeeperSnapshot>("save_keeper_item", { item }),
  deleteKeeperItem: (id: string) => invoke<KeeperSnapshot>("delete_keeper_item", { id }),
  saveKeeperRecord: (record: KeeperRecordInput) =>
    invoke<KeeperSnapshot>("save_keeper_record", { record }),
  deleteKeeperRecord: (id: string) => invoke<KeeperSnapshot>("delete_keeper_record", { id }),
  advanceKeeperRecord: (id: string) => invoke<KeeperSnapshot>("advance_keeper_record", { id }),
  completeKeeperItem: (id: string) => invoke<KeeperSnapshot>("complete_keeper_item", { id }),
  listKeeperAttachments: (ownerKind: KeeperOwnerKind, ownerId: string) =>
    invoke<KeeperAttachment[]>("list_keeper_attachments", { ownerKind, ownerId }),
  summarizeKeeperAttachments: (ownerKind: KeeperOwnerKind) =>
    invoke<KeeperAttachmentSummary[]>("summarize_keeper_attachments", { ownerKind }),
  addKeeperAttachmentsFromPaths: (ownerKind: KeeperOwnerKind, ownerId: string, paths: string[]) =>
    invoke<KeeperAttachment[]>("add_keeper_attachments_from_paths", { ownerKind, ownerId, paths }),
  /** Raw bytes as the body — a pasted screenshot, without a JSON number array. */
  addKeeperAttachmentBytes: (ownerKind: KeeperOwnerKind, ownerId: string, bytes: Uint8Array) =>
    invoke<KeeperAttachment>("add_keeper_attachment_bytes", bytes, {
      headers: { "x-owner-kind": ownerKind, "x-owner-id": ownerId },
    }),
  /** The stored JPEG. */
  getKeeperAttachment: (id: string) => invoke<ArrayBuffer>("get_keeper_attachment", { id }),
  deleteKeeperAttachment: (id: string) => invoke<void>("delete_keeper_attachment", { id }),
  rotateKeeperAttachment: (id: string) =>
    invoke<KeeperAttachment>("rotate_keeper_attachment", { id }),
  exportKeeperAttachment: (id: string, destination: string) =>
    invoke<void>("export_keeper_attachment", { id, destination }),
  discardKeeperAttachments: (ownerKind: KeeperOwnerKind, ownerId: string) =>
    invoke<void>("discard_keeper_attachments", { ownerKind, ownerId }),
  openKeeperViewer: (ownerKind: KeeperOwnerKind, ownerId: string, index: number) =>
    invoke<void>("open_keeper_viewer", { ownerKind, ownerId, index }),

  recordUsage: (event: string) => invoke<void>("record_usage", { event }),
  getSetting: <T>(key: string) => invoke<T | null>("get_setting", { key }),
  setSetting: (key: string, value: unknown) => invoke<void>("set_setting", { key, value }),
  deleteSetting: (key: string) => invoke<void>("delete_setting", { key }),

  /** Days of use, while the one ask for momo is due. */
  momoAsk: () => invoke<number | null>("momo_ask"),
  momoAskAnswered: () => invoke<void>("momo_ask_answered"),

  reportError: (place: string, message: string, trace: string | null) =>
    invoke<void>("report_error", { place, message, trace }),

  groupNumber: (value: number, fractionDigits: number) =>
    invoke<string>("group_number", { value, fractionDigits }),

  convertLand: (value: number, from: LandUnit, to: LandUnit) =>
    invoke<number>("convert_land", { value, from, to }),
  landBreakdown: (value: number, from: LandUnit) =>
    invoke<LandBreakdown>("land_breakdown", { value, from }),
  convertWeight: (value: number, from: WeightUnit, to: WeightUnit) =>
    invoke<number>("convert_weight", { value, from, to }),
  /** Text in English letters as Nepali, word by word. `here` holds the
   * spellings chosen for single words of it, by their key. */
  typingRead: (text: string, keepEnglish: boolean, here: Record<string, string>) =>
    invoke<TypingPiece[]>("typing_read", { text, keepEnglish, here }),
  /** The spellings a word typed in English letters can be changed to. */
  typingChoices: (typed: string, keepEnglish: boolean) =>
    invoke<string[]>("typing_choices", { typed, keepEnglish }),
  /** Remembers the spelling chosen for a word, for next time. */
  typingRemember: (typed: string, spelling: string, keepEnglish: boolean) =>
    invoke<void>("typing_remember", { typed, spelling, keepEnglish }),
  /** How many chosen spellings are remembered. */
  typingRemembered: () => invoke<number>("typing_remembered"),
  typingForget: () => invoke<void>("typing_forget"),
  convertPreeti: (text: string, mode: PreetiMode) =>
    invoke<string>("convert_preeti", { text, mode }),
  /** A name in English letters, spelled in Devanagari letter by letter. */
  spellName: (name: string) => invoke<string>("spell_name", { name }),
  computeVat: (amount: number, inclusive: boolean) =>
    invoke<VatBreakdown>("compute_vat", { amount, inclusive }),
  computeInterest: (principal: number, annualRatePercent: number, years: number) =>
    invoke<InterestResult>("compute_interest", { principal, annualRatePercent, years }),

  exportBackup: (destination: string) => invoke<void>("export_backup", { destination }),
  importBackup: (source: string) => invoke<{ database: boolean }>("import_backup", { source }),
  isFirstRun: () => invoke<boolean>("is_first_run"),
  markLaunched: () => invoke<void>("mark_launched"),

  notificationPermission: () => invoke<PermissionState>("notification_permission"),
  requestNotificationPermission: () => invoke<PermissionState>("request_notification_permission"),
  getNotificationOptions: () => invoke<NotificationOptions>("get_notification_options"),
  /** The user saw today's reading for their sign: no morning reminder today. */
  rashifalRead: () => invoke<void>("rashifal_read"),
  pauseReminders: (pause: PauseFor | null) =>
    invoke<NotificationOptions>("pause_reminders", { pause }),
  setNotificationOptions: (options: NotificationOptions) =>
    invoke<PlannedNotification[]>("set_notification_options", { options }),
  pendingNotifications: () => invoke<PlannedNotification[]>("pending_notifications"),
  currentReminder: () => invoke<ReminderCardView | null>("current_reminder"),
  /** Fits the calling card's window to `height`, moving it up if it would run off screen. */
  fitCard: (height: number) => invoke<void>("fit_card", { height }),
  /** `open` is the screen to show in the popover; null just dismisses. */
  dismissReminder: (open: string | null) => invoke<void>("dismiss_reminder", { open }),
  previewReminderCard: () => invoke<void>("preview_reminder_card"),

  isAutostartEnabled: () => invoke<boolean>("is_autostart_enabled"),
  setAutostart: (enabled: boolean) => invoke<boolean>("set_autostart", { enabled }),
  setDockIconVisible: (visible: boolean) => invoke<void>("set_dock_icon_visible", { visible }),
  isDockIconVisible: () => invoke<boolean>("is_dock_icon_visible"),
  /** False in every dev build and any release built without a signing key. */
  updaterEnabled: () => invoke<boolean>("updater_enabled"),
  /** How this copy updates: quietly, after a password prompt, or by hand. */
  updateInstallKind: () => invoke<UpdateInstallKind>("update_install_kind"),

  /** All three bazar feeds. Cached in Rust; `refresh` forces a refetch. */
  getBazar: (refresh = false) => invoke<Bazar>("get_bazar", { refresh }),

  getStocks: (refresh = false) => invoke<LoadState<StockMarketSnapshot>>("get_stocks", { refresh }),
  stockPortfolio: (prices: StockPrice[]) => invoke<StockPortfolio>("stock_portfolio", { prices }),
  estimateStockTrade: (
    id: string | null,
    symbol: string,
    kind: StockTransactionKind,
    source: StockAcquisitionSource | null,
    tradeDate: string,
    quantity: number,
    price: number,
    fees: number | null,
  ) =>
    invoke<StockTradeEstimate>("estimate_stock_trade", {
      id,
      symbol,
      kind,
      source,
      tradeDate,
      quantity,
      price,
      fees,
    }),
  saveStockTransaction: (
    input: {
      id: string;
      symbol: string;
      kind: StockTransactionKind;
      source: StockAcquisitionSource | null;
      tradeDate: string;
      quantity: number;
      price: number;
      fees: number | null;
      note: string;
    },
    prices: StockPrice[],
  ) => invoke<StockPortfolio>("save_stock_transaction", { ...input, prices }),
  deleteStockTransaction: (id: string, prices: StockPrice[]) =>
    invoke<StockPortfolio>("delete_stock_transaction", { id, prices }),
  /** CDSC's current-issue list; cached for half an hour, `refresh` forces a live pull. */
  getIpos: (refresh = false) => invoke<LoadState<IpoSnapshot>>("get_ipos", { refresh }),

  /** NEA's offices, for the electricity bill's setup. */
  neaOffices: () => invoke<LoadState<NeaOffice[]>>("nea_offices"),
  getNeaAccount: () => invoke<NeaAccount | null>("get_nea_account"),
  /** Checks the numbers with NEA before saving; rejects with a readable reason. */
  setNeaAccount: (account: NeaAccount) =>
    invoke<ElectricityStatement>("set_nea_account", { account }),
  clearNeaAccount: () => invoke<void>("clear_nea_account"),
  /** The saved account's bills; `unavailable` when none is saved. */
  getElectricity: (refresh = false) =>
    invoke<LoadState<ElectricityStatement>>("get_electricity", { refresh }),

  getBoidAccounts: () => invoke<BoidAccount[]>("get_boid_accounts"),
  /** Saves the whole list, up to 10; rejects with a readable reason. */
  setBoidAccounts: (accounts: BoidAccount[]) =>
    invoke<BoidAccount[]>("set_boid_accounts", { accounts }),
  /** Allotments and dividends for every BOID; a new BOID's first check takes ~30s. */
  getBoidReport: (refresh = false) => invoke<LoadState<BoidReport>>("get_boid_report", { refresh }),
  getWorldlinkAccounts: () => invoke<WorldLinkAccount[]>("get_worldlink_accounts"),
  /** Checks the username with WorldLink first; rejects with a readable reason. */
  addWorldlinkAccount: (account: WorldLinkAccount) =>
    invoke<InternetStatus>("add_worldlink_account", { account }),
  renameWorldlinkAccount: (username: string, label: string) =>
    invoke<WorldLinkAccount[]>("rename_worldlink_account", { username, label }),
  removeWorldlinkAccount: (username: string) =>
    invoke<WorldLinkAccount[]>("remove_worldlink_account", { username }),
  /** Every saved WorldLink account, each with its own load state. */
  getInternet: (refresh = false) => invoke<InternetAccount[]>("get_internet", { refresh }),

  /** Today's word puzzle, with any guesses already made. */
  /** The word under way, or a new one. */
  shabdaGet: () => invoke<ShabdaView>("shabda_get"),
  /** Tries one letter of the pad. */
  shabdaLetter: (letter: string) => invoke<ShabdaView>("shabda_letter", { letter }),
  /** The next word; one left unfinished counts as lost. */
  shabdaNext: () => invoke<ShabdaView>("shabda_next"),
  /** Shows one more letter of the word, for a life. */
  shabdaHint: () => invoke<ShabdaView>("shabda_hint"),

  quizGet: () => invoke<QuizView>("quiz_get"),
  /** A round of ten from one topic, or `null` for all. */
  quizStart: (topic: QuizCategory | null) => invoke<QuizView>("quiz_start", { topic }),
  quizAnswer: (place: number) => invoke<QuizView>("quiz_answer", { place }),
  quizNext: () => invoke<QuizView>("quiz_next"),
  quizQuit: () => invoke<QuizView>("quiz_quit"),
  /** Today's question of the day; null when the quiz has none. */
  quizDaily: () => invoke<QuizDaily | null>("quiz_daily"),
  quizDailyAnswer: (place: number) => invoke<QuizDaily | null>("quiz_daily_answer", { place }),
  quizDailyEnable: (enabled: boolean) => invoke<void>("quiz_daily_enable", { enabled }),

  sudokuGet: () => invoke<SudokuView>("sudoku_get"),
  sudokuNew: (level: SudokuLevel) => invoke<SudokuView>("sudoku_new", { level }),
  /** Puts `digit` in `cell` (0–35), 0 to clear. */
  sudokuSet: (cell: number, digit: number) => invoke<SudokuView>("sudoku_set", { cell, digit }),

  baghGet: () => invoke<BaghView>("bagh_get"),
  baghNew: (player: BaghPiece, level: BaghLevel) => invoke<BaghView>("bagh_new", { player, level }),
  /** The player's move (`from` null to place a goat) and the computer's answer. */
  baghPlay: (from: number | null, to: number) => invoke<BaghView>("bagh_play", { from, to }),

  kataGet: () => invoke<KataView>("kata_get"),
  /** A new game at `level`; who opens alternates. */
  kataNew: (level: KataLevel) => invoke<KataView>("kata_new", { level }),
  /** The player's move (cell 0–8) and the computer's answer. */
  kataPlay: (cell: number) => invoke<KataView>("kata_play", { cell }),

  rpsGet: () => invoke<RpsView>("rps_get"),
  /** A new match at `level`, the computer's first hand already locked. */
  rpsNew: (level: RpsLevel) => invoke<RpsView>("rps_new", { level }),
  /** Throws your hand against the one the computer had locked. */
  rpsThrow: (hand: RpsHand) => invoke<RpsView>("rps_throw", { hand }),

  saapGet: () => invoke<SaapView>("saap_get"),
  /** A new game; the computer's opening rolls come back to replay. */
  saapNew: () => invoke<SaapView>("saap_new"),
  /** Your roll and the computer's answer, every move in order. */
  saapRoll: () => invoke<SaapView>("saap_roll"),

  chungiGet: () => invoke<ChungiView>("chungi_get"),
  /** A finished run: kicks kept up, and how many were perfect. */
  chungiRecord: (mode: ChungiMode, kicks: number, perfect: number) =>
    invoke<ChungiView>("chungi_record", { mode, kicks, perfect }),

  jhandiGet: () => invoke<JhandiView>("jhandi_get"),
  /** Rolls the six dice for `bets`, a stake per face in the mat's order. */
  jhandiRoll: (bets: number[]) => invoke<JhandiView>("jhandi_roll", { bets }),
  /** A new purse, once the old one is empty. */
  jhandiRefill: () => invoke<JhandiView>("jhandi_refill"),
  /** A fresh start: a new purse in place of what is left. The record stays. */
  jhandiStartOver: () => invoke<JhandiView>("jhandi_start_over"),

  jobSources: () => invoke<JobSourceInfo[]>("job_sources"),
  getJobs: (source: JobSource, refresh = false) =>
    invoke<LoadState<JobVacancy[]>>("get_jobs", { source, refresh }),
  /** Services and quotas one advertisement covers (Lok Sewa only). */
  jobDetail: (id: string) => invoke<JobDetailPart[]>("job_detail", { id }),
  /** Vacancies just shown, so they stop counting as new next time. */
  markJobsSeen: (ids: string[]) => invoke<void>("mark_jobs_seen", { ids }),
  /** A reminder the morning before a vacancy's last day to apply. */
  remindJobDeadline: (id: string) => invoke<void>("remind_job_deadline", { id }),
  forgetJobDeadline: (id: string) => invoke<void>("forget_job_deadline", { id }),
  /** ShareHub's upcoming book closures; cached for an hour, `refresh` forces a live pull. */
  getDividends: (refresh = false) =>
    invoke<LoadState<DividendSnapshot>>("get_dividends", { refresh }),
  /** Every mutual fund's latest NAV, from ShareHub or ShareSansar; `refresh` forces a live pull. */
  getMutualFunds: (refresh = false) =>
    invoke<LoadState<MutualFundSnapshot>>("get_mutual_funds", { refresh }),
  getFundNavHistory: (symbol: string, refresh = false) =>
    invoke<LoadState<NavHistory>>("get_fund_nav_history", { symbol, refresh }),
  /** The top coins by market value, in US dollars, from CoinPaprika or Binance; `refresh` forces a live pull. */
  getCrypto: (refresh = false) => invoke<LoadState<CryptoSnapshot>>("get_crypto", { refresh }),
  /** One coin's price over the last 1, 7, 30 or 365 days. */
  /** Named coins whatever their rank: starred ones outside the list, and one
   * opened from search. */
  getCryptoCoins: (ids: string[]) => invoke<LoadState<CryptoCoin[]>>("get_crypto_coins", { ids }),
  /** Every coin CoinPaprika knows, by name or ticker. */
  /** New ids for coins starred under CoinGecko's old ones, `{ old: new }`. */
  cryptoCurrentIds: (ids: string[]) =>
    invoke<Record<string, string>>("crypto_current_ids", { ids }),
  searchCrypto: (query: string) => invoke<LoadState<CryptoSearchHit[]>>("search_crypto", { query }),
  /** One share's price over `range`: `1d` (the latest session), `1w`, `1m`, `3m`, `1y`, `5y`. */
  /** One company's EPS, P/E, book value, dividends and the rest, from Merolagani. */
  getStockFundamentals: (symbol: string) =>
    invoke<LoadState<StockFundamentals>>("get_stock_fundamentals", { symbol }),
  getStockChart: (symbol: string, range: string) =>
    invoke<LoadState<StockChart>>("get_stock_chart", { symbol, range }),
  getCryptoChart: (id: string, days: number) =>
    invoke<LoadState<CryptoChart>>("get_crypto_chart", { id, days }),
  /** Every fund's SIP payment schedule, soonest first. Each change below
   * answers with the same list, already updated. */
  sipStatuses: () => invoke<SipStatus[]>("sip_statuses"),
  setSip: (
    symbol: string,
    name: string,
    day: number,
    amount: number | null,
    remindDays: number[],
  ) => invoke<SipStatus[]>("set_sip", { symbol, name, day, amount, remindDays }),
  removeSip: (symbol: string) => invoke<SipStatus[]>("remove_sip", { symbol }),
  markSipPaid: (symbol: string) => invoke<SipStatus[]>("mark_sip_paid", { symbol }),
  remindSipTomorrow: (symbol: string) => invoke<SipStatus[]>("remind_sip_tomorrow", { symbol }),
  /** NEPSE a minute at a time through its latest session, from ShareHub. */
  getNepseIntraday: (refresh = false) =>
    invoke<LoadState<IndexIntraday>>("get_nepse_intraday", { refresh }),

  getRashifal: (refresh = false) =>
    invoke<LoadState<RashifalSnapshot>>("get_rashifal", { refresh }),
  /** Readings for a span: daily is the same feed as `getRashifal`. */
  getRashifalPeriod: (period: RashifalPeriod, refresh = false) =>
    invoke<LoadState<RashifalSnapshot>>("get_rashifal_period", { period, refresh }),

  /** Weather for a place id; the home place when `location` is left out. */
  getWeather: (refresh = false, location?: string) =>
    invoke<LoadState<WeatherSnapshot>>("get_weather", { refresh, location }),
  /** Every place weather can be shown for, bundled in the app. */
  listPlaces: () => invoke<Place[]>("list_places"),

  getForex: (refresh = false) => invoke<LoadState<ForexSnapshot>>("get_forex", { refresh }),
  /** A year of NRB daily rates for every currency, for the chart. */
  /** A year of hallmark gold and silver per tola, for the chart. */
  getMetalHistory: (refresh = false) =>
    invoke<LoadState<MetalHistory>>("get_metal_history", { refresh }),
  getForexHistory: (refresh = false) =>
    invoke<LoadState<ForexHistory>>("get_forex_history", { refresh }),

  getNews: (refresh = false) => invoke<LoadState<NewsDigest>>("get_news", { refresh }),
  /** The current headlines about `query`, typed in either script. */
  searchNews: (query: string) => invoke<LoadState<NewsDigest>>("search_news", { query }),
  getAnnouncement: (refresh = false) =>
    invoke<LoadState<AnnouncementResponse>>("get_announcement", { refresh }),
  dismissAnnouncement: (id: string) => invoke<void>("dismiss_announcement", { id }),
  /** Shows the popover at an in-app route, from a card. */
  openScreen: (route: string) => invoke<void>("open_screen", { route }),
  /** A break card's quiet line about a screen not opened yet, if one is due. */
  breakTip: (preview: boolean) => invoke<BreakTip | null>("break_tip", { preview }),
  /** The signed remote config: what's installed, and when it was checked. */
  remoteConfigStatus: () => invoke<RemoteConfigStatus>("remote_config_status"),
  /** Checks for new config now, whatever the schedule says. */
  checkRemoteConfig: () => invoke<RemoteConfigStatus>("check_remote_config"),
  /** Phone numbers, sites and keeper templates, from the directory pack. */
  configDirectory: () => invoke<DirectoryResponse>("config_directory"),
  /** Every government office and its contacts, from the offices pack. */
  configOffices: () => invoke<OfficesResponse>("config_offices"),
  /** An update is installed; the shell restarts into it at a quiet moment. */
  updateInstalled: () => invoke<void>("update_installed"),
  /** Fits the update window to its page's height, in logical pixels. */
  fitUpdateWindow: (height: number) => invoke<void>("fit_update_window", { height }),
  /** Windows: an update is downloaded; the shell asks for the install at a quiet moment. */
  updateDownloaded: () => invoke<void>("update_downloaded"),
  /** So an automatic restart never cuts off the radio. */
  setAudioPlaying: (playing: boolean) => invoke<void>("set_audio_playing", { playing }),
  /** The source picker's options — static, named in Rust. */
  newsSources: () => invoke<NewsSourceInfo[]>("news_sources"),
  newsFollows: () => invoke<NewsFollows>("news_follows"),
  /** `null` stops following. */
  setNewsFollow: (source: string, mode: NewsFollowMode | null) =>
    invoke<NewsFollows>("set_news_follow", { source, mode }),
  setNewsDailyTimes: (times: number[]) => invoke<NewsFollows>("set_news_daily_times", { times }),
  setNewsEveryHours: (hours: number) => invoke<NewsFollows>("set_news_every_hours", { hours }),
  priceAlerts: () => invoke<PriceAlert[]>("price_alerts"),
  /** A new alert, or a changed one (armed again) when `input.id` names it. */
  setPriceAlert: (input: PriceAlertInput) => invoke<PriceAlert[]>("set_price_alert", { input }),
  deletePriceAlert: (id: string) => invoke<PriceAlert[]>("delete_price_alert", { id }),

  getStations: (refresh = false) => invoke<LoadState<RadioDirectory>>("get_stations", { refresh }),
  /** Resolved per station, on play — the directory lists around 270 of them. */
  stationStream: (slug: string) => invoke<string>("station_stream", { slug }),

  /** Redraws the menu-bar label after a preference it reads has changed. */
  refreshTray: () => invoke<void>("refresh_tray"),
  /** Sajilo's own GNOME top-bar button: `null` outside GNOME, else whether it's on. */
  gnomeButton: () => invoke<boolean | null>("gnome_button"),
  /** Switches the GNOME top-bar button; resolves to whether it took. */
  setGnomeButton: (on: boolean) => invoke<boolean>("set_gnome_button", { on }),
  /** Shows "Restart to update" in the tray menu, or removes it with `null`. */
  setTrayUpdate: (label: string | null) => invoke<void>("set_tray_update", { label }),

  /** The popover is alwaysOnTop, so it must dismiss itself after opening an
   * external link or it buries the newly opened browser window. */
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),
  hidePopover: () => invoke<void>("hide_popover"),
  /** Whether the pointer is over the popover; the shell weighs it before
   * reading a focus-out as a click away. */
  popoverPointer: (over: boolean) => invoke<void>("popover_pointer", { over }),
  /** The header's pin: whether the popover is kept open and movable. */
  popoverKept: () => invoke<boolean>("popover_kept"),
  setPopoverKept: (kept: boolean) => invoke<void>("set_popover_kept", { kept }),
  /** Whether a pinned popover floats above other apps. */
  popoverPinnedOnTop: () => invoke<boolean>("popover_pinned_on_top"),
  setPopoverPinnedOnTop: (on: boolean) => invoke<void>("set_popover_pinned_on_top", { on }),
  popoverMiniOnTop: () => invoke<boolean>("popover_mini_on_top"),
  setPopoverMiniOnTop: (on: boolean) => invoke<void>("set_popover_mini_on_top", { on }),
  popoverMini: () => invoke<boolean>("popover_mini"),
  setPopoverMini: (mini: boolean) => invoke<void>("set_popover_mini", { mini }),
  pinPopover: (pinned: boolean) => invoke<void>("pin_popover", { pinned }),
};
