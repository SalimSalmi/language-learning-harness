import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { commands, type Language, type Theme } from "@/bindings";
import { cardsKey } from "@/lib/cards";

const keys = { settings: ["settings"], languages: ["languages"] } as const;

export const useSettings = () => useQuery({ queryKey: keys.settings, queryFn: () => commands.getSettings() });

/** Fixed per-language facts (name, Level scale, pinyin); never changes while the app runs. */
export const useLanguages = () =>
  useQuery({ queryKey: keys.languages, queryFn: () => commands.languages(), staleTime: Infinity });

function useSettingsMutation<T>(run: (arg: T) => Promise<null>) {
  const qc = useQueryClient();
  return useMutation({ mutationFn: run, onSuccess: () => qc.invalidateQueries({ queryKey: keys.settings }) });
}

export const useSetActiveLanguage = () => useSettingsMutation((l: Language) => commands.setActiveLanguage(l));
export const useSetTheme = () => useSettingsMutation((t: Theme) => commands.setTheme(t));
export const useSetLevel = () =>
  useSettingsMutation(({ language, level }: { language: Language; level: string }) => commands.setLevel(language, level));
export const useSetPinyin = () =>
  useSettingsMutation(({ language, on }: { language: Language; on: boolean }) => commands.setPinyin(language, on));
/** Also refetches the Review queue, which shows the Daily goal and applies the New card limit. */
export function useSetDailyTargets() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: ({ language, dailyGoal, newCardLimit }: { language: Language; dailyGoal: number; newCardLimit: number }) =>
      commands.setDailyTargets(language, dailyGoal, newCardLimit),
    onSuccess: () => Promise.all([qc.invalidateQueries({ queryKey: keys.settings }), qc.invalidateQueries({ queryKey: cardsKey })]),
  });
}
