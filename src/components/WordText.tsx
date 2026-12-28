import { useState } from "react";
import { useNavigate } from "react-router";
import { Popover } from "radix-ui";
import { Check, Plus } from "lucide-react";
import { commands, type Language, type Lookup_Serialize as Lookup } from "@/bindings";
import { Button } from "@/components/ui/button";
import { useAddWord, useTokens } from "@/lib/cards";
import { pieces } from "@/lib/spans";

/** Target-language text whose words open the dictionary popup. */
export function WordText({ language, text }: { language: Language; text: string }) {
  const tokens = useTokens(language, text);
  if (!tokens.data) return <>{text}</>;
  return (
    <>
      {pieces(text, tokens.data).map((p, i) =>
        p.lemmas ? <Word key={i} language={language} text={p.text} lemmas={p.lemmas} /> : <span key={i}>{p.text}</span>,
      )}
    </>
  );
}

function Word({ language, text, lemmas }: { language: Language; text: string; lemmas: string[] }) {
  const [lemma, setLemma] = useState<string | null>(null);
  const [found, setFound] = useState<Lookup | null>(null);
  const [error, setError] = useState<string | null>(null);
  const add = useAddWord();
  const navigate = useNavigate();

  // Looked up on the click itself, not in an effect: a click on an existing Word logs exactly one signal.
  const open = (l: string) => {
    setLemma(l);
    setError(null);
    commands.lookUp(language, l).then(setFound, (e) => setError(String(e)));
  };

  return (
    <Popover.Root open={lemma !== null} onOpenChange={(o) => !o && (setLemma(null), setFound(null))}>
      <Popover.Trigger asChild>
        <span
          role="button"
          tabIndex={0}
          onClick={(e) => (e.stopPropagation(), open(lemmas[0]))}
          className="cursor-pointer rounded-xs hover:bg-brand-soft"
        >
          {text}
        </span>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          align="start"
          sideOffset={6}
          onClick={(e) => e.stopPropagation()}
          className="z-50 flex w-[300px] flex-col gap-1.5 rounded-lg bg-popover p-3.5 text-left text-sm shadow-[var(--shadow-float)]"
        >
          {lemmas.length > 1 && (
            <div className="flex flex-wrap gap-1">
              {lemmas.map((l) => (
                <button
                  key={l}
                  onClick={() => open(l)}
                  className="rounded-sm px-1.5 text-xs text-muted-foreground aria-pressed:bg-ink-2 aria-pressed:text-foreground"
                  aria-pressed={l === lemma}
                >
                  {l}
                </button>
              ))}
            </div>
          )}
          {error && <p className="text-destructive">{error}</p>}
          {found?.entries.length === 0 && <p className="text-muted-foreground">Not in the dictionary.</p>}
          {found?.entries.slice(0, 3).map((e) => (
            <div key={e.id}>
              <div>
                <b className="text-base">{e.gender && e.gender + " "}{e.headword}</b>
                {e.reading && <span className="text-muted-foreground"> {e.reading}</span>}
                {e.pos && <span className="text-faint"> · {e.pos}</span>}
              </div>
              <div className="text-muted-foreground">{e.glosses.slice(0, 4).join("; ")}</div>
            </div>
          ))}
          {found && found.entries.length > 0 && (
            <div className="mt-1 flex items-center gap-2">
              {found.wordId ? (
                <Button variant="ghost" size="sm" onClick={() => navigate(`/cards/${found.wordId}`)}>
                  <Check /> In your cards
                </Button>
              ) : (
                <Button
                  size="sm"
                  disabled={add.isPending}
                  onClick={() => add.mutateAsync({ language, headword: lemma! }).then((wordId) => setFound({ ...found, wordId }), (e) => setError(String(e)))}
                >
                  <Plus /> Add to cards
                </Button>
              )}
            </div>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
