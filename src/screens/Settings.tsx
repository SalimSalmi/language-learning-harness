import { useState, type ReactNode } from "react";
import { Link } from "react-router";
import { ChevronRight } from "lucide-react";
import type { Language, Theme } from "@/bindings";
import { Page } from "@/components/Page";
import { LanguageSelect } from "@/components/LanguageSelect";
import { LevelDialog } from "@/components/LevelDialog";
import { LevelSelect } from "@/components/LevelSelect";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { needsLevel } from "@/lib/level";
import { useLanguages, useSetActiveLanguage, useSetLevel, useSetPinyin, useSetTheme, useSettings } from "@/lib/settings";

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3">
      <h2 className="mt-2 text-xs font-medium text-faint">{title}</h2>
      {children}
    </section>
  );
}

function Row({ label, htmlFor, children }: { label: string; htmlFor: string; children: ReactNode }) {
  return (
    <div className="flex min-h-9 items-center justify-between gap-4">
      <Label htmlFor={htmlFor} className="font-normal">
        {label}
      </Label>
      {children}
    </div>
  );
}

export function SettingsScreen() {
  const settings = useSettings().data;
  const languages = useLanguages().data;
  const setActive = useSetActiveLanguage();
  const setLevel = useSetLevel();
  const setPinyin = useSetPinyin();
  const setTheme = useSetTheme();
  // A language picked before its first open: its Level is asked first, and the switch can be cancelled.
  const [switchTo, setSwitchTo] = useState<Language | null>(null);
  // No active language yet means the first-open prompt is up; there's nothing to configure behind it.
  if (!settings || !languages || !settings.activeLanguage) return <Page title="Settings">{null}</Page>;

  const info = languages.find((l) => l.language === settings.activeLanguage)!;
  const active = settings.languages.find((l) => l.language === settings.activeLanguage)!;

  return (
    <Page title="Settings">
      <div className="flex max-w-[520px] flex-col gap-3">
        <Group title="Language">
          <Row label="Learning" htmlFor="language">
            <LanguageSelect
              id="language"
              languages={languages}
              value={settings.activeLanguage}
              onChange={(l) => (needsLevel(settings, l) ? setSwitchTo(l) : setActive.mutate(l))}
            />
          </Row>
          <p className="text-xs text-muted-foreground">Cards, reviews, Streak, stats and Conversations are kept per language.</p>
        </Group>

        <Group title={info.name}>
          <Row label="Level" htmlFor="level">
            <LevelSelect
              id="level"
              levels={info.levels}
              value={active.level ?? undefined}
              onChange={(level) => setLevel.mutate({ language: info.language, level })}
            />
          </Row>
          {info.hasPinyin && (
            <Row label="Show pinyin" htmlFor="pinyin">
              <Switch
                id="pinyin"
                checked={active.pinyin}
                onCheckedChange={(on) => setPinyin.mutate({ language: info.language, on })}
              />
            </Row>
          )}
        </Group>

        <Group title="App">
          <Row label="Theme" htmlFor="theme">
            <Select value={settings.theme} onValueChange={(t) => setTheme.mutate(t as Theme)}>
              <SelectTrigger id="theme" className="w-48">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="system">System</SelectItem>
                <SelectItem value="light">Light</SelectItem>
                <SelectItem value="dark">Dark</SelectItem>
              </SelectContent>
            </Select>
          </Row>
          <Link
            to="/settings/licences"
            className="flex min-h-9 items-center justify-between rounded-sm text-sm hover:text-brand"
          >
            Licences
            <ChevronRight size={16} className="text-icon" />
          </Link>
        </Group>
      </div>
      {switchTo && (
        <LevelDialog
          key={switchTo}
          languages={languages}
          language={switchTo}
          onCancel={() => setSwitchTo(null)}
          onDone={() => setSwitchTo(null)}
        />
      )}
    </Page>
  );
}
