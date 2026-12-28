import type { ReactNode } from "react";
import type { Language } from "@/bindings";
import { Empty, Page } from "@/components/Page";
import { useActive, useProgress } from "@/lib/cards";

export function Progress() {
  const { language, settings } = useActive();
  return <Page title="Progress">{language ? <Stats language={language} level={settings?.level ?? "—"} /> : null}</Page>;
}

const days = (n: number) => `${n} ${n === 1 ? "day" : "days"}`;

function Stats({ language, level }: { language: Language; level: string }) {
  const progress = useProgress(language);
  if (progress.isError) return <Empty>Couldn't load your progress: {String(progress.error)}</Empty>;
  if (!progress.data) return null;
  const { streak, longestStreak, conversations, knownWords, days: chart } = progress.data;
  const max = Math.max(1, ...chart.map((d) => d.reviews));
  const met = chart.filter((d) => d.reviews >= d.goal).length;

  return (
    <>
      <div className="grid grid-cols-2 gap-2">
        <Tile label="Streak" sub={`Longest: ${days(longestStreak)}`}>
          {days(streak)}
        </Tile>
        <Tile label="Conversations">{conversations}</Tile>
        <Tile label="Known words">{knownWords}</Tile>
        <Tile label="Level">{level}</Tile>
      </div>

      <div className="mt-4 flex justify-between text-xs text-muted-foreground">
        <span>Reviews, last 30 days</span>
        <span>Daily goal met on {days(met)}</span>
      </div>
      <div
        role="img"
        aria-label={`Reviews per day over the last 30 days; the Daily goal was met on ${days(met)}.`}
        className="flex h-32 items-end gap-0.5"
      >
        {chart.map((d) => (
          <div
            key={d.date}
            title={`${d.date}: ${d.reviews} of ${d.goal}`}
            className={`flex-1 rounded-t-sm ${d.reviews >= d.goal ? "bg-brand" : "bg-faint"}`}
            style={{ height: d.reviews ? `max(2px, ${(d.reviews / max) * 100}%)` : 0 }}
          />
        ))}
      </div>
      <div className="flex justify-between text-xs text-faint">
        <span>{chart[0]?.date}</span>
        <span>Today</span>
      </div>
    </>
  );
}

function Tile({ label, sub, children }: { label: string; sub?: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1 rounded-xl border border-line bg-surface px-4 py-3 shadow-[var(--shadow-card)]">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="text-2xl font-semibold">{children}</span>
      {sub && <span className="text-xs text-faint">{sub}</span>}
    </div>
  );
}
