import useSWR from "swr";
import { api } from "../../../shared/lib/ipc";
import { catchAsFailed, loadedValue } from "../../../shared/lib/load-state";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import type { NewsItem } from "../../../types/api/NewsItem";
import { NOT_REACHED } from "../_lib/found";
import { momentText } from "../_lib/moment-text";
import { spoken } from "../_lib/spoken";
import { inNepali, topStories } from "../_lib/top-stories";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { Nothing } from "./answers";
import { Checking } from "./checking";
import { Choices } from "./choices";
import { openPage, openSite } from "./page-button";

const SHOWN = 4;
const GOVERNMENT = "nepalGovernment";

/** The newest headlines, each opening its story. */
export function NewsAnswer({
  look: { source, about },
}: {
  look: Extract<AssistantLook, { kind: "news" }>;
}) {
  const words = useWords();
  const { t } = words;
  // The key News keeps the whole of it under, so it is there at once.
  const { data: state, isValidating } = useSWR(about ? ["news", about] : "news", () =>
    catchAsFailed(about ? api.searchNews(about) : api.getNews(false)),
  );
  const digest = loadedValue(state);
  const stories = digest && pick(digest.items, source, Boolean(about));
  const old = state?.status === "stale";
  const when = digest && momentText(digest.freshness.fetchedAt, words);
  useSaid(
    !state || isValidating
      ? null
      : !stories || !when
        ? spoken.notReached
        : `${old ? `${spoken.lastKnown(when.said)} ` : ""}${spoken.news(
            stories.filter(inNepali).map((story) => story.title),
            stories.length,
          )}`,
    stories
      ? { items: stories.map((story) => ({ title: story.title, from: story.sourceName })) }
      : NOT_REACHED,
  );

  const title = [t("screen.news"), about ?? (source && stories?.[0]?.sourceName)]
    .filter(Boolean)
    .join(" · ");
  if (!state) return <Checking about={title} doing={t("assistant.doing-news")} />;
  if (!stories || !when) return <Nothing about={title} text={t("assistant.not-reached")} />;
  if (stories.length === 0) return <Nothing about={title} text={t("assistant.no-news")} />;
  return (
    <Choices
      title={title}
      about={old ? t("assistant.last-known").replace("{time}", when.shown) : undefined}
      choices={stories.map((story) => ({
        id: story.link,
        label: story.title,
        note: source ? undefined : story.sourceName,
        pick: () =>
          story.source === GOVERNMENT && story.id
            ? openPage(`/news/government?id=${encodeURIComponent(story.id)}`)
            : openSite(story.link),
      }))}
    />
  );
}

/** A government notice is news only where it was asked for, or found. */
function pick(items: NewsItem[], source: string | null, searched: boolean): NewsItem[] {
  return topStories(
    items.filter((item) =>
      source ? item.source === source : searched || item.source !== GOVERNMENT,
    ),
    SHOWN,
  );
}
