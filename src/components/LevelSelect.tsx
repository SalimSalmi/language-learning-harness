import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";

export function LevelSelect({
  id,
  levels,
  value,
  onChange,
}: {
  id?: string;
  levels: string[];
  value: string | undefined;
  onChange: (level: string) => void;
}) {
  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger id={id} className="w-48">
        <SelectValue placeholder="Choose a Level" />
      </SelectTrigger>
      <SelectContent>
        {levels.map((l) => (
          <SelectItem key={l} value={l}>
            {l}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
