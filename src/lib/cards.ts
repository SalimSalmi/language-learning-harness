import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { commands, type ItemEdit_Deserialize as ItemEdit, type Language } from "@/bindings";
import { useSettings } from "@/lib/settings";

// Everything about Items, Cards and the queue lives under one key, so any change refetches it all.
export const cardsKey = ["cards"] as const;

/** The active Target language and its settings, once a Level has been picked. */
export function useActive() {
  const s = useSettings().data;
  const language = s?.activeLanguage ?? null;
  return { language, settings: s?.languages.find((l) => l.language === language) };
}

export const useQueue = (language: Language) =>
  useQuery({ queryKey: [...cardsKey, "queue", language], queryFn: () => commands.reviewNext(language) });

export const useItems = (language: Language) =>
  useQuery({ queryKey: [...cardsKey, "items", language], queryFn: () => commands.listItems(language) });

export const useItem = (id: string) => useQuery({ queryKey: [...cardsKey, "item", id], queryFn: () => commands.getItem(id) });

function useCardsMutation<T, R>(run: (arg: T) => Promise<R>) {
  const qc = useQueryClient();
  return useMutation({ mutationFn: run, onSuccess: () => qc.invalidateQueries({ queryKey: cardsKey }) });
}

export const useRate = () => useCardsMutation(({ cardId, rating }: { cardId: string; rating: number }) => commands.rateCard(cardId, rating));
export const useAddExtras = () =>
  useCardsMutation(({ language, newCards, ahead }: { language: Language; newCards: number; ahead: number }) =>
    commands.addExtras(language, newCards, ahead),
  );
export const useUpdateItem = () => useCardsMutation(({ id, edit }: { id: string; edit: ItemEdit }) => commands.updateItem(id, edit));
export const useSetSuspended = () =>
  useCardsMutation(({ id, suspended }: { id: string; suspended: boolean }) => commands.setSuspended(id, suspended));
export const useDeleteItem = () => useCardsMutation((id: string) => commands.deleteItem(id));
export const useAddWord = () =>
  useCardsMutation(({ language, headword }: { language: Language; headword: string }) => commands.addWord(language, headword));

export const useTokens = (language: Language, text: string) =>
  useQuery({ queryKey: ["tokens", language, text], queryFn: () => commands.tokenise(language, text) });

// Under cardsKey, so every rating refetches it.
export const useProgress = (language: Language) =>
  useQuery({ queryKey: [...cardsKey, "progress", language], queryFn: () => commands.progress(language) });
