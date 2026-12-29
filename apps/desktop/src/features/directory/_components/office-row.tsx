import { type ReactNode, useEffect, useState } from "react";
import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { openExternalLink } from "../../../shared/lib/external-link";
import { officeName, siteOf } from "../../../shared/lib/offices";
import { usePlaces } from "../../../shared/lib/places";
import { track } from "../../../shared/lib/usage";
import type { Office } from "../../../types/api/Office";
import type { OfficeEmail } from "../../../types/api/OfficeEmail";
import type { OfficePerson } from "../../../types/api/OfficePerson";
import type { OfficePhone } from "../../../types/api/OfficePhone";
import type { SocialNetwork } from "../../../types/api/SocialNetwork";
import { copyText } from "../../tools/_components/result-card";
import { listOf, officeIcon } from "../_lib/office-lists";
import { DirectoryIcon } from "./directory-icon";

/** Lines of one kind shown before "Show all": one office lists 28 phones. */
const LINES = 4;

/** The networks' own names, the same in both languages. */
const NETWORKS: Record<SocialNetwork, string> = {
  facebook: "Facebook",
  x: "X",
  youtube: "YouTube",
  instagram: "Instagram",
  tiktok: "TikTok",
  linkedin: "LinkedIn",
};

/**
 * An office, told apart from a website by its building and its chevron: a tap
 * opens its card here, and the site is one of the things on that card.
 */
export function OfficeRow({
  office,
  readOn,
  showPlace = false,
}: {
  office: Office;
  readOn: string;
  /** Say where it is or what it is filed under: a search result needs it, a
   * list already under that heading doesn't. */
  showPlace?: boolean;
}) {
  const { t, language } = useSettings();
  const [open, setOpen] = useState(false);
  const place = useOfficePlace(office);

  return (
    <li>
      <button
        type="button"
        onClick={() => {
          setOpen(!open);
          if (!open) track("action.office-open");
        }}
        aria-expanded={open}
        className="flex w-full items-center gap-2 p-2 text-left transition-colors hover:bg-surface-hover"
      >
        <DirectoryIcon name={officeIcon(office.kind)} />
        <span className="min-w-0 flex-1">
          <span
            className={`block text-[12px] font-medium leading-snug ${open ? "" : "line-clamp-2"}`}
          >
            {officeName(office, language)}
          </span>
          {showPlace && (
            <span className="block truncate text-[10px] text-text-muted">
              {place ?? t(`offices.${listOf(office.kind)}`)}
            </span>
          )}
        </span>
        <Icon
          name={open ? "chevronUp" : "chevronDown"}
          className="mr-1 size-2.5 shrink-0 text-text-muted"
        />
      </button>
      {open && <OfficeDetail office={office} place={place} readOn={readOn} />}
    </li>
  );
}

function OfficeDetail({
  office,
  place,
  readOn,
}: {
  office: Office;
  place: string | null;
  readOn: string;
}) {
  const { t, language } = useSettings();
  const { phones = [], fax = [], emails = [], people = [], social = [], website } = office;
  const { whatsapp, viber, complaints } = office;
  const complainAt = complaints?.url;
  const source = office.source ?? office.website;
  const read = new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    year: "numeric",
  }).format(new Date(`${readOn}T00:00:00`));

  return (
    <div className="space-y-2.5 px-3 pt-1 pb-3">
      <div className="flex flex-wrap items-center gap-1.5">
        {website ? (
          <button
            type="button"
            onClick={() => openExternalLink(website)}
            aria-label={`${t("offices.open-site")}: ${siteOf(website)}`}
            title={t("offices.open-site")}
            className="settings-btn max-w-full"
          >
            <Icon name="globe" className="size-3 shrink-0 text-[color:var(--color-accent-mark)]" />
            <span className="truncate">{siteOf(website)}</span>
          </button>
        ) : (
          <span className="text-[11px] text-text-muted">{t("offices.no-site")}</span>
        )}
        <CopyButton text={() => asText(office, place, language, t)} />
        {complainAt && (
          <button
            type="button"
            onClick={() => openExternalLink(complainAt)}
            className="settings-btn"
          >
            <Icon name="compose" className="size-3" />
            {t("offices.complain")}
          </button>
        )}
      </div>

      <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1.5 text-[11px]">
        <Lines label={t("offices.phone")} items={phones}>
          {(phone) => <Phone key={phone.number} phone={phone} />}
        </Lines>
        <Lines label="WhatsApp" items={whatsapp ? [whatsapp] : []}>
          {(phone) => <WhatsApp key={phone.number} phone={phone} />}
        </Lines>
        <Lines label="Viber" items={viber ? [viber] : []}>
          {(phone) => <Phone key={phone.number} phone={phone} />}
        </Lines>
        <Lines label={t("offices.fax")} items={fax}>
          {(number) => (
            <span key={number} className="block tabular-nums select-text">
              {number}
            </span>
          )}
        </Lines>
        <Lines label={t("offices.email")} items={emails}>
          {(email) => <Email key={email.address} email={email} />}
        </Lines>
        {(office.address || place) && (
          <Lines label={t("offices.address")} items={[office.address ?? place ?? ""]}>
            {(address) => <span key={address}>{address}</span>}
          </Lines>
        )}
        {people.map((person) => (
          <Person key={`${person.name}:${person.roles[0]}`} person={person} />
        ))}
        {(complaints?.phones || complaints?.emails) && (
          <Lines
            label={t("offices.complaints")}
            items={[
              ...(complaints.phones ?? []).map((phone) => (
                <Phone key={phone.number} phone={phone} />
              )),
              ...(complaints.emails ?? []).map((address) => (
                <Email key={address} email={{ address }} />
              )),
            ]}
          >
            {(line) => line}
          </Lines>
        )}
        {social.length > 0 && (
          <>
            <dt className="text-text-muted">{t("offices.social")}</dt>
            <dd className="flex min-w-0 flex-wrap gap-x-2.5 gap-y-0.5">
              {social.map(({ network, url }) => (
                <button
                  key={network}
                  type="button"
                  onClick={() => openExternalLink(url)}
                  className={LINK}
                >
                  {NETWORKS[network]}
                </button>
              ))}
            </dd>
          </>
        )}
      </dl>

      <p className="text-[10px] text-text-muted">
        {office.status === "unconfirmed" || !source
          ? t("offices.unconfirmed")
          : t("offices.read-on").replace("{site}", siteOf(source)).replace("{date}", read)}
      </p>
    </div>
  );
}

/** One labelled entry of the card, with the rest of a long list folded away. */
function Lines<T>({
  label,
  items,
  children,
}: {
  label: string;
  items: T[];
  children: (item: T) => ReactNode;
}) {
  const { t } = useSettings();
  const [all, setAll] = useState(false);
  if (items.length === 0) return null;
  // Folding a single line away would save nothing: the button takes one too.
  const shown = all || items.length <= LINES + 1 ? items : items.slice(0, LINES);
  return (
    <>
      <dt className="text-text-muted">{label}</dt>
      <dd className="min-w-0 space-y-0.5 break-words">
        {shown.map((item) => children(item))}
        {shown.length < items.length && (
          <button
            type="button"
            onClick={() => setAll(true)}
            className="block text-text-secondary hover:text-text"
          >
            {t("offices.show-more").replace("{n}", String(items.length - shown.length))}
          </button>
        )}
      </dd>
    </>
  );
}

const LINK = "text-[color:var(--color-accent-mark)] hover:underline";

function Phone({ phone }: { phone: OfficePhone }) {
  const { t } = useSettings();
  const label = [phone.tollFree && t("offices.toll-free"), phone.label].filter(Boolean).join(" · ");
  return (
    <span className="block">
      {phone.tel ? (
        <a href={`tel:${phone.tel}`} className={`tabular-nums ${LINK}`}>
          {phone.number}
        </a>
      ) : (
        // Written in a way that can't be dialled as it is: text to read.
        <span className="tabular-nums select-text">{phone.number}</span>
      )}
      {label && <span className="text-text-muted"> {label}</span>}
    </span>
  );
}

/** Opens a chat on WhatsApp's own page, which hands over to the app. */
function WhatsApp({ phone }: { phone: OfficePhone }) {
  const { tel } = phone;
  if (!tel) return <Phone phone={phone} />;
  return (
    <button
      type="button"
      onClick={() => openExternalLink(`https://wa.me/${tel.replace("+", "")}`)}
      className={`block tabular-nums ${LINK}`}
    >
      {phone.number}
    </button>
  );
}

function Email({ email }: { email: OfficeEmail }) {
  return (
    <span className="block">
      <button
        type="button"
        onClick={() => openExternalLink(`mailto:${email.address}`)}
        className={`max-w-full break-all text-left ${LINK}`}
      >
        {email.address}
      </button>
      {email.label && <span className="text-text-muted"> {email.label}</span>}
    </span>
  );
}

function Person({ person }: { person: OfficePerson }) {
  const roles = useRoles();
  return (
    <>
      <dt className="max-w-[92px] text-text-muted">{roles(person)}</dt>
      <dd className="min-w-0 space-y-0.5 break-words">
        <span className="block">
          {person.name}
          {person.title && <span className="text-text-muted"> {person.title}</span>}
        </span>
        {person.phones?.map((phone) => (
          <Phone key={phone.number} phone={phone} />
        ))}
        {person.email && <Email email={{ address: person.email }} />}
      </dd>
    </>
  );
}

/** The person's role in the reader's language, or the post as written. */
function useRoles() {
  const { t } = useSettings();
  return (person: OfficePerson) => {
    const named = person.roles.filter((role) => role !== "other");
    if (named.length === 0) return person.post ?? t("offices.role-other");
    return named.map((role) => t(`offices.role-${role}`)).join(", ");
  };
}

/** "Kaski" or "Gandaki Province", in the reader's language. */
function useOfficePlace(office: Office): string | null {
  const { language } = useSettings();
  const places = usePlaces();
  if (office.district) {
    const place = places.find((item) => item.district === office.district);
    return language === "ne" && place ? place.districtNe : office.district;
  }
  if (office.province) {
    const place = places.find((item) => item.province === office.province);
    return language === "ne" && place ? place.provinceNe : `${office.province} Province`;
  }
  return null;
}

function CopyButton({ text }: { text: () => string }) {
  const { t } = useSettings();
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <button
      type="button"
      onClick={() => {
        void copyText(text());
        setCopied(true);
      }}
      className="settings-btn"
    >
      <Icon name={copied ? "checkmark" : "copy"} className="size-3" />
      {t(copied ? "offices.copied" : "offices.copy")}
    </button>
  );
}

/** The card as plain text, to paste into a message. */
function asText(
  office: Office,
  place: string | null,
  language: "en" | "ne",
  t: ReturnType<typeof useSettings>["t"],
): string {
  const numbers = (phones: OfficePhone[] = []) => phones.map((phone) => phone.number).join(", ");
  const line = (label: string, value?: string | null) => (value ? `${label}: ${value}` : null);
  return [
    officeName(office, language),
    line(t("offices.address"), office.address ?? place),
    line(t("offices.phone"), numbers(office.phones)),
    line("WhatsApp", office.whatsapp?.number),
    line("Viber", office.viber?.number),
    line(t("offices.fax"), office.fax?.join(", ")),
    line(t("offices.email"), office.emails?.map((email) => email.address).join(", ")),
    line(t("offices.website"), office.website),
    ...(office.people ?? []).map((person) => {
      const role = person.roles.find((item) => item !== "other");
      return line(
        role ? t(`offices.role-${role}`) : (person.post ?? t("offices.role-other")),
        [person.name, numbers(person.phones), person.email].filter(Boolean).join(", "),
      );
    }),
    line(
      t("offices.complaints"),
      [
        office.complaints?.url,
        numbers(office.complaints?.phones),
        office.complaints?.emails?.join(", "),
      ]
        .filter(Boolean)
        .join(", "),
    ),
  ]
    .filter(Boolean)
    .join("\n");
}
