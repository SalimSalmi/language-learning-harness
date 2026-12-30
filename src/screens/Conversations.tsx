import { useState, type ReactNode } from "react";
import { Link, useNavigate } from "react-router";
import { ChevronRight, MessagesSquare, RefreshCw } from "lucide-react";
import type { Language, Scenario } from "@/bindings";
import { Empty, Page } from "@/components/Page";
import { Button } from "@/components/ui/button";
import { useActive } from "@/lib/cards";
import { useConversations, useMakeScenario, useStartConversation, useTopicSuggestions } from "@/lib/conversations";
import { useHasModel } from "@/lib/llm";

export const field =
  "w-full rounded-md border border-input bg-transparent px-3 py-1.5 text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50";

export function Conversations() {
  const { language, settings } = useActive();
  // Topic suggestions and Scenario setup use the Default model; the Partner and Coach may have their own.
  const has = [useHasModel("default"), useHasModel("partner"), useHasModel("coach")];
  const ready = has[0] === undefined ? undefined : has.every(Boolean);
  const [draft, setDraft] = useState<{ topic: string; context: string; scenario: Scenario } | null>(null);

  let body: ReactNode = null;
  if (ready === false) {
    body = (
      <Empty>
        <SettingsLink>Set up a model in Settings</SettingsLink> to start a Conversation.
      </Empty>
    );
  } else if (ready && language && settings?.level) {
    body = draft ? (
      <Setup key={draft.topic} language={language} draft={draft} onBack={() => setDraft(null)} />
    ) : (
      <>
        <NewConversation language={language} onScenario={setDraft} />
        <Previous language={language} />
      </>
    );
  }
  return <Page title="Conversations">{body}</Page>;
}

export const SettingsLink = ({ children }: { children: ReactNode }) => (
  <Link to="/settings" className="text-brand hover:underline">
    {children}
  </Link>
);

/** A failed call, shown where it happened, with the way to fix the model. Nothing falls back. */
export function CallError({ error }: { error: unknown }) {
  return (
    <p className="text-sm text-destructive">
      {String(error)} · <SettingsLink>Models in Settings</SettingsLink>
    </p>
  );
}

type Draft = { topic: string; context: string; scenario: Scenario };

function NewConversation({ language, onScenario }: { language: Language; onScenario: (d: Draft) => void }) {
  const [topic, setTopic] = useState("");
  const [context, setContext] = useState("");
  const make = useMakeScenario();
  const suggestions = useTopicSuggestions(language);
  const go = (topic: string, context: string) => {
    if (!topic.trim() || make.isPending) return;
    setTopic(topic);
    make.mutateAsync({ language, topic, context }).then((scenario) => onScenario({ topic, context, scenario }), () => {});
  };

  return (
    <section className="flex flex-col gap-2">
      <form className="flex flex-col gap-2" onSubmit={(e) => (e.preventDefault(), go(topic, context))}>
        <div className="flex gap-2">
          <input className={field} value={topic} onChange={(e) => setTopic(e.target.value)} placeholder="New Conversation: a topic, in English" />
          <Button disabled={!topic.trim() || make.isPending}>{make.isPending ? "Setting up…" : "Next"}</Button>
        </div>
        <input
          className={field}
          value={context}
          onChange={(e) => setContext(e.target.value)}
          placeholder="Optional context, e.g. I'm returning a jacket that doesn't fit"
        />
      </form>
      <div className="flex flex-wrap items-center gap-1.5">
        {suggestions.data?.map((s) => (
          <button
            key={s}
            disabled={make.isPending}
            onClick={() => go(s, "")}
            className="rounded-full border border-line px-3 py-1 text-[13px] hover:bg-ink-1 disabled:opacity-50"
          >
            {s}
          </button>
        ))}
        {suggestions.isFetching && <span className="text-xs text-faint">Suggesting topics…</span>}
        <Button variant="ghost" size="icon-sm" aria-label="More suggestions" disabled={suggestions.isFetching} onClick={() => suggestions.refetch()}>
          <RefreshCw />
        </Button>
      </div>
      {suggestions.isError && <CallError error={suggestions.error} />}
      {make.isError && <CallError error={make.error} />}
    </section>
  );
}

/** The Scenario before the Partner speaks first: edit it, regenerate it, or start. */
function Setup({ language, draft, onBack }: { language: Language; draft: Draft; onBack: () => void }) {
  const [s, setS] = useState(draft.scenario);
  const make = useMakeScenario();
  const start = useStartConversation();
  const navigate = useNavigate();
  const row = (label: string, k: keyof Scenario, hint?: string) => (
    <label className="flex flex-col gap-1">
      <span className="text-xs text-muted-foreground">{label}</span>
      <input className={field} value={s[k]} placeholder={hint} onChange={(e) => setS({ ...s, [k]: e.target.value })} />
    </label>
  );
  const complete = s.setting.trim() && s.partnerRole.trim() && s.learnerRole.trim();

  return (
    <section className="flex flex-col gap-4">
      <div>
        <div className="text-xs text-faint">Scenario for</div>
        <div className="font-semibold">{draft.topic}</div>
      </div>
      {row("Setting", "setting")}
      {row("The Partner plays", "partnerRole")}
      {row("You play", "learnerRole")}
      {row("Goal", "goal", "Optional")}
      <div className="flex items-center gap-2">
        <Button variant="ghost" onClick={onBack}>
          Back
        </Button>
        <div className="grow" />
        <Button
          variant="outline"
          disabled={make.isPending}
          onClick={() => make.mutateAsync({ language, topic: draft.topic, context: draft.context }).then(setS, () => {})}
        >
          <RefreshCw /> {make.isPending ? "Regenerating…" : "Regenerate"}
        </Button>
        <Button
          disabled={!complete || start.isPending}
          onClick={() => start.mutateAsync({ language, topic: draft.topic, scenario: s }).then((id) => navigate(`/conversations/${id}`), () => {})}
        >
          Start
        </Button>
      </div>
      {make.isError && <CallError error={make.error} />}
      {start.isError && <p className="text-sm text-destructive">{String(start.error)}</p>}
    </section>
  );
}

function Previous({ language }: { language: Language }) {
  const list = useConversations(language);
  if (list.isError) return <p className="text-sm text-destructive">Couldn't load your Conversations: {String(list.error)}</p>;
  if (!list.data?.length) return null;
  return (
    <section className="mt-4 flex flex-col">
      <div className="mb-1 text-xs text-faint">Previous</div>
      {list.data.map((c) => (
        <Link key={c.id} to={`/conversations/${c.id}`} className="flex items-center gap-3 rounded-md px-2 py-2 hover:bg-ink-1">
          <MessagesSquare size={14} className="text-icon" />
          <span className="flex grow flex-col">
            <span className="text-sm">{c.topic}</span>
            <span className="text-xs text-faint">
              {c.startedAt.slice(0, 10)} · {c.level}
            </span>
          </span>
          <ChevronRight size={16} className="text-faint" />
        </Link>
      ))}
    </section>
  );
}
