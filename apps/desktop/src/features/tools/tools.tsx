import { useEffect, useState } from "react";
import { useLocation } from "react-router";
import { useHeaderInner } from "../../shared/components/header-slot";
import { useSettings } from "../../shared/context/settings-context";
import { track } from "../../shared/lib/usage";
import { Converter } from "../calendar/converter";
import { ClockTab } from "./_components/clock-tab";
import { DirectoryTab } from "./_components/directory-tab";
import { InterestTab } from "./_components/interest-tab";
import { LandTab } from "./_components/land-tab";
import { NepaliTypingTab } from "./_components/nepali-typing-tab";
import { StopwatchTab } from "./_components/stopwatch-tab";
import { type ToolId, ToolsHome } from "./_components/tools-home";
import { VatTab } from "./_components/vat-tab";
import { WeightTab } from "./_components/weight-tab";
import type { DirectorySection } from "./_lib/directory";
import type { OfficeList } from "./_lib/office-lists";

type Tab = ToolId;

/** The tools a link, a tip or the assistant may open directly. The date
 * converter has a page of its own. */
const LINKABLE = new Set<string>([
  "clock",
  "nepali",
  "emergency",
  "stopwatch",
  "land",
  "weight",
  "vat",
  "interest",
] satisfies Tab[]);

export function Tools() {
  const { t } = useSettings();
  const { search } = useLocation();
  // A link may open one tool directly: /tools?tab=clock.
  const [tab, setTab] = useState<Tab | null>(() => {
    const requested = new URLSearchParams(search).get("tab");
    return requested && LINKABLE.has(requested) ? (requested as Tab) : null;
  });
  const [directorySection, setDirectorySection] = useState<DirectorySection>("phones");
  const [officeList, setOfficeList] = useState<OfficeList | null>(null);
  useEffect(() => {
    if (tab) track(`tab.tools.${tab}`);
  }, [tab]);

  const titles: Record<Tab, string> = {
    emergency: t("tools.directory"),
    clock: t("tools.clock"),
    stopwatch: t("tools.stopwatch"),
    date: t("tools.date"),
    land: t("tools.land"),
    weight: t("tools.weight"),
    vat: t("tools.vat"),
    interest: t("tools.interest"),
    nepali: t("tools.typing"),
  };
  // A list of offices is a step inside the Directory: back closes it first.
  const inner = officeList
    ? { title: t(`offices.${officeList}`), onBack: () => setOfficeList(null) }
    : tab && { title: titles[tab], onBack: () => setTab(null) };
  useHeaderInner(inner);

  return (
    <div className="min-w-0 space-y-2.5">
      {tab === null ? (
        <ToolsHome
          onOpen={(tool, section) => {
            setDirectorySection(section ?? "phones");
            setTab(tool);
          }}
        />
      ) : (
        <>
          {tab === "date" && <Converter />}
          {tab === "land" && <LandTab />}
          {tab === "weight" && <WeightTab />}
          {tab === "vat" && <VatTab />}
          {tab === "interest" && <InterestTab />}
          {tab === "nepali" && <NepaliTypingTab />}
          {tab === "clock" && <ClockTab />}
          {tab === "stopwatch" && <StopwatchTab />}
          {tab === "emergency" && (
            <DirectoryTab
              section={directorySection}
              onSection={setDirectorySection}
              list={officeList}
              onList={setOfficeList}
            />
          )}
        </>
      )}
    </div>
  );
}
