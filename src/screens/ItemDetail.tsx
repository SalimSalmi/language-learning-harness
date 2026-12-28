import { useState, type ReactNode } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { ChevronLeft } from "lucide-react";
import type { Item_Serialize as Item } from "@/bindings";
import { Empty, Page } from "@/components/Page";
import { WordText } from "@/components/WordText";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { useDeleteItem, useItem, useSetSuspended, useUpdateItem } from "@/lib/cards";

const field =
  "w-full rounded-md border border-input bg-transparent px-3 py-1.5 text-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50";

export function ItemDetail() {
  const { id } = useParams();
  const item = useItem(id!);
  const title = (
    <Link to="/cards" className="flex items-center gap-1 hover:text-brand">
      <ChevronLeft size={16} /> Cards
    </Link>
  );
  if (item.isError) return <Page title={title}><Empty>Couldn't load this Item: {String(item.error)}</Empty></Page>;
  // Keyed on the Item, so the form starts from its saved fields.
  return <Page title={title}>{item.data && <Editor key={item.data.id} item={item.data} />}</Page>;
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="flex flex-col gap-1">
      <span className="text-xs text-muted-foreground">{label}</span>
      {children}
    </label>
  );
}

function Editor({ item }: { item: Item }) {
  const [edit, setEdit] = useState({
    text: item.text,
    reading: item.reading ?? "",
    gender: item.gender ?? "",
    gloss: item.gloss,
    note: item.note,
  });
  const update = useUpdateItem();
  const suspend = useSetSuspended();
  const del = useDeleteItem();
  const [confirming, setConfirming] = useState(false);
  const navigate = useNavigate();
  const set = (k: keyof typeof edit) => (e: { target: { value: string } }) => setEdit({ ...edit, [k]: e.target.value });
  const word = item.kind === "word";
  const dirty =
    edit.text !== item.text || edit.reading !== (item.reading ?? "") || edit.gender !== (item.gender ?? "") ||
    edit.gloss !== item.gloss || edit.note !== item.note;
  const error = update.error ?? suspend.error ?? del.error;

  return (
    <div className="flex flex-col gap-4">
      <div className="text-xs text-faint capitalize">
        {item.kind} · from {item.origin === "starter" ? "the starter deck" : item.origin}
      </div>
      {!word && (
        <div className="text-2xl">
          <WordText language={item.language} text={item.text} />
        </div>
      )}
      <Row label={word ? (item.language === "zh" ? "Hanzi" : "Lemma") : "Sentence"}>
        <input className={field} value={edit.text} onChange={set("text")} />
      </Row>
      {word && item.language === "zh" && (
        <Row label="Pinyin">
          <input className={field} value={edit.reading} onChange={set("reading")} />
        </Row>
      )}
      {word && item.language === "nl" && (
        <Row label="Article (de / het)">
          <input className={field} value={edit.gender} onChange={set("gender")} />
        </Row>
      )}
      <Row label={word ? "Gloss" : "English"}>
        <input className={field} value={edit.gloss} onChange={set("gloss")} />
      </Row>
      {item.original && (
        <Row label="Your attempt">
          <div className="text-sm text-muted-foreground line-through">{item.original}</div>
        </Row>
      )}
      <Row label="Learner note">
        <textarea className={field} rows={4} value={edit.note} onChange={set("note")} />
      </Row>
      <div className="flex items-center gap-2">
        <Button
          disabled={!dirty || update.isPending}
          onClick={() =>
            update.mutate({ id: item.id, edit: { ...edit, reading: edit.reading || null, gender: edit.gender || null } })
          }
        >
          Save
        </Button>
        <div className="grow" />
        <Label htmlFor="suspended" className="font-normal">
          Suspended
        </Label>
        <Switch
          id="suspended"
          checked={item.suspended}
          onCheckedChange={(suspended) => suspend.mutate({ id: item.id, suspended })}
        />
        <Button
          variant="outline"
          className="text-destructive"
          disabled={del.isPending}
          onBlur={() => setConfirming(false)}
          onClick={() => (confirming ? del.mutateAsync(item.id).then(() => navigate("/cards")) : setConfirming(true))}
        >
          {confirming ? "Delete? Its review history is kept" : "Delete"}
        </Button>
      </div>
      {error && <p className="text-sm text-destructive">{String(error)}</p>}
    </div>
  );
}
