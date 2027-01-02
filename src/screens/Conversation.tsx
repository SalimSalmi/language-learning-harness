import { useEffect, useRef, useState } from "react";
import { Link, useParams } from "react-router";
import { ChevronLeft, Plus, SendHorizontal } from "lucide-react";
import { Popover } from "radix-ui";
import type {
  Conversation_Serialize as Conv,
  Kind,
  Message_Serialize as Message,
  Proposal_Serialize as Proposal,
  Proposals_Serialize as Proposals,
} from "@/bindings";
import { Empty, Page } from "@/components/Page";
import { WordText } from "@/components/WordText";
import { Button } from "@/components/ui/button";
import { useConversation, useDecide, useProposals, useTurn } from "@/lib/conversations";
import { around } from "@/lib/spans";
import { CallError } from "@/components/CallError";
import { useLanguages } from "@/lib/settings";

export function Conversation() {
  const { id } = useParams();
  const conv = useConversation(id!);
  const title = (
    <Link to="/conversations" className="flex items-center gap-1 hover:text-brand">
      <ChevronLeft size={16} /> {conv.data?.topic ?? "Conversations"}
    </Link>
  );
  if (conv.isError) return <Page title={title}><Empty>Couldn't load this Conversation: {String(conv.error)}</Empty></Page>;
  return <Page title={title}>{conv.data && <Chat key={conv.data.id} conv={conv.data} />}</Page>;
}

function Chat({ conv }: { conv: Conv }) {
  const turn = useTurn(conv.id);
  const proposals = useProposals(conv.id).data;
  const decide = useDecide(conv.id, conv.language);
  // While a turn runs: the Learner's message being sent, and the Partner's reply as it streams.
  const [sending, setSending] = useState<string | null>(null);
  const [streamed, setStreamed] = useState<string | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [text, setText] = useState("");
  const end = useRef<HTMLDivElement>(null);
  const busy = streamed !== null;
  const name = useLanguages().data?.find((l) => l.language === conv.language)?.name;

  const run = (message: string | null) => {
    const running = turn(message, (e) => {
      if (e.kind === "chunk") return setStreamed((s) => (s ?? "") + e.text);
      // Feedback is saved, and the refetched Conversation now holds the Learner's message too.
      setSending(null);
      setStreamed("");
    });
    if (!running) return;
    setError(null);
    setSending(message);
    setStreamed("");
    running.catch(setError).finally(() => (setSending(null), setStreamed(null)));
  };

  // The Partner speaks first. A reply that failed waits for Retry rather than being asked again on its own.
  const opening = conv.messages.length === 0 && conv.awaitingPartner;
  useEffect(() => {
    if (opening && !busy && error === null) run(null);
  }, [opening]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => end.current?.scrollIntoView({ block: "end" }), [conv.messages.length, streamed, sending]);

  const send = () => {
    const t = text.trim();
    if (!t || busy || conv.awaitingPartner) return;
    setText("");
    run(t);
  };

  return (
    <div className="flex flex-1 flex-col gap-3">
      <p className="text-xs text-muted-foreground">
        {conv.scenario.setting} You play {conv.scenario.learnerRole}; the Partner plays {conv.scenario.partnerRole}.
        {conv.scenario.goal && ` Goal: ${conv.scenario.goal}.`} · {conv.level}
      </p>
      {conv.messages.map((m) => (
        <Bubble key={m.id} conv={conv} m={m} proposals={proposals} decide={decide} />
      ))}
      {sending !== null && <div className={learner}>{sending}</div>}
      {streamed !== null && <div className={`${partner} text-muted-foreground`}>{streamed || "…"}</div>}
      {error !== null && (
        <div className="flex flex-col items-start gap-1.5">
          <CallError error={error} />
          {conv.awaitingPartner && !busy && (
            <Button size="sm" variant="outline" onClick={() => run(null)}>
              Retry the Partner's reply
            </Button>
          )}
        </div>
      )}
      {error === null && !busy && conv.awaitingPartner && conv.messages.length > 0 && (
        <Button size="sm" variant="outline" className="self-start" onClick={() => run(null)}>
          The Partner hasn't replied yet: get its reply
        </Button>
      )}
      <div ref={end} />
      <div className="sticky bottom-0 mt-auto flex flex-col gap-2 bg-background py-3">
        {proposals && <Tray proposals={proposals} decide={decide} />}
        <form className="flex gap-2" onSubmit={(e) => (e.preventDefault(), send())}>
          <textarea
            rows={2}
            value={text}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing && (e.preventDefault(), send())}
            placeholder={`Reply in ${name ?? "the Target language"}, or ask for help in English`}
            className="w-full resize-none rounded-md border border-input bg-transparent px-3 py-2 text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
          />
          <Button size="icon" aria-label="Send" disabled={!text.trim() || busy || conv.awaitingPartner}>
            <SendHorizontal />
          </Button>
        </form>
      </div>
    </div>
  );
}

const bubble = "max-w-[85%] rounded-lg px-3 py-2 whitespace-pre-wrap";
const partner = `${bubble} self-start bg-ink-1`;
const learner = `${bubble} self-end bg-brand-soft`;

type Decide = ReturnType<typeof useDecide>;

function Bubble({ conv, m, proposals, decide }: { conv: Conv; m: Message; proposals?: Proposals; decide: Decide }) {
  if (m.role === "feedback") {
    return (
      <div className="flex flex-col gap-1 rounded-md bg-[var(--warn-soft)] px-3 py-2.5 text-[13px] shadow-[inset_3px_0_0_var(--warn)]">
        <div>
          <b>Coach</b> Try: <WordText language={conv.language} text={m.text} />
        </div>
        <div className="text-muted-foreground">{m.explanation}</div>
      </div>
    );
  }
  if (m.role === "partner") {
    return (
      <div className={partner}>
        <WordText language={conv.language} text={m.text} />
      </div>
    );
  }
  // A dismissed Correction goes plain.
  const fix = proposals?.proposals.find((p) => p.messageId === m.id && p.kind === "correction" && p.status !== "dismissed");
  return (
    <>
      <div className={learner}>
        {fix ? <Mistake conv={conv} text={m.text} fix={fix} decide={decide} /> : <WordText language={conv.language} text={m.text} />}
      </div>
      {proposals?.notEvaluated.includes(m.id) && (
        <span className="-mt-2 self-end text-xs text-faint" title="The Evaluator failed twice on this message.">
          Not evaluated
        </span>
      )}
    </>
  );
}

/** The Learner's message with its mistake highlighted: red until the Correction is added, then green. */
function Mistake({ conv, text, fix, decide }: { conv: Conv; text: string; fix: Proposal; decide: Decide }) {
  const [before, wrong, after] = around(text, fix.original ?? "");
  const added = fix.status === "accepted";
  const tone = added
    ? "bg-[var(--success-soft)] decoration-[var(--success)]"
    : "bg-[var(--danger-soft)] decoration-[var(--danger)]";
  return (
    <>
      {before && <WordText language={conv.language} text={before} />}
      <Popover.Root>
        <Popover.Trigger asChild>
          <span role="button" tabIndex={0} className={`cursor-pointer rounded-xs underline decoration-2 underline-offset-4 ${tone}`}>
            {wrong}
          </span>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content align="start" sideOffset={6} className={popup}>
            <div>
              <b>Try:</b> {fix.text}
            </div>
            <div className="text-muted-foreground">{fix.english}</div>
            {added ? (
              <p className="text-xs text-muted-foreground">Added to your cards.</p>
            ) : (
              <div className="mt-1 flex items-center gap-2">
                <Button size="sm" disabled={decide.isPending} onClick={() => decide.mutate({ id: fix.id, accept: true })}>
                  <Plus /> Add Correction
                </Button>
                <Button size="sm" variant="ghost" disabled={decide.isPending} onClick={() => decide.mutate({ id: fix.id, accept: false })}>
                  Dismiss
                </Button>
              </div>
            )}
            {decide.error && <p className="text-destructive">{String(decide.error)}</p>}
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
      {after && <WordText language={conv.language} text={after} />}
    </>
  );
}

const popup = "z-50 flex w-[300px] flex-col gap-1.5 rounded-lg bg-popover p-3.5 text-left text-sm shadow-[var(--shadow-float)]";
const kindLabel: Record<Kind, string> = { word: "Word", sentence: "Sentence", correction: "Correction" };

/** The Proposals waiting for the Learner, newest first. */
function Tray({ proposals, decide }: { proposals: Proposals; decide: Decide }) {
  const pending = proposals.proposals.filter((p) => p.status === "pending");
  return (
    <details className="rounded-md bg-ink-1 text-sm">
      <summary className="cursor-pointer px-3 py-1.5 text-muted-foreground">
        Proposals <span className="ml-1 rounded-full bg-brand-soft px-1.5 text-xs text-foreground">{pending.length}</span>
      </summary>
      <ul className="flex max-h-56 flex-col gap-1.5 overflow-y-auto px-3 pb-2">
        {pending.length === 0 && <li className="text-muted-foreground">Nothing to review.</li>}
        {pending.map((p) => (
          <li key={p.id} className="flex items-center gap-2">
            <span className="w-20 shrink-0 text-xs text-faint">{kindLabel[p.kind]}</span>
            <span className="flex-1">
              <b>{p.text}</b> <span className="text-muted-foreground">{p.english}</span>
            </span>
            <Button size="sm" variant="outline" disabled={decide.isPending} onClick={() => decide.mutate({ id: p.id, accept: true })}>
              <Plus /> Add
            </Button>
            <Button size="sm" variant="ghost" disabled={decide.isPending} onClick={() => decide.mutate({ id: p.id, accept: false })}>
              Dismiss
            </Button>
          </li>
        ))}
        {decide.error && <li className="text-destructive">{String(decide.error)}</li>}
      </ul>
    </details>
  );
}
