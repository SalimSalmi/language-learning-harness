# Starter deck sources

Research for [#2](https://github.com/SalimSalmi/language-learning-harness/issues/2): which top-1000 word lists exist for Simplified Chinese and Dutch, their licences, formats and fields, and which to bundle in the desktop app. Checked 2026-12-16 against primary sources. Not legal advice.

## Recommendation

**Simplified Chinese:** use the official **HSK 3.0** list as the word set, through `ivankra/hsk30` (simplified, pinyin, POS, level). Add English glosses from **CC-CEDICT**. Take levels 1-2 (~1,270 words) or sort by `wordfreq` zh and cut at 1,000. The bundled deck file is then **CC BY-SA 4.0**, because of CC-CEDICT and wordfreq.

**Dutch:** rank words with **`wordfreq` nl** (CC BY-SA 4.0, and it already includes SUBTLEX-NL with permission). Take English glosses, POS and noun gender (which gives de/het) from **English Wiktionary** through the kaikki.org/wiktextract extract (CC BY-SA 4.0). The bundled deck file is **CC BY-SA 4.0**. Do **not** bundle raw SUBTLEX-NL, because it is CC BY-NC-SA 4.0.

**What it means in practice:** build each deck offline once, with a build script, into a data file shipped with the app (JSON or SQLite seed). Ship that file with an attribution and licence notice. Keep it a separate file from the app code. Share-alike then applies to the deck data and not to the Rust/TS code. This is the usual reading of CC BY-SA for separate data files, but it has not been checked by a lawyer. None of the sources gives the full deck by itself. Every option needs a join step: word list → dictionary.

## Sources compared

| Source | Lang | Licence | Format | Fields | Bundle? |
|---|---|---|---|---|---|
| SUBTLEX-CH (Cai & Brysbaert 2010) | zh | **None stated** on the download page; it only asks you to cite it [1] | zipped UTF-8 text | word, frequency, frequency per POS, dominant POS, pinyin, "most frequent English translations" [1] | No, the licence is unclear. Its data reaches us through wordfreq instead |
| SUBTLEX-NL (Keuleers, Brysbaert & New 2010) | nl | **CC BY-NC-SA 4.0** (license.txt on OSF) [2] | `.xlsx` (all strings 38 MB; strings seen in at least 2 films 13 MB) [2] | word, frequency, POS, Zipf [2]. No gloss, no article | No: NonCommercial and xlsx |
| `wordfreq` (rspeer) | zh, nl | code Apache-2.0, **data CC BY-SA 4.0** [3] | msgpack.gz (`small_/large_{zh,nl}`) [3] | word → frequency (Zipf) only | **Yes, for ranking.** Includes SUBTLEX-CH/NL with Brysbaert's permission "for any purpose", provided SUBTLEX is credited [3] |
| HermitDave FrequencyWords (OpenSubtitles 2018) | zh_cn, nl | code MIT, **content CC BY-SA 4.0** [4] | `word count` text, 50k/full [4] | word, count | Fallback for ranking (one source only, subtitles; a bit noisier) |
| HSK 3.0 standard (MoE GF0025-2021) via `ivankra/hsk30` | zh | repo MIT. The original is a PRC government work and its public-domain status is "ambiguous" [5] | CSV | simplified, traditional, pinyin with tone marks, POS, level, CEDICT cross-ref [5]. No gloss | **Yes, for the word set** |
| `drkameleon/complete-hsk-vocabulary` | zh | says **MIT**, but its meanings come from CC-CEDICT (CC BY-SA), so MIT cannot cover them [6] | JSON | simplified, level, frequency rank, POS, traditional, pinyin, meanings, classifiers [6] | Convenient, but treat as CC BY-SA. Better to rebuild from ivankra + CC-CEDICT |
| CC-CEDICT | zh | **CC BY-SA 4.0**, commercial use allowed [7] | gz/zip UTF-8 text, 125k entries [7] | `繁體 简体 [pin1 yin1] /gloss; gloss/sense/` [8] | **Yes, for zh glosses and pinyin** |
| English Wiktionary (kaikki.org wiktextract) | nl | **CC BY-SA 4.0 + GFDL** (Wiktionary's dual licence) [9] | JSONL (Dutch dictionary ~245 MB) [10] | POS, English glosses, tags including noun gender (gives de/het), forms [10] | **Yes, for nl glosses, POS and article** |

## Notes

- **Top-1000 for Chinese:** HSK 3.0 levels 1/2/3 have 500/772/973 words. Levels 1+2 come to about 1,270 words, close enough to 1,000. HSK is curated for learners, so it suits a starter deck better than a raw subtitle ranking, which is full of particles and names.
- **Chinese segmentation:** wordfreq's zh list is "Oversimplified Chinese" (Traditional characters converted to Simplified) and is built with the jieba segmenter. Its ranks are fine for ordering. They are not a clean source of words [3].
- **Dutch filtering:** a raw frequency top-1000 includes names, interjections and inflected forms ("ik, je, het..."). The build script should lemmatise or drop words with no Wiktionary lemma entry, and should keep the gender tag only for nouns.
- **SUBTLEX-CH has the richest fields** (pinyin, POS and English translation in one file), but it has no licence. Bundling it would mean asking the authors, as wordfreq did.
- **wordfreq is in sunset mode:** the data is a snapshot to about 2021 and will not be updated [3]. That does not matter for a one-time deck build.

## Sources

1. Ghent University, SUBTLEX-CH page: https://www.ugent.be/pp/experimentele-psychologie/en/research/documents/subtlexch
2. OSF project "SUBTLEX-NL word frequencies" (node 3d8cx), `license.txt` and wiki: https://osf.io/3d8cx/ (read through api.osf.io)
3. wordfreq README (licence, sources table, SUBTLEX permission, sunset note): https://github.com/rspeer/wordfreq
4. FrequencyWords README and `content/2018/{nl,zh_cn}`: https://github.com/hermitdave/FrequencyWords
5. ivankra/hsk30: https://github.com/ivankra/hsk30
6. drkameleon/complete-hsk-vocabulary README: https://github.com/drkameleon/complete-hsk-vocabulary
7. MDBG CC-CEDICT download page: https://www.mdbg.net/chinese/dictionary?page=cc-cedict
8. CC-CEDICT wiki, syntax: https://cc-cedict.org/wiki/syntax
9. Wiktionary:Copyrights: https://en.wiktionary.org/wiki/Wiktionary:Copyrights
10. kaikki.org Dutch (from English Wiktionary): https://kaikki.org/dictionary/Dutch/
