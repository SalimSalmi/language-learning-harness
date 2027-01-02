import { useEffect, useRef, useState } from "react";
import { Link, useParams } from "react-router";
import { ChevronLeft, SendHorizontal } from "lucide-react";
import type { Conversation_Serialize as Conv, Message_Serialize as Message } from "@/bindings";
import { Empty, Page } from "@/components/Page";
import { WordText } from "@/components/WordText";
import { Button } from "@/components/ui/button";
import { useConversation, useTurn } from "@/lib/conversations";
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
        <Bubble key={m.id} conv={conv} m={m} />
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
      <form
        className="sticky bottom-0 mt-auto flex gap-2 bg-background py-3"
        onSubmit={(e) => (e.preventDefault(), send())}
      >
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
  );
}

const bubble = "max-w-[85%] rounded-lg px-3 py-2 whitespace-pre-wrap";
const partner = `${bubble} self-start bg-ink-1`;
const learner = `${bubble} self-end bg-brand-soft`;

function Bubble({ conv, m }: { conv: Conv; m: Message }) {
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
  return (
    <div className={m.role === "learner" ? learner : partner}>
      <WordText language={conv.language} text={m.text} />
    </div>
  );
}
