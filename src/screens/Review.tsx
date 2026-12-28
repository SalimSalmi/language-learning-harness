import { useEffect, useState } from "react";
import { Link } from "react-router";
import { Check } from "lucide-react";
import type { Item_Serialize as Item, ReviewCard_Serialize as ReviewCard } from "@/bindings";
import { Empty, Page } from "@/components/Page";
import { WordText } from "@/components/WordText";
import { Button } from "@/components/ui/button";
import { useActive, useAddExtras, useQueue, useRate } from "@/lib/cards";

const RATINGS = ["Again", "Hard", "Good", "Easy"] as const;

export function Review() {
  const { language } = useActive();
  return <Page title="Review">{language ? <Queue language={language} /> : null}</Page>;
}

function Queue({ language }: { language: Item["language"] }) {
  const queue = useQueue(language);
  const rate = useRate();
  const extras = useAddExtras();
  const [flippedFor, setFlippedFor] = useState<string | null>(null);
  const card = queue.data?.card ?? null;
  const flipped = card !== null && flippedFor === card.cardId;

  const submit = (rating: number) => {
    if (!card || !flipped || rate.isPending) return;
    setFlippedFor(null);
    rate.mutate({ cardId: card.cardId, rating });
  };

  // Space flips, 1–4 rate.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      if (e.key === " " && card) {
        e.preventDefault();
        setFlippedFor(card.cardId);
      } else if (["1", "2", "3", "4"].includes(e.key)) submit(Number(e.key));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  if (queue.isError) return <Empty>Couldn't load your Cards: {String(queue.error)}</Empty>;
  if (!queue.data) return null;
  const { reviewedToday, dailyGoal, due, new: fresh, moreNew, moreAhead } = queue.data;

  return (
    <div className="flex flex-1 flex-col items-center gap-4">
      <div className="flex w-full max-w-[520px] flex-col gap-1.5">
        <div className="flex justify-between text-xs text-muted-foreground">
          <span>
            {reviewedToday} / {dailyGoal} today
          </span>
          <span>
            {due} due · {fresh} new
          </span>
        </div>
        <div className="h-1 overflow-hidden rounded-full bg-ink-2">
          <div className="h-full bg-brand transition-[width]" style={{ width: `${Math.min(100, (reviewedToday / dailyGoal) * 100)}%` }} />
        </div>
      </div>

      {card ? (
        <>
          <div
            onClick={() => setFlippedFor(card.cardId)}
            className="flex min-h-60 w-full max-w-[520px] cursor-pointer flex-col items-center justify-center gap-3 rounded-xl border border-line bg-surface px-6 py-8 text-center shadow-[var(--shadow-card)]"
          >
            <div className="text-xs text-faint capitalize">{card.direction}</div>
            <Front card={card} />
            {flipped && (
              <>
                <div className="h-px w-10 bg-border" />
                <Back card={card} />
                {card.item.note && <div className="text-sm whitespace-pre-wrap text-muted-foreground">{card.item.note}</div>}
              </>
            )}
          </div>
          {flipped ? (
            <div className="grid w-full max-w-[520px] grid-cols-4 gap-2">
              {RATINGS.map((r, i) => (
                <Button key={r} variant={r === "Good" ? "default" : "outline"} disabled={rate.isPending} onClick={() => submit(i + 1)}>
                  {r}
                  <kbd className="text-[11px] opacity-60">{i + 1}</kbd>
                </Button>
              ))}
            </div>
          ) : (
            <Button className="w-full max-w-[520px]" onClick={() => setFlippedFor(card.cardId)}>
              Show answer <kbd className="text-[11px] opacity-60">Space</kbd>
            </Button>
          )}
          {rate.error && <p className="text-sm text-destructive">{String(rate.error)}</p>}
          <Link to={`/cards/${card.item.id}`} className="text-xs text-faint hover:text-brand">
            Edit this Item
          </Link>
        </>
      ) : (
        <div className="m-auto flex flex-col items-center gap-2 text-center">
          <Check size={28} className="text-brand" />
          <div className="font-semibold">All done for today</div>
          <div className="text-sm text-muted-foreground">
            {reviewedToday >= dailyGoal ? "You met your Daily goal." : "Nothing else is due. New Cards arrive tomorrow."}
          </div>
          {(moreNew > 0 || moreAhead > 0) && (
            <div className="mt-2 flex gap-2">
              {moreNew > 0 && (
                <Button variant="outline" disabled={extras.isPending} onClick={() => extras.mutate({ language, newCards: 5, ahead: 0 })}>
                  {Math.min(5, moreNew)} more new Cards
                </Button>
              )}
              {moreAhead > 0 && (
                <Button variant="outline" disabled={extras.isPending} onClick={() => extras.mutate({ language, newCards: 0, ahead: 10 })}>
                  Review {Math.min(10, moreAhead)} ahead
                </Button>
              )}
            </div>
          )}
          {moreNew + moreAhead > 0 && <div className="text-xs text-faint">Just for today.</div>}
          {extras.error && <p className="text-sm text-destructive">{String(extras.error)}</p>}
        </div>
      )}
    </div>
  );
}

/** A Word in the Target language: hanzi with pinyin above, or the article and lemma. */
function Headword({ item }: { item: Item }) {
  if (item.reading)
    return (
      <ruby>
        {item.text}
        <rt className="text-sm font-normal text-muted-foreground">{item.reading}</rt>
      </ruby>
    );
  return <>{item.gender ? `${item.gender} ${item.text}` : item.text}</>;
}

function Front({ card: { direction, item } }: { card: ReviewCard }) {
  const target = direction === "recognition";
  return <div className={target ? "text-4xl font-medium" : "text-2xl"}>{target ? item.text : item.gloss}</div>;
}

function Back({ card: { direction, item } }: { card: ReviewCard }) {
  if (item.kind !== "word")
    return (
      <div className="flex flex-col gap-2">
        <div className="text-2xl">
          <WordText language={item.language} text={item.text} />
        </div>
        {item.original && <div className="text-muted-foreground line-through">{item.original}</div>}
        {direction === "recognition" && <div className="text-lg">{item.gloss}</div>}
      </div>
    );
  if (direction === "production") return <div className="text-4xl font-medium"><Headword item={item} /></div>;
  return (
    <div className="flex flex-col gap-1">
      {(item.reading || item.gender) && <div className="text-lg text-muted-foreground">{item.reading ?? item.gender}</div>}
      <div className="text-xl">{item.gloss}</div>
    </div>
  );
}
