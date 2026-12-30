import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Channel } from "@tauri-apps/api/core";
import { commands, type Language, type Scenario, type TurnEvent } from "@/bindings";
import { cardsKey } from "@/lib/cards";

const key = ["conversations"] as const;

export const useConversations = (language: Language) =>
  useQuery({ queryKey: [...key, "list", language], queryFn: () => commands.listConversations(language) });

export const useConversation = (id: string) =>
  useQuery({ queryKey: [...key, "one", id], queryFn: () => commands.getConversation(id) });

/** One call with the Default model; refetch for 3 more. Not saved. */
export const useTopicSuggestions = (language: Language) =>
  useQuery({ queryKey: [...key, "topics", language], queryFn: () => commands.suggestTopics(language) });

export const useMakeScenario = () =>
  useMutation({
    mutationFn: ({ language, topic, context }: { language: Language; topic: string; context: string }) =>
      commands.makeScenario(language, topic, context),
  });

export function useStartConversation() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: ({ language, topic, scenario }: { language: Language; topic: string; scenario: Scenario }) =>
      commands.startConversation(language, topic, scenario),
    onSuccess: () => qc.invalidateQueries({ queryKey: key }),
  });
}

// ponytail: one turn per Conversation at a time is enforced here, not in Rust; StrictMode's double effect
// and a double click both land here.
const inFlight = new Set<string>();

/**
 * The Partner's next reply: with `text`, after saving it as the Learner's message. `onEvent` gets the reply
 * as it streams. Refetches the Conversation (and Progress, which counts its messages) when it's done.
 * Returns `null` without doing anything while another turn of this Conversation runs.
 */
export function useTurn(id: string) {
  const qc = useQueryClient();
  return (text: string | null, onEvent: (e: TurnEvent) => void) => (inFlight.has(id) ? null : run(text, onEvent));
  async function run(text: string | null, onEvent: (e: TurnEvent) => void) {
    inFlight.add(id);
    const channel = new Channel<TurnEvent>();
    channel.onmessage = (e) => {
      // The Feedback is saved: show it now, before the Partner's nudge streams in.
      if (e.kind === "feedback") qc.invalidateQueries({ queryKey: [...key, "one", id] });
      onEvent(e);
    };
    try {
      await commands.partnerTurn(id, text, channel);
    } finally {
      inFlight.delete(id);
      await Promise.all([qc.invalidateQueries({ queryKey: key }), qc.invalidateQueries({ queryKey: [...cardsKey, "progress"] })]);
    }
  }
}
