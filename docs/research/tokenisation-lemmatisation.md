# Tokenisation and lemmatisation

Research for [#4](https://github.com/SalimSalmi/language-learning-harness/issues/4). Question: how do we turn a Chinese or Dutch message into clickable words that map to dictionary entries and cards, in Rust, as simply and reliably as possible?

## Answer

| Language | v1 approach | New dependency | Data |
|---|---|---|---|
| Chinese | `jieba-rs` segmentation, with CC-CEDICT headwords loaded into its dictionary so segments line up with dictionary entries. Fall back to longest-prefix lookup when a segment has no entry. | `jieba-rs` (MIT) | CC-CEDICT (CC BY-SA 4.0) |
| Dutch | Split on letters (stdlib). Look up each surface form in a form-to-lemma table built from Wiktionary (via kaikki.org). Separable verbs: a rule over the clause (see below). | none | Wiktionary/kaikki (CC BY-SA 4.0 + GFDL) |

No LLM in the tokenisation path. It would cost a round trip on every message, give different results each run, and not work offline. The tutor can still explain a word the deterministic path got wrong.

## Chinese

### jieba-rs

- A Rust port of jieba. MIT licence. It embeds a default dictionary (cargo feature `default-dict`, on by default). Optional features are `tfidf` and `textrank`. Current version is 0.12.x. [GitHub README](https://github.com/messense/jieba-rs)
- API (0.12.1): `Jieba::new()`, `empty()`, `with_dict(BufRead)`, `load_dict(BufRead)` (merges entries), `add_word(word, freq, tag)`, `has_word`, `cut(sentence, hmm)`, `cut_all`, `cut_for_search`, `tokenize(sentence, mode, hmm)`, `tag(sentence, hmm)` (POS), `suggest_freq`. [docs.rs `Jieba`](https://docs.rs/jieba-rs/latest/jieba_rs/struct.Jieba.html)
- `tokenize` returns `Token { word, start, end, byte_start, byte_end }`. `start`/`end` are Unicode character offsets and `byte_*` are byte offsets, so the UI can wrap clickable spans directly. [docs.rs `Token`](https://docs.rs/jieba-rs/latest/jieba_rs/struct.Token.html)

### Accuracy

Default models, F-score, from the pkuseg authors' cross-domain comparison. [pkuseg README](https://github.com/lancopku/pkuseg-python), [paper](https://arxiv.org/abs/1906.11455)

| Tool | MSRA | CTB8 | PKU | Weibo | Avg |
|---|---|---|---|---|---|
| jieba | 81.45 | 79.58 | 81.83 | 83.56 | 81.61 |
| THULAC | 85.55 | 87.84 | 92.29 | 86.65 | 88.08 |
| pkuseg | 87.29 | 91.77 | 92.68 | 93.43 | 91.29 |

These scores are measured against each treebank's own segmentation standard. A lot of jieba's gap comes from disagreeing about granularity, for example whether 中华人民共和国 is one word or several. For click-to-look-up, granularity barely matters as long as each segment is something the dictionary contains. That is why we load CC-CEDICT into jieba. pkuseg and THULAC are Python/C++ and have no maintained Rust port, so they would add a sidecar for a small gain.

### Dictionary alignment

- CC-CEDICT: about 125.6k entries, Traditional + Simplified + pinyin + English, licensed CC BY-SA 4.0, updated regularly. [MDBG CC-CEDICT page](https://www.mdbg.net/chinese/dictionary?page=cc-cedict)
- At startup, `add_word` (or `load_dict`) each CC-CEDICT Simplified headword. jieba then prefers segments that have dictionary entries. Keep HMM on (`hmm = true`) so out-of-vocabulary names still group sensibly.
- Lookup on click: try an exact entry for the segment. If there is none, take the longest CC-CEDICT prefix starting at the clicked character. Also always offer the single-character entries, since learners often want to know what each character means.
- Card key = Simplified headword + pinyin. CC-CEDICT has separate entries for different readings, such as 行 xíng / háng.

## Dutch

### Inflections: a form-to-lemma table

- Rust has no maintained Dutch lemmatiser. `spellbook` (Hunspell-compatible, pure Rust) only offers `check` and `suggest`, with no stem or morphological analysis API. [spellbook README](https://docs.rs/crate/spellbook/latest/source/README.md) `rust_lemmatizer` is just a CSV lookup wrapper. [docs.rs](https://docs.rs/crate/rust_lemmatizer/latest) The common lemma lists in michmech/lemmatization-lists do not include Dutch. [repo](https://github.com/michmech/lemmatization-lists)
- Wiktionary via wiktextract/kaikki.org has 138,944 distinct Dutch words (nouns 85.5k senses, verbs 65.1k senses) as JSONL. It was extracted 2026-10-30 from the enwiktionary dump of 2026-10-01. [kaikki Dutch](https://kaikki.org/dictionary/Dutch/index.html) Inflected forms carry `form_of` plus grammatical tags pointing to the lemma, for example *stuw* → *stuwen*. [wiktextract](https://github.com/tatuylonen/wiktextract) The same data also serves as the English-gloss dictionary.
- Licence: Wiktionary text is CC BY-SA 4.0 + GFDL. [Wiktionary:Copyrights](https://en.wiktionary.org/wiki/Wiktionary:Copyrights)
- Plan: at build time, turn the JSONL into a `form → [lemma]` table that ships with the app (one SQLite table or a compact map). At runtime, tokenise on runs of `char::is_alphabetic` (keeping internal `'` and `-`, as in *auto's*), lowercase, and look up. When there are several lemmas (*ben* → *zijn*, or the noun *ben*), show all of them in the popup and let the Learner choose which one to card.

### Separable verbs

- Wiktionary lists the split forms explicitly. *opbellen* has *bel op*, *belt op*, *bellen op*, *belde op*, plus the joined forms *opbellend* and *opgebeld*. The template marks the verb as separable with `sep=op`. [kaikki opbellen](https://kaikki.org/dictionary/Dutch/meaning/o/op/opbellen.html)
- Joined forms (*opbellen*, *opgebeld*, the subordinate-clause *… dat ik hem opbelde*) are ordinary rows in the form table. Nothing extra is needed.
- Split forms (*Ik belde hem gisteren op.*): from the two-word forms, build a `(finite verb form, particle) → lemma` index, for example `(belde, op) → opbellen`. Within one clause (bounded by `. , ; : ! ?` or a conjunction), if a finite verb token has such an entry and the particle appears **clause-finally** (last token, or followed only by a clause-final infinitive/participle), link the two tokens and offer the separable lemma first.
- Known limit: a particle that is also a preposition and is *not* clause-final (*Ik belde op zondag*) correctly stays *bellen*. A clause-final preposition that is not a particle (rare in practice) gets a false positive. Mitigation: the popup always shows the plain lemma too.
- UD Dutch annotates these as `compound:prt` (*groeide uit*), which confirms the particle relation is syntactic rather than morphological. A parser would be the "correct" route, but none exists in Rust. [UD Dutch](https://universaldependencies.org/nl/index.html), [UD compound:prt](https://universaldependencies.org/u/dep/compound-prt.html)

## Rejected or deferred

- **LLM tokenisation/lemmatisation** (ask the model for `[{surface, lemma}]` JSON): it handles separable verbs and ambiguity best, but it costs latency and money on every message, is non-deterministic, and is unavailable offline or without a key. Revisit if the separable-verb heuristic turns out to be noisy in practice.
- **pkuseg / THULAC / spaCy / Stanza** sidecars: they need Python or C++ runtimes inside a Tauri bundle. Too much weight for the accuracy gain on a click-to-look-up use case.
- **HanLP / jieba POS tagging**: not needed for v1. `Jieba::tag` exists if we ever want it.
