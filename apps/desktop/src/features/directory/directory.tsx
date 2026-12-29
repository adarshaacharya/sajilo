import { type ReactNode, useDeferredValue, useEffect, useMemo, useState } from "react";
import { useHeaderInner } from "../../shared/components/header-slot";
import { Icon, type IconName } from "../../shared/components/icon";
import { SearchField } from "../../shared/components/search-field";
import { Segmented } from "../../shared/components/segmented";
import { StateBanner } from "../../shared/components/state-banner";
import { useSettings } from "../../shared/context/settings-context";
import { useDirectory } from "../../shared/lib/directory";
import { searchDirectory } from "../../shared/lib/directory-search";
import { openExternalLink } from "../../shared/lib/external-link";
import { digits } from "../../shared/lib/numerals";
import { loadOffices, useOffices } from "../../shared/lib/offices";
import { usePlaces } from "../../shared/lib/places";
import { track } from "../../shared/lib/usage";
import type { Office } from "../../types/api/Office";
import { DirectoryIcon } from "./_components/directory-icon";
import { OfficeRow } from "./_components/office-row";
import { OfficesBrowse } from "./_components/offices-browse";
import type { Category, Contact, DirectorySection, Website, WebsiteType } from "./_lib/directory";
import type { OfficeList } from "./_lib/office-lists";
import { useDistrict } from "./_lib/use-district";

/** Search results shown before asking for the rest. */
const RESULTS = 30;
const NO_OFFICES: Office[] = [];

/**
 * Who to call and which site to open: helplines, official services, and every
 * government office. One search covers all three, so nobody has to know
 * which of them a thing is filed under.
 */
export function Directory() {
  const { t } = useSettings();
  const [section, setSection] = useState<DirectorySection>("phones");
  // A list of offices is a step inside: back closes it first.
  const [list, setList] = useState<OfficeList | null>(null);
  useHeaderInner(list && { title: t(`offices.${list}`), onBack: () => setList(null) });
  const [query, setQuery] = useState("");
  const searching = query.trim().length > 0;
  useEffect(() => track(`tab.directory.${section}`), [section]);
  useEffect(() => {
    if (searching) track("action.directory-search");
  }, [searching]);

  if (list) return <Offices list={list} onList={setList} />;
  return (
    <div className="min-w-0 space-y-2.5">
      <SearchField value={query} onChange={setQuery} placeholder={t("directory.search")} />
      {searching ? (
        <Results query={query} />
      ) : (
        <>
          <Segmented
            options={[
              { id: "phones", label: t("directory.phones") },
              { id: "websites", label: t("directory.websites") },
              { id: "offices", label: t("directory.offices") },
            ]}
            value={section}
            onChange={setSection}
            label={t("screen.directory")}
          />
          {section === "phones" && <Phones />}
          {section === "websites" && <Websites />}
          {section === "offices" && <Offices list={null} onList={setList} />}
        </>
      )}
    </div>
  );
}

function Phones() {
  const { t } = useSettings();
  const { contacts } = useDirectory();
  const [category, setCategory] = useState<Category | "all">("all");
  return (
    <>
      <Segmented
        options={[
          { id: "all", label: t("directory.all") },
          { id: "emergency", label: t("directory.emergency") },
          { id: "government", label: t("directory.government") },
          { id: "health", label: t("directory.health") },
          { id: "utility", label: t("directory.utility") },
        ]}
        value={category}
        onChange={setCategory}
        label={t("directory.phone-kind")}
      />
      <section className="space-y-1.5" aria-label={t("directory.phones")}>
        {contacts
          .filter((contact) => category === "all" || contact.category === category)
          .map((contact) => (
            <ContactRow key={contact.number} contact={contact} />
          ))}
      </section>
      <Note>{t("emergency.source-note")}</Note>
    </>
  );
}

function Websites() {
  const { t } = useSettings();
  const { websites } = useDirectory();
  const [type, setType] = useState<WebsiteType | "all">("all");
  return (
    <>
      <Segmented
        options={[
          { id: "all", label: t("directory.all") },
          { id: "checker", label: t("directory.checkers") },
          { id: "portal", label: t("directory.portals") },
          { id: "app", label: t("directory.apps") },
        ]}
        value={type}
        onChange={setType}
        label={t("directory.website-kind")}
      />
      <section className="space-y-1.5" aria-label={t("directory.websites")}>
        {websites
          .filter((website) => type === "all" || website.type === type)
          .map((website) => (
            <WebsiteRow key={website.url} website={website} />
          ))}
      </section>
      <Note>{t("directory.website-note")}</Note>
    </>
  );
}

function Offices({
  list,
  onList,
}: {
  list: OfficeList | null;
  onList: (list: OfficeList) => void;
}) {
  const offices = useOffices();
  if (offices.status !== "ready") return <OfficesPending status={offices.status} />;
  return <OfficesBrowse pack={offices.pack} list={list} onOpen={onList} />;
}

function OfficesPending({ status }: { status: "loading" | "failed" }) {
  return (
    <StateBanner
      state={
        status === "failed" ? { status, message: "the office list could not be read" } : { status }
      }
      onRetry={() => void loadOffices()}
    >
      {null}
    </StateBanner>
  );
}

/** What the question is about first, then whatever else carries its words. */
function Results({ query }: { query: string }) {
  const { t, language } = useSettings();
  const directory = useDirectory();
  const offices = useOffices();
  const places = usePlaces();
  const [district] = useDistrict();
  const needle = useDeferredValue(query).trim();
  const pack = offices.status === "ready" ? offices.pack : null;

  const found = useMemo(
    () =>
      searchDirectory(needle, {
        directory,
        offices: pack?.offices ?? NO_OFFICES,
        places,
        district,
      }),
    [needle, directory, pack, places, district],
  );
  const { needs, contacts, websites } = found;
  const total = needs.length + contacts.length + websites.length + found.offices.length;
  if (total === 0 && pack) {
    return (
      <p className="px-1 py-6 text-center text-[11px] text-text-muted">{t("directory.none")}</p>
    );
  }
  const readOn = pack?.readOn ?? "";
  return (
    <div className="space-y-3">
      {found.closest && (
        <p className="px-0.5 text-[11px] text-text-muted">{t("directory.closest")}</p>
      )}
      {needs.map((item) => (
        <ResultGroup
          key={item.need.id}
          title={language === "ne" ? item.need.titleNe : item.need.title}
        >
          <ContactRows contacts={item.contacts} />
          <WebsiteRows websites={item.websites} />
          {item.offices.length > 0 && (
            <OfficeResults key={needle} offices={item.offices} readOn={readOn} />
          )}
        </ResultGroup>
      ))}
      {contacts.length > 0 && (
        <ResultGroup title={t("directory.phones")} count={contacts.length}>
          <ContactRows contacts={contacts} />
        </ResultGroup>
      )}
      {websites.length > 0 && (
        <ResultGroup title={t("directory.websites")} count={websites.length}>
          <WebsiteRows websites={websites} />
        </ResultGroup>
      )}
      {offices.status !== "ready" && <OfficesPending status={offices.status} />}
      {found.offices.length > 0 && (
        <ResultGroup title={t("directory.offices")} count={found.offices.length}>
          <OfficeResults key={needle} offices={found.offices} readOn={readOn} />
        </ResultGroup>
      )}
    </div>
  );
}

function ContactRows({ contacts }: { contacts: Contact[] }) {
  return contacts.map((contact) => <ContactRow key={contact.number} contact={contact} />);
}

function WebsiteRows({ websites }: { websites: Website[] }) {
  return websites.map((website) => <WebsiteRow key={website.url} website={website} />);
}

function OfficeResults({ offices, readOn }: { offices: Office[]; readOn: string }) {
  const { t, numerals } = useSettings();
  const [all, setAll] = useState(false);
  const shown = all ? offices : offices.slice(0, RESULTS);
  return (
    <>
      <ul className="surface-card divide-y divide-border/55 overflow-hidden">
        {shown.map((office) => (
          <OfficeRow key={office.id} office={office} readOn={readOn} showPlace />
        ))}
      </ul>
      {shown.length < offices.length && (
        <button type="button" onClick={() => setAll(true)} className="more-edit">
          {t("directory.show-all").replace("{n}", digits(offices.length, numerals))}
        </button>
      )}
    </>
  );
}

function ResultGroup({
  title,
  count,
  children,
}: {
  title: string;
  /** Left out under a need, where every row is an answer. */
  count?: number;
  children: ReactNode;
}) {
  const { numerals } = useSettings();
  return (
    <section className="space-y-1.5" aria-label={title}>
      <h2 className="flex justify-between px-0.5 text-[11px] font-semibold text-text-secondary">
        {title}
        {count !== undefined && (
          <span className="font-normal tabular-nums text-text-muted">
            {digits(count, numerals)}
          </span>
        )}
      </h2>
      {children}
    </section>
  );
}

function Note({ children }: { children: ReactNode }) {
  return <p className="px-0.5 text-[10px] leading-relaxed text-text-muted">{children}</p>;
}

function ContactRow({ contact }: { contact: Contact }) {
  const { language } = useSettings();
  const isNepali = language === "ne";
  return (
    <a
      href={`tel:${contact.number.replaceAll("-", "")}`}
      className="surface-card group flex cursor-pointer items-center gap-2 p-2 transition-colors hover:bg-surface-hover"
    >
      <DirectoryIcon name="phone" urgent={contact.tone === "urgent"} />
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[12px] font-medium">
          {isNepali ? contact.nameNe : contact.name}
        </span>
        <span className="block truncate text-[10px] text-text-muted">
          {isNepali ? contact.descriptionNe : contact.description}
        </span>
      </span>
      <span className="shrink-0 pr-1 text-[13px] font-semibold tabular-nums text-[color:var(--color-accent-mark)]">
        {contact.number}
      </span>
    </a>
  );
}

const SERVICE_ICONS: Record<WebsiteType, IconName> = {
  checker: "checklist",
  portal: "globe",
  app: "mobileApp",
};

function WebsiteRow({ website }: { website: Website }) {
  const { language, t } = useSettings();
  const isNepali = language === "ne";
  const name = isNepali ? website.nameNe : website.name;
  return (
    <button
      type="button"
      onClick={() => openExternalLink(website.url)}
      aria-label={`${name} — ${t("directory.open")}`}
      className="surface-card group flex w-full cursor-pointer items-center gap-2 p-2 text-left transition-colors hover:bg-surface-hover"
    >
      <DirectoryIcon name={SERVICE_ICONS[website.type]} />
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[12px] font-medium">{name}</span>
        <span className="block truncate text-[10px] text-text-muted">
          {isNepali ? website.descriptionNe : website.description}
        </span>
      </span>
      <Icon
        name="openExternal"
        className="mr-1 size-2.5 shrink-0 text-text-muted opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"
      />
    </button>
  );
}
