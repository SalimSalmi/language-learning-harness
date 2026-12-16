# Dictionary data sources (issue #3)

Question: which offline dictionaries can be bundled for Chinese→English and Dutch→English, under what licences, how big, what entry shape, and where an LLM-generated entry would be needed. Researched 2026-12-16.

## Recommendation

| Language | Primary source | Licence | Bundle size | Why |
|---|---|---|---|---|
| Simplified Chinese → English | **CC-CEDICT** | CC BY-SA 4.0 | ~4.0 MB gz (125,591 entries) | Small, one entry per line, pinyin with tone numbers, `CL:` measure words. The de facto standard. |
| Dutch → English | **English Wiktionary, Dutch entries, via wiktextract/kaikki.org** (filtered at build time) | CC BY-SA 4.0 + GFDL (dual) | 245 MB raw JSONL; must be filtered/trimmed before bundling | Only open source found with gender (de/het), plurals, diminutives and tagged verb conjugations. |
| Dutch → English (rejected) | FreeDict nld-eng 0.2 | GPL-2.0-or-later | 0.55 MB (22,747 headwords) | No gender, plural, or POS; stale (derived from Ergane); GPL is awkward for a data file. |

Both recommended sources are **CC BY-SA 4.0**, so one licensing approach covers both: ship the dictionary as a separate data file with attribution, and publish any modified/derived dictionary database under CC BY-SA 4.0. The app code's licence is unaffected (see Licences).

## Chinese: CC-CEDICT

- **Licence**: "Creative Commons Attribution-ShareAlike 4.0 International License"; commercial use allowed if you attribute and "share these changes under the same license" when modified. [MDBG CC-CEDICT page](https://www.mdbg.net/chinese/dictionary?page=cedict)
- **Size**: 125,591 entries (release 2026-12-15). `cedict_1_0_ts_utf-8_mdbg.txt.gz` is 3,991,418 bytes (HTTP Content-Length, checked 2026-12-16). Also a `.zip`. Updated continuously. [MDBG](https://www.mdbg.net/chinese/dictionary?page=cedict)
- **Entry shape** ([CC-CEDICT syntax](http://cc-cedict.org/wiki/syntax)):
  - `Traditional Simplified [pin1 yin1] /gloss; gloss/gloss/`: both scripts on each line; we key on the simplified column.
  - Pinyin: space-separated syllables, every syllable has a tone number, `5` = neutral tone; raw tones, no sandhi; ü written `u:` (e.g. `nu:3`); proper nouns capitalised (`Bei3 jing1`). We have to render tone marks (ǎ) ourselves.
  - Measure words: inside a gloss as `CL:座[zuo4],個|个[ge4]` (trad|simp[pinyin]), which can be parsed.
  - Variants: `/variant of X/` or `/also written X/` glosses.
- **Gaps** (where an LLM entry is needed): no part-of-speech field; no HSK level; no example sentences; `CL:` is present only where editors added it; one-line glosses can be terse; new or slang words and multi-word phrases are missing. No tone sandhi or word segmentation (segmentation is a separate concern).
- Supplement, not recommended as primary: Wiktionary Chinese via kaikki (308,751 words, 1.1 GB JSONL, dump 2026-10-01). Too big to bundle; same CC BY-SA licence. [kaikki Chinese](https://kaikki.org/dictionary/Chinese/index.html)

## Dutch: Wiktionary via wiktextract

- **Licence**: Wiktionary text is dual-licensed CC BY-SA 4.0 and GFDL 1.1+. Reusers must license adaptations under the same or a compatible licence and attribute (a conspicuous link back satisfies GFDL's transparent-copy rule). [Wiktionary:Copyrights](https://en.wiktionary.org/wiki/Wiktionary:Copyrights). Choose CC BY-SA 4.0. The wiktextract code is MIT. [wiktextract README](https://github.com/tatuylonen/wiktextract)
- **Size**: 138,944 distinct Dutch words (nouns: 85,512 senses), postprocessed JSONL 245.3 MB, from the enwiktionary dump of 2026-10-01. The kaikki postprocessed download is marked **DEPRECATED**; use the raw wiktextract data instead. [kaikki Dutch](https://kaikki.org/dictionary/Dutch/index.html)
- **Entry shape** (one JSON object per word/POS: `word`, `pos`, `senses[].glosses`, `forms[]{form,tags}`, `head_templates`, `sounds[]{ipa,tags}`) [wiktextract README](https://github.com/tatuylonen/wiktextract):
  - de/het: `huis` has head template `{{nl-noun|n|-zen|+}}`, expanded as `huis n (plural huizen, diminutive huisje n)`; gender `n` = het, `m`/`f` = de. [kaikki huis](https://kaikki.org/dictionary/Dutch/meaning/h/hu/huis.html)
  - Plural and diminutive in `forms` (`huizen` plural, `huisje` diminutive).
  - Conjugations: `lopen` forms are tagged, e.g. `liep` [first-person, past, singular], `gelopen` [participle, past], `loopt` [present, second-person, singular], `lopend` [participle, present]. [kaikki lopen](https://kaikki.org/dictionary/Dutch/meaning/l/lo/lopen.html)
  - IPA with NL/BE variants, plus audio file names.
- **Bundling**: filter at build time to word, pos, gender, plural, diminutive, principal verb parts, glosses and IPA; drop audio, translations and etymology. The filtered size wasn't measured; expect tens of MB uncompressed and much less compressed.
- **Gaps** (LLM entry needed): many transparent compounds are absent (Dutch writes compounds as one word), so the gender of a compound has to be derived from its head noun; separable-verb particles need handling; example sentences are sparse; gloss quality is uneven for rare words.

## Dutch: FreeDict nld-eng (rejected)

- Version 0.2, 22,747 headwords, GPL-2.0-or-later, source "Ergane (travlang.com)". Entries contain only `orth`, an optional `pron`, and translations: **no gender, plural, or POS**. Distributed as StarDict, a 552,580-byte `.tar.xz`. [TEI source](https://github.com/freedict/fd-dictionaries/blob/master/nld-eng/nld-eng.tei), [FreeDict downloads](https://freedict.org/downloads/)

## Licences: share-alike implications for a bundled app

- CC BY-SA 4.0 ShareAlike applies to **Adapted Material** (material "derived from or based upon the Licensed Material"). If we share it, it must carry CC BY-SA (same version or later) or a compatible licence. Section 4 (sui generis database rights): putting all or a substantial portion of the database into our own database makes that database Adapted Material. [CC BY-SA 4.0 legal code](https://creativecommons.org/licenses/by-sa/4.0/legalcode.en)
- Practical reading (not legal advice): the app code that *reads* the dictionary is not an adaptation of it, so it can stay under any licence. Keep the dictionary as a separate, identifiable data file (an SQLite file built from CEDICT + Wiktionary is fine), license that file CC BY-SA 4.0, show attribution and a licence link on an About/Licences screen, and make the build script public so the "changes" are shared.
- **LLM-generated entries in the same table**: a user's local cache isn't distributed, so it carries no obligation. If we ever ship LLM-augmented entries derived from CEDICT/Wiktionary glosses, treat them as Adapted Material (CC BY-SA). Store provenance per entry (`source: cedict|wiktionary|llm`) so the two stay separable.
- FreeDict's GPL on a data file is murkier (the GPL is written for software). Avoiding FreeDict removes the question. The GNU GPL FAQ couldn't be fetched (rate-limited), so this point isn't checked against the primary text.
