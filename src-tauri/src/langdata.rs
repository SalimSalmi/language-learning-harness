//! A Target language's data file: the dictionary, the tokeniser tables and the starter deck.
//! Built offline by `scripts/build_langdata.py` (schema in `langdata.sql`), opened read-only.
//! No LLM in this path.
use crate::settings::Language;
use jieba_rs::Jieba;
use rusqlite::Connection;
use serde::Serialize;
use std::cell::OnceCell;
use specta::Type;

/// A clickable token in a Target-language text.
#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    /// UTF-16 offsets into the text, so the frontend can `slice` it directly.
    pub start: u32,
    pub end: u32,
    /// Headwords to look up, best first. Empty when the dictionary has nothing for it.
    pub lemmas: Vec<String>,
}

/// Where a dictionary entry came from. (Not "Source", which GLOSSARY.md reserves for the review log.)
#[derive(Serialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Provenance {
    Cedict,
    Wiktionary,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: u32,
    /// zh: simplified headword; nl: lemma.
    pub headword: String,
    /// zh: pinyin with tone marks; nl: IPA.
    pub reading: Option<String>,
    pub pos: Option<String>,
    /// nl nouns: `de`, `het` or `de/het`.
    pub gender: Option<String>,
    pub glosses: Vec<String>,
    /// Labelled extras, e.g. `("traditional", "銀行")`, `("measure word", "个")`, `("plural", "huizen")`.
    pub extra: Vec<(String, String)>,
    pub provenance: Provenance,
}

pub struct LangData {
    conn: Connection,
    language: Language,
    /// zh: seeded with the CC-CEDICT headwords only, so `has_word` means "has an entry". Built on
    /// first use: seeding takes a moment, and importing the starter deck doesn't need it.
    jieba: OnceCell<Jieba>,
}

impl LangData {
    /// Opens a data file shipped next to the app, read-only.
    pub fn open(path: &std::path::Path, language: Language) -> rusqlite::Result<Self> {
        Self::from_conn(Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?, language)
    }

    pub fn from_conn(conn: Connection, language: Language) -> rusqlite::Result<Self> {
        Ok(LangData { conn, language, jieba: OnceCell::new() })
    }

    fn jieba(&self) -> rusqlite::Result<&Jieba> {
        if let Some(j) = self.jieba.get() {
            return Ok(j);
        }
        let mut jieba = Jieba::empty();
        let mut stmt = self.conn.prepare("SELECT headword, MAX(freq) FROM entry GROUP BY headword")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            jieba.add_word(&r.get::<_, String>(0)?, Some(r.get::<_, i64>(1)?.max(1) as usize), None);
        }
        Ok(self.jieba.get_or_init(|| jieba))
    }

    /// Every entry for a headword (a span's lemma), most frequent first.
    pub fn lookup(&self, headword: &str) -> rusqlite::Result<Vec<Entry>> {
        let mut stmt = self.conn.prepare_cached(&format!("{ENTRY_SELECT} WHERE headword = ?1 ORDER BY freq DESC, id"))?;
        stmt.query_map([headword], entry_row)?.collect()
    }

    /// The starter deck's entries, in deck order.
    pub fn starter_deck(&self) -> rusqlite::Result<Vec<Entry>> {
        let mut stmt = self.conn.prepare(&format!("{ENTRY_SELECT} JOIN deck d ON d.entry_id = entry.id ORDER BY d.rank"))?;
        stmt.query_map([], entry_row)?.collect()
    }

    pub fn tokenise(&self, text: &str) -> rusqlite::Result<Vec<Span>> {
        match self.language {
            Language::Zh => self.tokenise_zh(text),
            Language::Nl => self.tokenise_nl(text),
        }
    }

    /// jieba with HMM on. Every segment that holds a letter or digit becomes a span.
    fn tokenise_zh(&self, text: &str) -> rusqlite::Result<Vec<Span>> {
        let jieba = self.jieba()?;
        let mut pos = 0;
        let mut spans = Vec::new();
        for token in jieba.cut(text, true) {
            let len = token.word.encode_utf16().count();
            if token.word.chars().any(char::is_alphanumeric) {
                spans.push(Span { start: pos as u32, end: (pos + len) as u32, lemmas: lemmas_zh(jieba, token.word) });
            }
            pos += len;
        }
        Ok(spans)
    }


    /// Split on letters, look each form up in the form table, then link a finite verb with its
    /// clause-final particle (`Ik belde hem op` → `opbellen`), keeping the plain lemma after it.
    fn tokenise_nl(&self, text: &str) -> rusqlite::Result<Vec<Span>> {
        let tokens = dutch_tokens(text);
        let mut lemmas_of = self.conn.prepare_cached(
            "SELECT f.lemma FROM form f LEFT JOIN entry e ON e.headword = f.lemma
             WHERE f.form = ?1 GROUP BY f.lemma ORDER BY MAX(e.freq) DESC, f.lemma",
        )?;
        let mut spans = Vec::with_capacity(tokens.len());
        for t in &tokens {
            let lemmas = lemmas_of.query_map([t.text.to_lowercase()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            spans.push(Span { start: t.start as u32, end: t.end as u32, lemmas });
        }

        // ponytail: the particle must be the clause's last word; a clause-final infinitive or
        // participle after it ("… op te bellen") isn't handled yet.
        let mut separable = self.conn.prepare_cached("SELECT lemma FROM separable WHERE verb = ?1 AND particle = ?2")?;
        for particle_at in 0..tokens.len() {
            if tokens.get(particle_at + 1).is_some_and(|next| next.clause == tokens[particle_at].clause) {
                continue;
            }
            let particle = tokens[particle_at].text.to_lowercase();
            for verb_at in (0..particle_at).rev().take_while(|&v| tokens[v].clause == tokens[particle_at].clause) {
                let found: Vec<String> =
                    separable.query_map([tokens[verb_at].text.to_lowercase(), particle.clone()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                for lemma in found.into_iter().rev() {
                    for i in [verb_at, particle_at] {
                        spans[i].lemmas.retain(|l| *l != lemma);
                        spans[i].lemmas.insert(0, lemma.clone());
                    }
                }
            }
        }
        Ok(spans)
    }
}

/// The segment's own entry, or failing that its longest headword prefix, then its single characters.
fn lemmas_zh(jieba: &Jieba, word: &str) -> Vec<String> {
    let ends: Vec<usize> = word.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
    let mut lemmas: Vec<String> = ends.iter().rev().map(|&e| &word[..e]).find(|w| jieba.has_word(w)).map(String::from).into_iter().collect();
    for c in word.chars() {
        let c = c.to_string();
        if jieba.has_word(&c) && !lemmas.contains(&c) {
            lemmas.push(c);
        }
    }
    lemmas
}

const ENTRY_SELECT: &str = "SELECT entry.id, headword, reading, pos, gender, glosses, extra, provenance FROM entry";

fn entry_row(r: &rusqlite::Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: r.get(0)?,
        headword: r.get(1)?,
        reading: r.get(2)?,
        pos: r.get(3)?,
        gender: r.get(4)?,
        glosses: json(5, r.get(5)?)?,
        extra: json(6, r.get(6)?)?,
        provenance: match r.get_ref(7)?.as_str()? {
            "cedict" => Provenance::Cedict,
            "wiktionary" => Provenance::Wiktionary,
            other => return Err(rusqlite::Error::InvalidColumnType(7, other.into(), rusqlite::types::Type::Text)),
        },
    })
}

fn json<T: serde::de::DeserializeOwned>(col: usize, s: String) -> rusqlite::Result<T> {
    serde_json::from_str(&s).map_err(|e| rusqlite::Error::FromSqlConversionFailure(col, rusqlite::types::Type::Text, e.into()))
}

/// A run of letters in a Dutch text (a surface token, not a Word Item).
struct Token {
    start: usize,
    end: usize,
    text: String,
    clause: usize,
}

/// Conjunctions that start a new clause, for the separable-verb rule.
const CONJUNCTIONS: &[&str] = &[
    "en", "maar", "of", "want", "dus", "omdat", "dat", "als", "toen", "terwijl", "voordat", "nadat", "wanneer", "hoewel", "zodat",
];

/// Runs of letters (keeping an inner `'` or `-`, as in *auto's*), with UTF-16 offsets and a clause number.
fn dutch_tokens(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let (mut tokens, mut clause, mut pos, mut i) = (Vec::new(), 0, 0, 0);
    while i < chars.len() {
        if !chars[i].is_alphabetic() {
            if ".,;:!?".contains(chars[i]) {
                clause += 1;
            }
            pos += chars[i].len_utf16();
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < chars.len()
            && (chars[j].is_alphabetic() || ("'-".contains(chars[j]) && chars.get(j + 1).is_some_and(|c| c.is_alphabetic())))
        {
            j += 1;
        }
        let text: String = chars[i..j].iter().collect();
        if CONJUNCTIONS.contains(&text.to_lowercase().as_str()) {
            clause += 1;
        }
        let end = pos + text.encode_utf16().count();
        tokens.push(Token { start: pos, end, text, clause });
        (pos, i) = (end, j);
    }
    tokens
}

/// A tiny data file with the real schema. Entries are (headword, gloss); the starter deck holds
/// them all, in order.
#[cfg(test)]
pub(crate) fn fixture(language: Language, entries: &[(&str, &str)], forms: &[(&str, &str)], separable: &[(&str, &str, &str)]) -> LangData {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(include_str!("langdata.sql")).unwrap();
    let provenance = if language == Language::Zh { "cedict" } else { "wiktionary" };
    for (headword, gloss) in entries {
        conn.execute(
            "INSERT INTO entry (headword, glosses, extra, freq, provenance) VALUES (?1, json_array(?2), '[]', 1, ?3)",
            (headword, gloss, provenance),
        )
        .unwrap();
        conn.execute("INSERT INTO deck (entry_id) VALUES (last_insert_rowid())", []).unwrap();
    }
    for (form, lemma) in forms {
        conn.execute("INSERT INTO form VALUES (?1, ?2)", (form, lemma)).unwrap();
    }
    for (verb, particle, lemma) in separable {
        conn.execute("INSERT INTO separable VALUES (?1, ?2, ?3)", (verb, particle, lemma)).unwrap();
    }
    LangData::from_conn(conn, language).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slices(text: &str, spans: &[Span]) -> Vec<(String, Vec<String>)> {
        let units: Vec<u16> = text.encode_utf16().collect();
        spans.iter().map(|s| (String::from_utf16(&units[s.start as usize..s.end as usize]).unwrap(), s.lemmas.clone())).collect()
    }

    fn nl() -> LangData {
        fixture(
            Language::Nl,
            &[("ik", "I"), ("bellen", "to ring"), ("opbellen", "to phone"), ("hij", "he"), ("gisteren", "yesterday"), ("op", "on")],
            &[
                ("ik", "ik"), ("bellen", "bellen"), ("belde", "bellen"), ("opbellen", "opbellen"), ("opgebeld", "opbellen"),
                ("hem", "hij"), ("hij", "hij"), ("gisteren", "gisteren"), ("op", "op"), ("zondag", "zondag"),
            ],
            &[("belde", "op", "opbellen")],
        )
    }

    #[test]
    fn a_split_separable_verb_resolves_to_its_lemma_with_the_plain_lemma_too() {
        let text = "Ik belde hem gisteren op.";
        let spans = nl().tokenise(text).unwrap();
        assert_eq!(
            slices(text, &spans),
            vec![
                s("Ik", &["ik"]),
                s("belde", &["opbellen", "bellen"]),
                s("hem", &["hij"]),
                s("gisteren", &["gisteren"]),
                s("op", &["opbellen", "op"]),
            ]
        );
    }

    fn s(w: &str, l: &[&str]) -> (String, Vec<String>) {
        (w.to_string(), l.iter().map(|x| x.to_string()).collect())
    }

    #[test]
    fn a_preposition_that_isnt_clause_final_keeps_the_plain_verb() {
        let text = "Ik belde op zondag";
        assert_eq!(slices(text, &nl().tokenise(text).unwrap())[1], s("belde", &["bellen"]));
    }

    #[test]
    fn chinese_is_segmented_on_cedict_headwords_with_single_characters_offered_too() {
        let zh = fixture(
            Language::Zh,
            &[("我", "I"), ("在", "at"), ("银行", "bank"), ("银", "silver"), ("行", "row"), ("工作", "to work"), ("工", "work"), ("作", "to do"), ("小", "small")],
            &[],
            &[],
        );
        let text = "我在银行工作。";
        assert_eq!(
            slices(text, &zh.tokenise(text).unwrap()),
            vec![s("我", &["我"]), s("在", &["在"]), s("银行", &["银行", "银", "行"]), s("工作", &["工作", "工", "作"])]
        );
    }

    #[test]
    fn a_chinese_segment_with_no_entry_falls_back_to_its_longest_prefix() {
        // Neither 小明 nor 明 is a headword, so jieba's HMM keeps the run together.
        let zh = fixture(Language::Zh, &[("小", "small"), ("来", "to come")], &[], &[]);
        let text = "小明来";
        assert_eq!(slices(text, &zh.tokenise(text).unwrap()), vec![s("小明来", &["小", "来"])]);
    }

    #[test]
    fn lookup_returns_every_entry_for_a_headword_with_its_provenance() {
        let zh = fixture(Language::Zh, &[("行", "to walk"), ("行", "row"), ("银行", "bank")], &[], &[]);
        let entries = zh.lookup("行").unwrap();
        assert_eq!(entries.iter().map(|e| e.glosses.clone()).collect::<Vec<_>>(), vec![vec!["to walk"], vec!["row"]]);
        assert!(entries.iter().all(|e| e.headword == "行" && e.provenance == Provenance::Cedict));
        assert_eq!(nl().lookup("opbellen").unwrap()[0].provenance, Provenance::Wiktionary);
        assert!(zh.lookup("猫").unwrap().is_empty());
    }

    /// Against the files `scripts/build_langdata.py` builds: `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs the built data files"]
    fn the_built_data_files_tokenise_sample_sentences() {
        let data = |lang: &str, language| LangData::open(&std::path::Path::new("data").join(format!("{lang}.sqlite")), language).unwrap();
        let nl = data("nl", Language::Nl);
        let text = "Ik belde hem gisteren op.";
        let spans = slices(text, &nl.tokenise(text).unwrap());
        assert_eq!(spans[1].1[..2], ["opbellen", "bellen"]);
        assert_eq!(spans[4].1[0], "opbellen");
        assert_eq!(nl.lookup("huis").unwrap()[0].gender.as_deref(), Some("het"));

        let zh = data("zh", Language::Zh);
        let text = "我在银行工作。";
        let spans = slices(text, &zh.tokenise(text).unwrap());
        assert_eq!(spans.iter().map(|(w, _)| w.as_str()).collect::<Vec<_>>(), ["我", "在", "银行", "工作"]);
        assert!(spans.iter().all(|(w, l)| l[0] == *w), "{spans:?}");
        assert!(zh.lookup("银行").unwrap().iter().any(|e| e.reading.as_deref() == Some("yínháng")));
    }
}
