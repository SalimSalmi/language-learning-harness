import type { Language, LanguageInfo } from "@/bindings";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";

/** A dropdown rather than buttons, so it stays tidy however many Target languages there are. */
export function LanguageSelect({
  id,
  languages,
  value,
  onChange,
}: {
  id?: string;
  languages: LanguageInfo[];
  value: Language | undefined;
  onChange: (language: Language) => void;
}) {
  return (
    <Select value={value} onValueChange={(v) => onChange(v as Language)}>
      <SelectTrigger id={id} className="w-48">
        <SelectValue placeholder="Choose a language" />
      </SelectTrigger>
      <SelectContent>
        {languages.map((l) => (
          <SelectItem key={l.language} value={l.language}>
            {l.name}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
