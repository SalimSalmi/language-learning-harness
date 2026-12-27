import { useState } from "react";
import type { Language, LanguageInfo, Settings_Serialize as Settings } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { LevelSelect } from "@/components/LevelSelect";
import { firstOpenPrompt } from "@/lib/level";
import { useLanguages, useSetActiveLanguage, useSetLevel } from "@/lib/settings";

/**
 * Asks for the Level the first time a language is opened, and on a fresh install for the language too.
 * It can't be dismissed without an answer.
 */
export function LevelPrompt({ settings }: { settings: Settings }) {
  const prompt = firstOpenPrompt(settings);
  const languages = useLanguages().data;
  if (!prompt || !languages) return null;
  // Keyed so the preselection resets when a different language needs its Level.
  return <FirstOpenDialog key={prompt.language ?? "fresh"} fixed={prompt.language} languages={languages} />;
}

function FirstOpenDialog({ fixed, languages }: { fixed: Language | null; languages: LanguageInfo[] }) {
  const [language, setLanguage] = useState<Language>(fixed ?? languages[0].language);
  const info = languages.find((l) => l.language === language)!;
  const [level, setLevel] = useState(info.levels[0]);
  const saveLevel = useSetLevel();
  const setActive = useSetActiveLanguage();
  const pending = saveLevel.isPending || setActive.isPending;
  const error = saveLevel.error ?? setActive.error;

  const choose = (l: LanguageInfo) => {
    setLanguage(l.language);
    setLevel(l.levels[0]);
  };

  const start = async () => {
    await saveLevel.mutateAsync({ language, level });
    if (fixed === null) await setActive.mutateAsync(language);
  };

  return (
    <Dialog open>
      <DialogContent
        showCloseButton={false}
        onEscapeKeyDown={(e) => e.preventDefault()}
        onInteractOutside={(e) => e.preventDefault()}
      >
        <DialogHeader>
          <DialogTitle>{fixed === null ? "What would you like to learn?" : `What's your ${info.name} Level?`}</DialogTitle>
          <DialogDescription>
            Conversations are pitched to your Level. You can change it any time in Settings.
          </DialogDescription>
        </DialogHeader>
        {fixed === null && (
          <div className="flex gap-2" role="radiogroup" aria-label="Target language">
            {languages.map((l) => (
              <Button
                key={l.language}
                role="radio"
                aria-checked={l.language === language}
                variant={l.language === language ? "default" : "outline"}
                onClick={() => choose(l)}
              >
                {l.name}
              </Button>
            ))}
          </div>
        )}
        <div className="flex items-center justify-between">
          <Label htmlFor="first-level">Level</Label>
          <LevelSelect id="first-level" levels={info.levels} value={level} onChange={setLevel} />
        </div>
        {error && <p className="text-sm text-destructive">{String(error)}</p>}
        <DialogFooter>
          <Button disabled={pending} onClick={() => start().catch(() => {})}>
            Start learning {info.name}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
