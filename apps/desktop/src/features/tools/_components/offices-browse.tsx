import { useMemo } from "react";
import { Icon } from "../../../shared/components/icon";
import { Select } from "../../../shared/components/select";
import { useSettings } from "../../../shared/context/settings-context";
import { openExternalLink } from "../../../shared/lib/external-link";
import { digits } from "../../../shared/lib/numerals";
import { officeName } from "../../../shared/lib/offices";
import { usePersistedString } from "../../../shared/lib/persisted";
import { usePlaces } from "../../../shared/lib/places";
import type { Office } from "../../../types/api/Office";
import type { OfficesPack } from "../../../types/api/OfficesPack";
import { groupBy, OFFICE_LISTS, type OfficeList, officesIn } from "../_lib/office-lists";
import { OfficeRow } from "./office-row";

const DISTRICT_KEY = "directoryDistrict";
const GOVTECH_URL = "https://govtechnepal.com/";

const NEARBY: OfficeList[] = ["district", "provinces"];
const NATIONAL: OfficeList[] = [
  "ministries",
  "departments",
  "authorities",
  "commissions",
  "state",
  "missions",
];

/**
 * The offices, a list at a time: 1,300 of them are for searching or for
 * narrowing down, never for scrolling through.
 */
export function OfficesBrowse({
  pack,
  list,
  onOpen,
}: {
  pack: OfficesPack;
  list: OfficeList | null;
  onOpen: (list: OfficeList) => void;
}) {
  const { t } = useSettings();
  const [district, setDistrict] = useDistrict();

  if (list === "district") {
    return <DistrictOffices pack={pack} district={district} onDistrict={setDistrict} />;
  }
  if (list) return <OfficeGroups pack={pack} list={list} />;

  const row = (id: OfficeList) => (
    <ListRow key={id} id={id} pack={pack} district={district} onOpen={() => onOpen(id)} />
  );
  return (
    <div className="space-y-3">
      <ul className="surface-card overflow-hidden">{NEARBY.map(row)}</ul>
      <section className="space-y-1.5" aria-label={t("offices.national")}>
        <h2 className="px-0.5 text-[11px] font-semibold text-text-secondary">
          {t("offices.national")}
        </h2>
        <ul className="surface-card overflow-hidden">{NATIONAL.map(row)}</ul>
      </section>
      <button
        type="button"
        onClick={() => openExternalLink(GOVTECH_URL)}
        className="px-0.5 text-[10px] text-text-muted hover:text-text-secondary"
      >
        {t("offices.credit")} ↗
      </button>
    </div>
  );
}

function ListRow({
  id,
  pack,
  district,
  onOpen,
}: {
  id: OfficeList;
  pack: OfficesPack;
  district: string;
  onOpen: () => void;
}) {
  const { t, numerals } = useSettings();
  const districtLabel = useDistrictLabel();
  const count = officesIn(pack.offices, id).filter(
    (office) => id !== "district" || office.district === district,
  ).length;
  return (
    <li className="border-b border-divider last:border-b-0">
      <button type="button" onClick={onOpen} className="more-row w-full text-left">
        <span className="more-row__icon">
          <Icon name={OFFICE_LISTS[id].icon} className="size-3.5" />
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate text-[12.5px] font-medium">
            {id === "district"
              ? t("offices.in-district").replace("{district}", districtLabel(district))
              : t(`offices.${id}`)}
          </span>
          <span className="mt-0.5 block truncate text-[10.5px] text-text-muted">
            {t(`offices.${id}-hint`)}
          </span>
        </span>
        <span className="shrink-0 text-[11px] tabular-nums text-text-muted">
          {digits(count, numerals)}
        </span>
        <Icon name="chevronRight" className="size-3 shrink-0 text-text-muted" />
      </button>
    </li>
  );
}

function DistrictOffices({
  pack,
  district,
  onDistrict,
}: {
  pack: OfficesPack;
  district: string;
  onDistrict: (district: string) => void;
}) {
  const { t, language } = useSettings();
  const places = usePlaces();
  const provinces = useMemo(() => {
    const byDistrict = [...new Map(places.map((place) => [place.district, place])).values()];
    const label = (place: (typeof places)[number]) =>
      language === "ne" ? place.districtNe : place.district;
    return groupBy(byDistrict, (place) =>
      language === "ne" ? place.provinceNe : place.province,
    ).map(([province, items]) => ({
      label: province,
      options: items
        .map((place) => ({ id: place.district, label: label(place) }))
        .sort((a, b) => a.label.localeCompare(b.label, language)),
    }));
  }, [places, language]);

  // By name inside each kind: the metropolis first, then A to Z.
  const offices = officesIn(
    pack.offices
      .filter((office) => office.district === district)
      .sort((a, b) => officeName(a, language).localeCompare(officeName(b, language), language)),
    "district",
  );
  const isAdministration = (office: Office) =>
    office.kind.endsWith("Administration") || office.kind === "districtCoordination";
  return (
    <div className="space-y-3">
      <Select
        ariaLabel={t("offices.district")}
        value={district}
        onChange={onDistrict}
        options={[]}
        groups={provinces}
      />
      <Group
        title={t("offices.district-offices")}
        offices={offices.filter(isAdministration)}
        readOn={pack.readOn}
      />
      <Group
        title={t("offices.municipalities")}
        offices={offices.filter((office) => !isAdministration(office))}
        readOn={pack.readOn}
      />
    </div>
  );
}

function OfficeGroups({ pack, list }: { pack: OfficesPack; list: OfficeList }) {
  const { t, language } = useSettings();
  const places = usePlaces();
  const groups = useMemo(() => {
    const offices = officesIn(pack.offices, list);
    const parents = new Map(pack.offices.map((office) => [office.id, office]));
    const heading = (office: Office) => {
      if (list === "provinces") {
        const place = places.find((item) => item.province === office.province);
        return language === "ne" && place ? place.provinceNe : (office.province ?? "");
      }
      // A department is under the ministry that lists it.
      const parent = office.under ? parents.get(office.under) : undefined;
      if (parent) return officeName(parent, language);
      return list === "departments" ? t("offices.main-services") : "";
    };
    return groupBy(offices, heading);
  }, [pack, list, language, places, t]);

  return (
    <div className="space-y-3">
      {groups.map(([title, offices]) => (
        <Group key={title} title={title} offices={offices} readOn={pack.readOn} />
      ))}
    </div>
  );
}

function Group({ title, offices, readOn }: { title: string; offices: Office[]; readOn: string }) {
  if (offices.length === 0) return null;
  return (
    <section className="space-y-1.5" aria-label={title || undefined}>
      {title && <h2 className="px-0.5 text-[11px] font-semibold text-text-secondary">{title}</h2>}
      <ul className="surface-card divide-y divide-border/55 overflow-hidden">
        {offices.map((office) => (
          <OfficeRow key={office.id} office={office} readOn={readOn} />
        ))}
      </ul>
    </section>
  );
}

/** The district last looked at; before that, the one weather is shown for. */
function useDistrict(): [string, (district: string) => void] {
  const { modules } = useSettings();
  const places = usePlaces();
  const [saved, save] = usePersistedString(DISTRICT_KEY);
  const home = places.find((place) => place.id === modules.weatherPins[0]);
  return [saved ?? home?.district ?? "Kathmandu", save];
}

function useDistrictLabel() {
  const { language } = useSettings();
  const places = usePlaces();
  return (district: string) =>
    (language === "ne" && places.find((place) => place.district === district)?.districtNe) ||
    district;
}
