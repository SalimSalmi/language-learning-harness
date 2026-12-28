import { useState } from "react";
import { Link } from "react-router";
import type { Language } from "@/bindings";
import { Empty, Page } from "@/components/Page";
import { useActive, useItems } from "@/lib/cards";

export function Cards() {
  const { language } = useActive();
  return <Page title="Cards">{language ? <ItemList language={language} /> : null}</Page>;
}

function ItemList({ language }: { language: Language }) {
  const items = useItems(language);
  const [q, setQ] = useState("");
  if (items.isError) return <Empty>Couldn't load your Cards: {String(items.error)}</Empty>;
  if (!items.data) return null;
  const needle = q.trim().toLowerCase();
  const shown = needle
    ? items.data.filter((i) => [i.text, i.gloss, i.reading ?? ""].some((f) => f.toLowerCase().includes(needle)))
    : items.data;

  return (
    <>
      <input
        value={q}
        onChange={(e) => setQ(e.target.value)}
        placeholder={`Search ${items.data.length} Items`}
        className="h-9 rounded-md border border-input bg-transparent px-3 text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
      />
      {shown.length === 0 && <Empty>Nothing matches.</Empty>}
      <ul className="flex flex-col">
        {shown.map((i) => (
          <li key={i.id}>
            <Link to={`/cards/${i.id}`} className="flex items-baseline gap-3 rounded-sm px-2 py-1.5 text-sm hover:bg-ink-1">
              <span className="shrink-0 font-medium text-foreground">{i.text}</span>
              <span className="truncate text-muted-foreground">{i.gloss}</span>
              <span className="ml-auto shrink-0 text-xs text-faint">
                {i.suspended ? "Suspended · " : ""}
                {i.kind === "word" ? "" : i.kind}
              </span>
            </Link>
          </li>
        ))}
      </ul>
    </>
  );
}
