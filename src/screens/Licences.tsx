import { Link } from "react-router";
import { ChevronLeft } from "lucide-react";
import { Page } from "@/components/Page";

const CREDITS: { name: string; url: string; text: string }[] = [
  {
    name: "CC-CEDICT",
    url: "https://cc-cedict.org/wiki/",
    text: "The Chinese dictionary, by MDBG and the CC-CEDICT contributors. Licensed under CC BY-SA 4.0.",
  },
  {
    name: "Wiktionary",
    url: "https://en.wiktionary.org/",
    text: "The Dutch dictionary and word forms, from English Wiktionary by its contributors, extracted with wiktextract (kaikki.org). Licensed under CC BY-SA 4.0.",
  },
  {
    name: "HSK 3.0 word list",
    url: "https://github.com/ivankra/hsk30",
    text: "The Chinese starter deck's word set: the HSK 3.0 standard (GF0025-2021), transcribed by ivankra/hsk30 (MIT).",
  },
  {
    name: "wordfreq",
    url: "https://github.com/rspeer/wordfreq",
    text: "Word frequencies used to order the starter decks, by Robyn Speer. Data licensed under CC BY-SA 4.0.",
  },
  {
    name: "SUBTLEX",
    url: "https://www.ugent.be/pp/experimentele-psychologie/en/research/documents/subtlex",
    text: "wordfreq includes subtitle frequencies from SUBTLEX-NL (Keuleers, Brysbaert & New, 2010) and SUBTLEX-CH (Cai & Brysbaert, 2010). Thanks to their authors.",
  },
];

export function Licences() {
  return (
    <Page
      title={
        <Link to="/settings" className="-ml-2 inline-flex items-center gap-1 text-brand">
          <ChevronLeft size={16} />
          Licences
        </Link>
      }
    >
      <p className="text-muted-foreground">
        The language data ships as separate files, each licensed CC BY-SA 4.0. It's built from these sources:
      </p>
      <ul className="flex flex-col divide-y divide-line overflow-hidden rounded-lg ring-1 ring-line">
        {CREDITS.map((c) => (
          <li key={c.name} className="flex flex-col gap-1 p-3">
            <span className="font-medium">{c.name}</span>
            <span className="text-xs text-muted-foreground">{c.text}</span>
            <span className="text-xs text-faint select-all">{c.url}</span>
          </li>
        ))}
      </ul>
    </Page>
  );
}
