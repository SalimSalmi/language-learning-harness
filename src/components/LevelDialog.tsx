import { useState } from "react";
import type { Language, LanguageInfo } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { LanguageSelect } from "@/components/LanguageSelect";
import { LevelSelect } from "@/components/LevelSelect";
import { useSetActiveLanguage, useSetLevel } from "@/lib/settings";

/**
 * Asks for a language's Level on its first open, then switches to it.
 * Without `language` (a fresh install) it asks for the language too; without `onCancel` it can't be dismissed.
 */
export function LevelDialog({
  languages,
  language: fixed,
  onCancel,
  onDone,
}: {
  languages: LanguageInfo[];
  language?: Language;
  onCancel?: () => void;
  onDone?: () => void;
}) {
  const [language, setLanguage] = useState<Language>(fixed ?? languages[0].language);
  const info = languages.find((l) => l.language === language)!;
  const [level, setLevel] = useState(info.levels[0]);
  const saveLevel = useSetLevel();
  const setActive = useSetActiveLanguage();
  const pending = saveLevel.isPending || setActive.isPending;
  const error = saveLevel.error ?? setActive.error;

  const choose = (l: Language) => {
    setLanguage(l);
    setLevel(languages.find((i) => i.language === l)!.levels[0]);
  };

  const start = async () => {
    await saveLevel.mutateAsync({ language, level });
    await setActive.mutateAsync(language);
    onDone?.();
  };

  const block = (e: Event) => {
    if (!onCancel) e.preventDefault();
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel?.()}>
      <DialogContent showCloseButton={false} onEscapeKeyDown={block} onInteractOutside={block}>
        <DialogHeader>
          <DialogTitle>{fixed ? `What's your ${info.name} Level?` : "What would you like to learn?"}</DialogTitle>
          <DialogDescription>Conversations are pitched to your Level. You can change it any time in Settings.</DialogDescription>
        </DialogHeader>
        {!fixed && (
          <div className="flex items-center justify-between">
            <Label htmlFor="first-language">Language</Label>
            <LanguageSelect id="first-language" languages={languages} value={language} onChange={choose} />
          </div>
        )}
        <div className="flex items-center justify-between">
          <Label htmlFor="first-level">Level</Label>
          <LevelSelect id="first-level" levels={info.levels} value={level} onChange={setLevel} />
        </div>
        {error && <p className="text-sm text-destructive">{String(error)}</p>}
        <DialogFooter>
          {onCancel && (
            <Button variant="outline" onClick={onCancel}>
              Cancel
            </Button>
          )}
          <Button disabled={pending} onClick={() => start().catch(() => {})}>
            Start learning {info.name}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
