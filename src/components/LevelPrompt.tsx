import { useState } from "react";
import type { Settings_Serialize as Settings } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { LevelSelect } from "@/components/LevelSelect";
import { languageNeedingLevel } from "@/lib/level";
import { useLanguages, useSetLevel } from "@/lib/settings";

/** Asks for the Level the first time a language is opened. It can't be dismissed without one. */
export function LevelPrompt({ settings }: { settings: Settings }) {
  const language = languageNeedingLevel(settings);
  const info = useLanguages().data?.find((l) => l.language === language);
  if (!info) return null;
  // Keyed so the preselection resets when a different language needs its Level.
  return <LevelDialog key={info.language} language={info.language} name={info.name} levels={info.levels} />;
}

function LevelDialog({ language, name, levels }: { language: Settings["activeLanguage"]; name: string; levels: string[] }) {
  const [level, setLevel] = useState(levels[0]);
  const save = useSetLevel();

  return (
    <Dialog open>
      <DialogContent showCloseButton={false} onEscapeKeyDown={(e) => e.preventDefault()} onInteractOutside={(e) => e.preventDefault()}>
        <DialogHeader>
          <DialogTitle>What's your {name} Level?</DialogTitle>
          <DialogDescription>
            Conversations are pitched to it. You can change it any time in Settings.
          </DialogDescription>
        </DialogHeader>
        <div className="flex items-center justify-between">
          <Label htmlFor="first-level">Level</Label>
          <LevelSelect id="first-level" levels={levels} value={level} onChange={setLevel} />
        </div>
        {save.isError && <p className="text-sm text-destructive">{String(save.error)}</p>}
        <DialogFooter>
          <Button disabled={save.isPending} onClick={() => save.mutate({ language, level })}>
            Start learning {name}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
