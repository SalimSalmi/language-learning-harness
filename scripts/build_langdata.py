# /// script
# requires-python = ">=3.9"
# dependencies = ["wordfreq[cjk]==3.1.1"]
# ///
"""Builds the language data files: src-tauri/data/{zh,nl}.sqlite, CC BY-SA 4.0.

Each holds the dictionary, the tokeniser tables and the starter deck (schema:
src-tauri/src/langdata.sql). Runs offline once the sources are cached; nothing
here calls an LLM. Not committed: run it yourself.

    uv run scripts/build_langdata.py          # build both (zh takes a few minutes)
    uv run scripts/build_langdata.py nl       # build one
    uv run scripts/build_langdata.py --test   # self-check

Sources: CC-CEDICT (MDBG), HSK 3.0 via ivankra/hsk30, English Wiktionary's Dutch
entries via kaikki.org (wiktextract), and wordfreq. Raw SUBTLEX and FreeDict are
never used.
"""

import csv
import gzip
import json
import re
import sqlite3
import sys
import urllib.request
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri" / "data"
CACHE = OUT / "cache"
SCHEMA = ROOT / "src-tauri" / "src" / "langdata.sql"

SOURCES = {
    "cedict.txt.gz": "https://www.mdbg.net/chinese/export/cedict/cedict_1_0_ts_utf-8_mdbg.txt.gz",
    "hsk30.csv": "https://raw.githubusercontent.com/ivankra/hsk30/master/hsk30.csv",
    "kaikki-nl.jsonl": "https://kaikki.org/dictionary/Dutch/kaikki.org-dictionary-Dutch.jsonl",
}

DECK_SIZE = 1000


def source(name):
    path = CACHE / name
    if not path.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        print(f"downloading {SOURCES[name]}")
        tmp = path.with_suffix(".part")
        urllib.request.urlretrieve(SOURCES[name], tmp)
        tmp.rename(path)
    return path


def freq(word, lang):
    """wordfreq's frequency as a jieba-style count, never 0."""
    from wordfreq import word_frequency

    return max(1, round(word_frequency(word, lang) * 1e8))


# --- Pinyin ---------------------------------------------------------------

MARKS = {"a": "āáǎà", "e": "ēéěè", "i": "īíǐì", "o": "ōóǒò", "u": "ūúǔù", "ü": "ǖǘǚǜ"}


def syllable(s):
    """`hao3` → `hǎo`, `nu:3` → `nǚ`, `ma5` → `ma`. Anything without a tone number is kept."""
    m = re.fullmatch(r"([A-Za-z:]+)([1-5])", s)
    if not m:
        return s
    body, tone = m.group(1).replace("u:", "ü").replace("U:", "Ü"), int(m.group(2))
    if tone == 5:
        return body
    low = body.lower()
    if "a" in low:
        i = low.index("a")
    elif "e" in low:
        i = low.index("e")
    elif "ou" in low:
        i = low.index("o")
    else:
        i = max((low.rfind(v) for v in "iouü"), default=-1)
        if i < 0:
            return body  # e.g. `m2`, `r5`
    mark = MARKS[low[i]][tone - 1]
    return body[:i] + (mark.upper() if body[i].isupper() else mark) + body[i + 1 :]


def pinyin(numbered):
    """`yin2 hang2` → `yínháng`, with an apostrophe before a, e, o (`Xi1 an1` → `Xī'ān`)."""
    out = ""
    for s in numbered.split():
        marked = syllable(s)
        if out and out[-1].isalpha() and marked[:1].lower() in "aeoāáǎàēéěèōóǒò":
            out += "'"
        out += marked
    return out


# --- Chinese ---------------------------------------------------------------

CEDICT_LINE = re.compile(r"^(\S+) (\S+) \[([^\]]*)\] /(.*)/$")
MEASURE = re.compile(r"(?:[^|\[,]+\|)?([^|\[,]+)\[([^\]]+)\]")


def cedict_entries():
    with gzip.open(source("cedict.txt.gz"), "rt", encoding="utf-8") as f:
        for line in f:
            m = CEDICT_LINE.match(line.strip())
            if not m:
                continue
            trad, simp, py, glosses = m.groups()
            extra, kept = [], []
            if trad != simp:
                extra.append(["traditional", trad])
            for g in glosses.split("/"):
                if g.startswith("CL:"):
                    extra += [["measure word", f"{w} {pinyin(p)}"] for w, p in MEASURE.findall(g[3:])]
                elif g:
                    kept.append(g)
            yield simp, py, pinyin(py), kept, extra


def build_zh(db):
    by_reading = {}
    for simp, numbered, marked, glosses, extra in cedict_entries():
        cur = db.execute(
            "INSERT INTO entry (headword, reading, glosses, extra, freq, provenance) VALUES (?, ?, ?, ?, ?, 'cedict')",
            (simp, marked, json.dumps(glosses, ensure_ascii=False), json.dumps(extra, ensure_ascii=False), freq(simp, "zh")),
        )
        # Case-sensitive: `ye3` is the adverb 也, `Ye3` the surname.
        by_reading.setdefault((simp, numbered), cur.lastrowid)

    # Starter deck: HSK 3.0 bands 1-2, by band then frequency. Each word is matched to the
    # CC-CEDICT entry with its reading; HSK phrases CC-CEDICT lacks are left out.
    words = []
    with open(source("hsk30.csv"), encoding="utf-8") as f:
        for row in csv.DictReader(f):
            if row["Level"] not in ("1", "2"):
                continue
            ref = MEASURE.match(row["CEDICT"].split("/")[0])
            entry = ref and by_reading.get((ref.group(1), ref.group(2)))
            if entry:
                words.append((int(row["Level"]), -freq(ref.group(1), "zh"), entry))
    deck(db, [e for *_, e in sorted(words)])


# --- Dutch -------------------------------------------------------------------

INFLECTION_GLOSS = re.compile(r"\b(?:indicative|subjunctive|imperative|participle) of (\w+)")
FORM_META = {"table-tags", "inflection-template", "class", "romanization"}
NOT_IN_DECK = {"name", "letter", "character", "symbol", "prefix", "suffix", "abbrev", "punct", "intj", "num"}


def gender(entry):
    for t in entry.get("head_templates", []):
        if t["name"] == "nl-noun":
            g = set(t["args"].get("1", ""))
            de, het = bool(g & set("mfc")), "n" in g
            return "de/het" if de and het else "de" if de else "het" if het else None
    return None


def first_form(forms, need, avoid=()):
    for f in forms:
        tags = set(f.get("tags", []))
        if set(need) <= tags and not tags & set(avoid):
            return f["form"]
    return None


def build_nl(db):
    forms, separable, lemmas, entries = set(), set(), set(), []
    with open(source("kaikki-nl.jsonl"), encoding="utf-8") as f:
        for line in f:
            e = json.loads(line)
            if e.get("lang_code") != "nl":
                continue
            word = e["word"]
            glosses = []
            for s in e.get("senses", []):
                # Inflections and alternative spellings point at their lemma instead of being one.
                if s.get("form_of") or s.get("alt_of"):
                    forms.update((word.lower(), lemma["word"]) for lemma in s.get("form_of", []) + s.get("alt_of", []))
                elif s.get("glosses") and (m := INFLECTION_GLOSS.search(s["glosses"][-1])):
                    forms.add((word.lower(), m.group(1)))  # an inflection kaikki didn't tag form_of
                elif s.get("glosses") and s["glosses"][-1] not in glosses:
                    glosses.append(s["glosses"][-1])
            if not glosses:
                continue

            fs = [f for f in e.get("forms", []) if not FORM_META & set(f.get("tags", []))]
            for f in fs:
                parts = f["form"].split()
                if len(parts) == 1:
                    forms.add((parts[0].lower(), word))
                elif len(parts) == 2 and "main-clause" in f.get("tags", []) and word.startswith(parts[1]):
                    separable.add((parts[0].lower(), parts[1].lower(), word))
            forms.add((word.lower(), word))
            lemmas.add(word)

            labelled = (
                [("plural", first_form(fs, ["plural"], ["diminutive"])), ("diminutive", first_form(fs, ["diminutive"], ["plural"]))]
                if e["pos"] == "noun"
                else [
                    ("present", first_form(fs, ["present", "singular", "third-person"], ["subjunctive", "subordinate-clause", "archaic"])),
                    ("past", first_form(fs, ["past", "singular", "third-person"], ["subjunctive", "subordinate-clause"])),
                    ("past participle", first_form(fs, ["participle", "past"])),
                ]
            )
            ipa = next((s["ipa"] for s in e.get("sounds", []) if s.get("ipa")), None)
            entries.append((
                word, ipa, e["pos"], gender(e), json.dumps(glosses[:10], ensure_ascii=False),
                json.dumps([[k, v] for k, v in labelled if v], ensure_ascii=False),
            ))

    # Only lemmas the dictionary has an entry for.
    forms = sorted(f for f in forms if f[1] in lemmas)
    db.executemany("INSERT INTO form VALUES (?, ?)", forms)

    # ponytail: a lemma ranks by its own surface frequency, so a homograph form can win
    # (`kan` → the noun "jug" before `kunnen`); a POS-aware frequency list would fix it.
    db.executemany(
        "INSERT INTO entry (headword, reading, pos, gender, glosses, extra, freq, provenance)"
        " VALUES (?, ?, ?, ?, ?, ?, ?, 'wiktionary')",
        [(*e, freq(e[0], "nl")) for e in entries],
    )
    db.executemany("INSERT INTO separable VALUES (?, ?, ?)", sorted(s for s in separable if s[2] in lemmas))

    # Starter deck: the most frequent lemmas, reached through the forms wordfreq ranks.
    from wordfreq import top_n_list

    picked, seen = [], set()
    for w in top_n_list("nl", 20000):
        row = db.execute(
            "SELECT e.id, e.headword FROM form f JOIN entry e ON e.headword = f.lemma"
            f" WHERE f.form = ? AND e.pos NOT IN ({','.join('?' * len(NOT_IN_DECK))})"
            " ORDER BY e.freq DESC, e.id LIMIT 1",
            (w, *sorted(NOT_IN_DECK)),
        ).fetchone()
        if row and row[1] not in seen:
            seen.add(row[1])
            picked.append(row[0])
            if len(picked) == DECK_SIZE:
                break
    deck(db, picked)


# --- Output ------------------------------------------------------------------


def deck(db, entry_ids):
    db.executemany("INSERT INTO deck (rank, entry_id) VALUES (?, ?)", enumerate(entry_ids, 1))


def build(lang, fill):
    OUT.mkdir(parents=True, exist_ok=True)
    tmp = OUT / f"{lang}.sqlite.part"
    tmp.unlink(missing_ok=True)
    db = sqlite3.connect(tmp)
    db.executescript(SCHEMA.read_text())
    db.executemany(
        "INSERT INTO meta VALUES (?, ?)",
        [("language", lang), ("licence", "CC BY-SA 4.0"), ("built", date.today().isoformat())],
    )
    fill(db)
    db.commit()
    counts = {t: db.execute(f"SELECT count(*) FROM {t}").fetchone()[0] for t in ("entry", "form", "separable", "deck")}
    db.execute("VACUUM")
    db.close()
    tmp.rename(OUT / f"{lang}.sqlite")
    print(lang, counts)


def test():
    assert pinyin("yin2 hang2") == "yínháng"
    assert pinyin("nu:3 er2") == "nǚ'ér"
    assert pinyin("Xi1 an1") == "Xī'ān"
    assert pinyin("ma1 ma5") == "māma"
    assert pinyin("gou3") == "gǒu" and pinyin("xue2") == "xué" and pinyin("dui4") == "duì" and pinyin("liu2") == "liú"
    assert pinyin("r5") == "r"
    assert MEASURE.findall("座[zuo4],個|个[ge4]") == [("座", "zuo4"), ("个", "ge4")]
    assert pinyin("lu:4") == "lǜ"
    assert INFLECTION_GLOSS.search("second-person (u) singular present indicative of hebben; have").group(1) == "hebben"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        for lang in sys.argv[1:] or ["zh", "nl"]:
            build(lang, {"zh": build_zh, "nl": build_nl}[lang])
