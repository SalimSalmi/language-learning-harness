import { useState, type ReactNode } from "react";
import { Link } from "react-router";
import { ChevronRight } from "lucide-react";
import type { AgentModel, Language, Provider, ProviderStatus, Theme } from "@/bindings";
import { Button } from "@/components/ui/button";
import { Page } from "@/components/Page";
import { LanguageSelect } from "@/components/LanguageSelect";
import { LevelDialog } from "@/components/LevelDialog";
import { LevelSelect } from "@/components/LevelSelect";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { needsLevel } from "@/lib/level";
import {
  useLanguages,
  useSetActiveLanguage,
  useSetDailyTargets,
  useSetLevel,
  useSetPinyin,
  useSetTheme,
  useSettings,
} from "@/lib/settings";
import {
  agentNames,
  providerNames,
  testModel,
  useLlmSettings,
  useModelNames,
  useRemoveProvider,
  useSetModel,
  useSetProviderKey,
  useSetProviderUrl,
} from "@/lib/llm";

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

/** A whole number, saved when the field loses focus. Invalid input snaps back to the saved value. */
function NumberField({ id, value, min, onSave }: { id: string; value: number; min: number; onSave: (n: number) => void }) {
  const [draft, setDraft] = useState(String(value));
  const commit = () => {
    const n = Number(draft);
    if (Number.isInteger(n) && n >= min) {
      if (n !== value) onSave(n);
    } else setDraft(String(value));
  };
  return (
    <input
      id={id}
      type="number"
      min={min}
      value={draft}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
      className="h-9 w-24 rounded-md border border-input bg-transparent px-3 text-right text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
    />
  );
}

const inputClass =
  "h-9 min-w-0 flex-1 rounded-md border border-input bg-transparent px-3 text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50";

/** A cloud Provider's key (write-only: it goes to the Keychain), or a local Provider's base URL. */
function ProviderRow({ status }: { status: ProviderStatus }) {
  const { provider, setUp, baseUrl } = status;
  const local = baseUrl !== null;
  const [draft, setDraft] = useState(baseUrl ?? "");
  const setKey = useSetProviderKey();
  const setUrl = useSetProviderUrl();
  const remove = useRemoveProvider();
  const save = () =>
    local
      ? setUrl.mutate({ provider, url: draft })
      : setKey.mutate({ provider, key: draft }, { onSuccess: () => setDraft("") });
  const error = setKey.error ?? setUrl.error ?? remove.error;
  const id = `provider-${provider}`;
  return (
    <div className="flex flex-col gap-1">
      <div className="flex min-h-9 items-center gap-3">
        <Label htmlFor={id} className="w-24 shrink-0 font-normal">
          {providerNames[provider]}
        </Label>
        <input
          id={id}
          type={local ? "url" : "password"}
          autoComplete="off"
          placeholder={local ? "" : setUp ? "Key saved in the Keychain" : "API key"}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && draft.trim() && save()}
          className={inputClass}
        />
        <Button size="sm" variant="outline" disabled={!draft.trim() || (local && setUp && draft === baseUrl)} onClick={save}>
          {setUp ? "Save" : "Set up"}
        </Button>
        {setUp && (
          <Button
            size="sm"
            variant="ghost"
            onClick={() => remove.mutate(provider)}
          >
            Remove
          </Button>
        )}
      </div>
      {error && <p className="text-sm text-destructive">{String(error)}</p>}
    </div>
  );
}

const USE_DEFAULT = "use-default";

/** One agent's model: a set-up Provider plus a free-text model id with fetched suggestions, and a Test button. */
function ModelRow({ model, providers }: { model: AgentModel; providers: ProviderStatus[] }) {
  const { agent, chosen } = model;
  const [provider, setProvider] = useState<Provider | undefined>(chosen?.provider);
  const [draft, setDraft] = useState(chosen?.model ?? "");
  const [test, setTest] = useState<{ reply: string; done?: boolean; error?: string } | null>(null);
  const names = useModelNames(provider);
  const setModel = useSetModel();
  const usable = providers.filter((p) => p.setUp).map((p) => p.provider);
  const save = (p: Provider | undefined, m: string) => {
    setTest(null);
    if (p && m.trim() && (p !== chosen?.provider || m.trim() !== chosen?.model)) setModel.mutate({ agent, model: { provider: p, model: m } });
  };
  const runTest = () => {
    setTest({ reply: "" });
    // A test cleared by a save meanwhile stays cleared.
    testModel(agent, (chunk) => setTest((t) => t && { reply: t.reply + chunk }))
      .then(() => setTest((t) => t && { reply: t.reply, done: true }))
      .catch((e) => setTest((t) => t && { reply: "", error: String(e) }));
  };
  // A Provider picked but no model id saved for it yet: Test would still call the saved model, so it waits.
  const unsaved = provider !== chosen?.provider;
  const id = `model-${agent}`;
  const listId = `${id}-names`;
  return (
    <div className="flex flex-col gap-1">
      <div className="flex min-h-9 items-center gap-3">
        <Label htmlFor={id} className="w-24 shrink-0 font-normal">
          {agentNames[agent]}
        </Label>
        <Select
          value={provider ?? (agent === "default" ? "" : USE_DEFAULT)}
          onValueChange={(v) => {
            if (v === USE_DEFAULT) {
              setProvider(undefined);
              setDraft("");
              setTest(null);
              setModel.mutate({ agent, model: null });
            } else {
              // A model id belongs to its Provider: start empty, and keep the saved choice until a new id is entered.
              setProvider(v as Provider);
              setDraft(v === chosen?.provider ? chosen.model : "");
              setTest(null);
            }
          }}
        >
          <SelectTrigger className="w-36">
            <SelectValue placeholder="Provider" />
          </SelectTrigger>
          <SelectContent>
            {agent !== "default" && <SelectItem value={USE_DEFAULT}>Use Default</SelectItem>}
            {/* Keep a choice whose Provider was removed visible, so the Learner sees why it doesn't work. */}
            {[...new Set([...usable, ...(chosen ? [chosen.provider] : [])])].map((p) => (
              <SelectItem key={p} value={p}>
                {providerNames[p]}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <input
          id={id}
          list={listId}
          placeholder={provider ? "Model id" : ""}
          disabled={!provider}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => save(provider, draft)}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          className={inputClass}
        />
        <datalist id={listId}>
          {names.data?.map((n) => <option key={n} value={n} />)}
        </datalist>
        <Button size="sm" variant="outline" disabled={!model.effective || unsaved || (test !== null && !test.done && !test.error)} onClick={runTest}>
          Test
        </Button>
      </div>
      {unsaved && provider && (
        <p className="text-sm text-muted-foreground">Enter a {providerNames[provider]} model id to save it.</p>
      )}
      {chosen && !model.effective && (
        <p className="text-sm text-destructive">{providerNames[chosen.provider]} isn't set up any more.</p>
      )}
      {setModel.error && <p className="text-sm text-destructive">{String(setModel.error)}</p>}
      {test?.error && <p className="text-sm break-words text-destructive">{test.error}</p>}
      {test && !test.error && (
        <p className="text-sm text-muted-foreground">
          {test.done && <span className="font-medium text-green-600 dark:text-green-500">OK </span>}
          {test.reply.trim() ? `"${test.reply.trim()}"` : test.done ? "" : "Calling…"}
        </p>
      )}
    </div>
  );
}

function ProvidersAndModels() {
  const llm = useLlmSettings().data;
  if (!llm) return null;
  return (
    <>
      <Group title="Providers">
        {llm.providers.map((p) => (
          // Remounts when the saved state changes, so the field shows what's saved (a removed URL goes back to the default).
          <ProviderRow key={`${p.provider}-${p.setUp}-${p.baseUrl}`} status={p} />
        ))}
        <p className="text-xs text-muted-foreground">Keys are kept in the macOS Keychain. Local Providers need only their URL.</p>
      </Group>
      <Group title="Models">
        {llm.models.map((m) => (
          <ModelRow key={`${m.agent}-${m.chosen?.provider}-${m.chosen?.model}`} model={m} providers={llm.providers} />
        ))}
        <p className="text-xs text-muted-foreground">
          The Partner, Coach, Evaluator and Tutor use the Default model unless you pick one for them. Changes apply from the next call.
        </p>
      </Group>
    </>
  );
}

export function SettingsScreen() {
  const settings = useSettings().data;
  const languages = useLanguages().data;
  const setActive = useSetActiveLanguage();
  const setLevel = useSetLevel();
  const setPinyin = useSetPinyin();
  const setTheme = useSetTheme();
  const setTargets = useSetDailyTargets();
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
          <Row label="Daily goal (Card ratings)" htmlFor="daily-goal">
            <NumberField
              key={`goal-${info.language}`}
              id="daily-goal"
              value={active.dailyGoal}
              min={1}
              onSave={(dailyGoal) => setTargets.mutate({ language: info.language, dailyGoal, newCardLimit: active.newCardLimit })}
            />
          </Row>
          <Row label="New card limit (per day)" htmlFor="new-card-limit">
            <NumberField
              key={`new-${info.language}`}
              id="new-card-limit"
              value={active.newCardLimit}
              min={0}
              onSave={(newCardLimit) =>
                setTargets.mutate({ language: info.language, dailyGoal: active.dailyGoal, newCardLimit })
              }
            />
          </Row>
          {setTargets.error && <p className="text-sm text-destructive">{String(setTargets.error)}</p>}
        </Group>

        <ProvidersAndModels />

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
