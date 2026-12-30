import { useDirectory } from "../../../shared/lib/directory";
import { inDigits } from "../../../shared/lib/numerals";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import { findContact } from "../_lib/find-contact";
import { type Found, nothing } from "../_lib/found";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { AnswerCard, Nothing } from "./answers";
import { Choices } from "./choices";
import { Copy } from "./copy";
import { openSite } from "./page-button";
import { ROW, ROW_NAME } from "./styles";

const phone = (contact: { name: string; number: string }): Found => ({
  name: contact.name,
  phone: contact.number,
});

/** The number of an office or service, or its site to open. */
export function ContactAnswer({ look }: { look: Extract<AssistantLook, { kind: "contact" }> }) {
  const { t, language, numerals } = useWords();
  const directory = useDirectory();
  const { about: name, contacts, websites, closest, handles } = findContact(directory, look);
  const [first] = contacts;
  useSaid(
    first
      ? spoken.contact(first.nameNe, first.number, contacts.length, closest, handles?.titleNe)
      : websites.length > 0
        ? spoken.website(websites.length, !look.website)
        : spoken.noContact,
    contacts.length === 1 && first
      ? phone(first)
      : contacts.length > 1
        ? { items: contacts.map(phone) }
        : websites.length > 0
          ? { items: websites.map((site) => ({ name: site.name, website: site.url })) }
          : nothing("not in the directory"),
  );
  const called = (item: { name: string; nameNe: string }) =>
    language === "ne" ? item.nameNe : item.name;
  const about = (item: { description: string; descriptionNe: string }) =>
    language === "ne" ? item.descriptionNe : item.description;
  const near = closest && t("assistant.closest-contact").replace("{name}", name);

  if (websites.length > 0) {
    return (
      <Choices
        title={
          near ||
          t(
            !look.website
              ? "assistant.only-site"
              : websites.length > 1
                ? "assistant.which-site"
                : "assistant.open-site",
          )
        }
        choices={websites.map((site) => ({
          id: site.url,
          icon: "openExternal",
          label: called(site),
          note: about(site),
          pick: () => openSite(site.url),
        }))}
      />
    );
  }
  if (!first) return <Nothing about={name} text={t("assistant.no-contact")} />;
  if (contacts.length === 1) {
    return (
      <AnswerCard
        about={
          near
            ? `${near} ${called(first)}`
            : [called(first), handles && (language === "ne" ? handles.titleNe : handles.title)]
                .filter(Boolean)
                .join(" · ")
        }
        answer={inDigits(first.number, numerals)}
        // In digits a phone can dial, whatever they are shown in.
        copy={first.number}
        note={about(first)}
      />
    );
  }
  return (
    <section aria-live="polite">
      <p className="text-text-secondary">{near || t("assistant.phone-numbers")}</p>
      <ul className="mt-1.5 flex flex-col">
        {contacts.map((contact) => (
          <li key={contact.number} className={ROW}>
            <span className={ROW_NAME}>{called(contact)}</span>
            <span className="inline-flex shrink-0 items-center gap-1.5 text-[15px] font-semibold tabular-nums">
              {inDigits(contact.number, numerals)}
              <Copy text={contact.number} alone={false} />
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
