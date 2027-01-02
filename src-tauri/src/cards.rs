//! Items, their Cards, the append-only review log and the FSRS cache over it (ADR 0002).

use crate::error::{Error, Result};
use crate::langdata::{Entry, LangData};
use crate::settings::Language;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Word,
    Sentence,
    Correction,
}

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Starter,
    Dictionary,
    Tutor,
    Evaluator,
}

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Recognition,
    Production,
}

// The DB stores these enums as their lowercase serde names.
pub(crate) fn to_sql<T: Serialize>(v: T) -> String {
    serde_json::to_value(v).unwrap().as_str().unwrap().to_string()
}

pub(crate) fn from_sql<T: serde::de::DeserializeOwned>(col: usize, s: String) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(s))
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(col, rusqlite::types::Type::Text, e.into()))
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub language: Language,
    pub kind: Kind,
    pub origin: Origin,
    /// Word: hanzi or lemma. Sentence and Correction: the target text.
    pub text: String,
    /// Word, zh: pinyin with tone marks.
    pub reading: Option<String>,
    /// Word, nl: `de` or `het`.
    pub gender: Option<String>,
    /// Word: the English gloss. Sentence and Correction: the English translation.
    pub gloss: String,
    /// Correction: the Learner's original attempt.
    pub original: Option<String>,
    pub note: String,
    pub suspended: bool,
}

const ITEM_COLUMNS: &str = "i.id, i.language, i.kind, i.origin, i.text, i.reading, i.gender, i.gloss, i.original, i.note, i.suspended";

fn item_row(r: &rusqlite::Row) -> rusqlite::Result<Item> {
    item_row_at(r, 0)
}

/// An Item from `ITEM_COLUMNS`, starting at column `at`.
fn item_row_at(r: &rusqlite::Row, at: usize) -> rusqlite::Result<Item> {
    Ok(Item {
        id: r.get(at)?,
        language: Language::from_code(&r.get::<_, String>(at + 1)?),
        kind: from_sql(at + 2, r.get(at + 2)?)?,
        origin: from_sql(at + 3, r.get(at + 3)?)?,
        text: r.get(at + 4)?,
        reading: r.get(at + 5)?,
        gender: r.get(at + 6)?,
        gloss: r.get(at + 7)?,
        original: r.get(at + 8)?,
        note: r.get(at + 9)?,
        suspended: r.get(at + 10)?,
    })
}

pub(crate) fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// The Items of a language that haven't been deleted: starter Words in deck order, then the rest
/// oldest first.
pub fn list_items(conn: &Connection, language: Language) -> Result<Vec<Item>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {ITEM_COLUMNS} FROM item i WHERE i.language = ?1 AND i.deleted_at IS NULL ORDER BY i.deck_rank IS NULL, i.deck_rank, i.id"
    ))?;
    Ok(stmt.query_map([language.code()], item_row)?.collect::<rusqlite::Result<_>>()?)
}

pub fn get_item(conn: &Connection, id: &str) -> Result<Item> {
    Ok(conn.query_row(&format!("SELECT {ITEM_COLUMNS} FROM item i WHERE i.id = ?1"), [id], item_row)?)
}

/// The fields the Learner can edit on Item detail. `reading` and `gender` only apply to Words.
#[derive(Deserialize, Type, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ItemEdit {
    pub text: String,
    pub reading: Option<String>,
    pub gender: Option<String>,
    pub gloss: String,
    pub note: String,
}

/// The dedupe key: a Word's trimmed headword, or a Sentence's text lowercased, with its whitespace
/// collapsed and its final punctuation dropped.
pub(crate) fn norm(kind: Kind, text: &str) -> String {
    match kind {
        Kind::Word => text.trim().to_string(),
        _ => text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .trim_end_matches(|c: char| ".!?。！？".contains(c) || c.is_whitespace())
            .to_lowercase(),
    }
}

/// A Word keeps its dedupe key, its dictionary headword, whatever the Learner edits its text to; a
/// Sentence's key follows its edited text.
pub fn update_item(conn: &Connection, id: &str, e: &ItemEdit) -> Result<()> {
    let kind = get_item(conn, id)?.kind;
    let non_blank = |s: &Option<String>| s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let key = (kind != Kind::Word).then(|| norm(kind, &e.text));
    let res = conn.execute(
        "UPDATE item SET text = ?2, reading = ?3, gender = ?4, gloss = ?5, note = ?6, norm = coalesce(?7, norm) WHERE id = ?1",
        params![id, e.text.trim(), non_blank(&e.reading), non_blank(&e.gender), e.gloss.trim(), e.note, key],
    );
    match res {
        Err(rusqlite::Error::SqliteFailure(f, _)) if f.code == rusqlite::ErrorCode::ConstraintViolation => {
            Err(Error::Invalid(format!("there's already an Item for “{}”", e.text.trim())))
        }
        r => Ok(r.map(|_| ())?),
    }
}

/// Suspended Items' Cards never come due; resuming them makes them due again at once if overdue.
pub fn set_suspended(conn: &Connection, id: &str, suspended: bool) -> Result<()> {
    conn.execute("UPDATE item SET suspended = ?2 WHERE id = ?1", params![id, suspended])?;
    Ok(())
}

/// A soft delete: the Item and its Cards leave Review and the Cards list; the log is kept.
pub fn delete_item(conn: &Connection, id: &str, at: &str) -> Result<()> {
    conn.execute("UPDATE item SET deleted_at = ?2 WHERE id = ?1", params![id, at])?;
    Ok(())
}

/// The Item of `kind` with dedupe key `key`, deleted or not.
pub(crate) fn find_item(conn: &Connection, language: Language, kind: Kind, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT id FROM item WHERE language = ?1 AND kind = ?2 AND norm = ?3", params![language.code(), to_sql(kind), key], |r| r.get(0))
        .optional()?)
}

fn restore(conn: &Connection, id: String) -> Result<String> {
    conn.execute("UPDATE item SET deleted_at = NULL WHERE id = ?1", [&id])?;
    Ok(id)
}

/// Add to cards from the dictionary (or an accepted Proposal): returns the existing Word for `headword`
/// if there is one (restoring it if deleted), otherwise adds it from its most frequent dictionary entry.
pub fn add_word(conn: &Connection, data: &LangData, language: Language, headword: &str, origin: Origin) -> Result<String> {
    let key = norm(Kind::Word, headword);
    match (find_item(conn, language, Kind::Word, &key)?, data.lookup(&key)?.into_iter().next()) {
        (Some(id), _) => restore(conn, id),
        (None, Some(e)) => add_word_from_entry(conn, language, &e, origin, None),
        (None, None) => Err(Error::Invalid(format!("“{headword}” isn't in the dictionary"))),
    }
}

/// Adds a Sentence, or a Correction when the Learner's `original` attempt is given, or returns the
/// existing one with the same normalised text.
pub fn add_sentence(conn: &Connection, language: Language, text: &str, english: &str, original: Option<&str>, origin: Origin) -> Result<String> {
    let kind = if original.is_some() { Kind::Correction } else { Kind::Sentence };
    let key = norm(kind, text);
    if let Some(id) = find_item(conn, language, kind, &key)? {
        return restore(conn, id);
    }
    let id = new_id();
    conn.execute(
        "INSERT INTO item (id, language, kind, origin, text, gloss, original, norm) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, language.code(), to_sql(kind), to_sql(origin), text.trim(), english.trim(), original, key],
    )?;
    add_cards(conn, &id, kind)?;
    Ok(id)
}

/// A Word's card-facing fields, copied from its dictionary entry.
fn word_from_entry(e: &Entry, language: Language) -> (Option<String>, Option<String>, String) {
    let reading = if language == Language::Zh { e.reading.clone() } else { None };
    (reading, e.gender.clone(), e.glosses.iter().take(3).cloned().collect::<Vec<_>>().join("; "))
}

/// Adds a Word for a dictionary entry. A headword the language already has a Word for is skipped
/// (the deck can list one headword twice).
fn add_word_from_entry(conn: &Connection, language: Language, e: &Entry, origin: Origin, deck_rank: Option<u32>) -> Result<String> {
    let key = norm(Kind::Word, &e.headword);
    if let Some(id) = find_item(conn, language, Kind::Word, &key)? {
        return Ok(id);
    }
    let (reading, gender, gloss) = word_from_entry(e, language);
    let id = new_id();
    conn.execute(
        "INSERT INTO item (id, language, kind, origin, text, reading, gender, gloss, entry_id, norm, deck_rank)
         VALUES (?1, ?2, 'word', ?3, ?4, ?5, ?6, ?7, ?8, ?4, ?9)",
        params![id, language.code(), to_sql(origin), key, reading, gender, gloss, e.id, deck_rank],
    )?;
    add_cards(conn, &id, Kind::Word)?;
    Ok(id)
}

/// Words and Sentences get a Recognition and a Production card; a Correction only a Production card.
fn add_cards(conn: &Connection, item_id: &str, kind: Kind) -> Result<()> {
    let directions: &[Direction] =
        if kind == Kind::Correction { &[Direction::Production] } else { &[Direction::Recognition, Direction::Production] };
    for &d in directions {
        conn.execute("INSERT INTO card (id, item_id, direction) VALUES (?1, ?2, ?3)", params![new_id(), item_id, to_sql(d)])?;
    }
    Ok(())
}

/// The Starter deck entries not drawn yet, in deck order, with their deck rank. A headword that has
/// a Word already, deleted or not and whatever its Origin, counts as drawn: deleting a Word never
/// brings it back.
// ponytail: reads the whole deck on every call (a few thousand rows); cache it in LangData if Review feels slow.
fn undrawn(conn: &Connection, data: &LangData, language: Language) -> Result<Vec<(u32, Entry)>> {
    let mut words: std::collections::HashSet<String> = conn
        .prepare("SELECT norm FROM item WHERE language = ?1 AND kind = 'word'")?
        .query_map([language.code()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // `insert` also skips a headword the deck lists twice.
    Ok(data
        .starter_deck()?
        .into_iter()
        .enumerate()
        .filter(|(_, e)| words.insert(norm(Kind::Word, &e.headword)))
        .map(|(i, e)| (i as u32 + 1, e))
        .collect())
}

/// Before the Starter deck was drawn lazily, it was imported whole (`starter_to_prune` marks those
/// languages). Once per language, this drops the imported Words the Learner never touched: no log
/// rows, not suspended or deleted, no Learner note, and still as their dictionary entry has them.
/// They come back as draws in deck order; the rest stay.
pub fn prune_starter(conn: &Connection, data: &LangData, language: Language) -> Result<()> {
    let lang = language.code();
    let to_prune: bool = conn.query_row("SELECT starter_to_prune FROM language_settings WHERE language = ?1", [lang], |r| r.get(0))?;
    if !to_prune {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    // The ids of the untouched ones, None for the rest.
    let untouched: Vec<Option<String>> = tx
        .prepare(
            "SELECT id, text, reading, gender, gloss, entry_id FROM item i
             WHERE language = ?1 AND origin = 'starter' AND deleted_at IS NULL AND NOT suspended AND note = ''
               AND NOT EXISTS (SELECT 1 FROM card c JOIN review_log r ON r.card_id = c.id WHERE c.item_id = i.id)",
        )?
        .query_map([lang], |r| {
            let text: String = r.get(1)?;
            let fields = (r.get(2)?, r.get(3)?, r.get(4)?);
            let entry_id: Option<u32> = r.get(5)?;
            let entry = data.lookup(&text)?.into_iter().find(|e| Some(e.id) == entry_id);
            let as_imported = entry.is_some_and(|e| e.headword == text && word_from_entry(&e, language) == fields);
            Ok(if as_imported { Some(r.get(0)?) } else { None })
        })?
        .collect::<rusqlite::Result<_>>()?;
    // A hard delete, not a tombstone: a deleted Word would never be drawn again. Their Cards have no
    // log, so nothing else (card_state, review_ahead) points at them.
    for id in untouched.into_iter().flatten() {
        tx.execute("DELETE FROM card WHERE item_id = ?1", [&id])?;
        tx.execute("DELETE FROM item WHERE id = ?1", [&id])?;
    }
    tx.execute("UPDATE language_settings SET starter_to_prune = 0 WHERE language = ?1", [lang])?;
    tx.commit()?;
    Ok(())
}

/// The Study day number of a `reviewed_at` column or parameter, as SQL: days since 1970-01-01 in
/// local time, where each day ends at 4 am. `reviewed_at` holds local time, so its first 19
/// characters are the local wall clock.
pub(crate) fn study_day(col: &str) -> String {
    format!("CAST(julianday(substr({col}, 1, 19), '-4 hours') - {EPOCH_JULIAN_DAY} AS INTEGER)")
}

/// 1970-01-01 as a Julian day: Study day 0.
const EPOCH_JULIAN_DAY: f64 = 2440587.5;

/// A Study day number's date, `YYYY-MM-DD`.
pub(crate) fn study_day_date(conn: &Connection, day: i64) -> Result<String> {
    Ok(conn.query_row("SELECT date(?1 + ?2)", params![day, EPOCH_JULIAN_DAY], |r| r.get(0))?)
}

/// Now, as a `reviewed_at`: local time with its UTC offset, e.g. `2026-12-28T09:15:00+01:00`.
pub fn now(conn: &Connection) -> Result<String> {
    let (local, offset): (String, i64) = conn.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'),
                CAST(round((julianday('now', 'localtime') - julianday('now')) * 1440) AS INTEGER)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let sign = if offset < 0 { '-' } else { '+' };
    Ok(format!("{local}{sign}{:02}:{:02}", offset.abs() / 60, offset.abs() % 60))
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCard {
    pub card_id: String,
    pub direction: Direction,
    pub item: Item,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    /// The next Card to review, or `None` when there's nothing left today.
    pub card: Option<ReviewCard>,
    /// Card ratings so far this Study day, against the Daily goal.
    pub reviewed_today: u32,
    pub daily_goal: u32,
    /// What's left today, including `card`.
    pub due: u32,
    pub new: u32,
    /// New Cards past today's New card limit, which `add_extras` can let in.
    pub more_new: u32,
    /// Cards not due yet that `add_extras` can bring forward.
    pub more_ahead: u32,
}

/// The SQL pieces of today's queue. Parameters: ?1 language, ?2 today's Study day number.
struct QueueSql {
    /// Every Card that could be reviewed today: not suspended or deleted, and not held back
    /// because its sibling was rated today.
    from: String,
    /// The Card's latest rating today was Again, so it comes back today.
    again: String,
    /// In today's queue: new, due, rated Again today, or brought forward for today and not yet reviewed.
    in_queue: String,
    /// Not due and not reviewed today: what can be brought forward.
    ahead: String,
}

fn queue_sql() -> QueueSql {
    let rated_today = format!("r.source = 'review' AND {} = ?2", study_day("r.reviewed_at"));
    let reviewed = format!("EXISTS (SELECT 1 FROM review_log r WHERE r.card_id = c.id AND {rated_today})");
    let from = format!(
        "FROM card c JOIN item i ON i.id = c.item_id LEFT JOIN card_state s ON s.card_id = c.id
         WHERE i.language = ?1 AND NOT i.suspended AND i.deleted_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM card sib JOIN review_log r ON r.card_id = sib.id
                           WHERE sib.item_id = c.item_id AND sib.id <> c.id AND {rated_today})"
    );
    let again = format!("coalesce((SELECT r.rating FROM review_log r WHERE r.card_id = c.id AND {rated_today} ORDER BY r.id DESC LIMIT 1) = 1, 0)");
    let brought_forward = "EXISTS (SELECT 1 FROM review_ahead a WHERE a.card_id = c.id AND a.day = ?2)";
    QueueSql {
        in_queue: format!("(s.card_id IS NULL OR s.due_day <= ?2 OR {again} OR ({brought_forward} AND NOT {reviewed}))"),
        ahead: format!("s.due_day > ?2 AND NOT {reviewed} AND NOT {brought_forward}"),
        from,
        again,
    }
}

/// The order new Cards come in: the Backlog oldest first, then drawn starter Words in deck order.
/// Also the tiebreak between Cards due the same day.
const NEW_ORDER: &str = "i.deck_rank IS NOT NULL, i.deck_rank, i.id";

/// The next Card to review: due Cards first (most overdue first), then new Cards up to the New card
/// limit (the Backlog, then the Starter deck), then Cards rated Again today. When no new Card is left
/// and the limit allows one, the next Starter deck Word is drawn. Suspended and deleted Items are
/// skipped, and once one Card of an Item is rated its sibling is held until the next Study day.
pub fn next_card(conn: &Connection, data: &LangData, language: Language, now: &str) -> Result<Queue> {
    let lang = language.code();
    let today = day_of(conn, now)?;
    let QueueSql { from, again, in_queue, ahead } = queue_sql();
    let (daily_goal, new_card_limit, extra_new): (u32, u32, u32) = conn.query_row(
        "SELECT daily_goal, new_card_limit, coalesce((SELECT cards FROM extra_new WHERE language = ?1 AND day = ?2), 0)
         FROM language_settings WHERE language = ?1",
        params![lang, today],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let (reviewed_today, new_today): (u32, u32) = conn.query_row(
        &format!(
            "SELECT count(*), count(*) FILTER (WHERE NOT EXISTS
               (SELECT 1 FROM review_log e WHERE e.card_id = r.card_id AND e.source = 'review' AND e.id < r.id))
             FROM review_log r JOIN card c ON c.id = r.card_id JOIN item i ON i.id = c.item_id
             WHERE i.language = ?1 AND r.source = 'review' AND {} = ?2",
            study_day("r.reviewed_at")
        ),
        params![lang, today],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let new_left = (new_card_limit + extra_new).saturating_sub(new_today);

    let (due, mut new_available, more_ahead): (u32, u32, u32) = conn.query_row(
        &format!(
            "SELECT count(*) FILTER (WHERE s.card_id IS NOT NULL AND {in_queue}),
                    count(*) FILTER (WHERE s.card_id IS NULL),
                    count(*) FILTER (WHERE {ahead}) {from}"
        ),
        params![lang, today],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    // The Card and its place in the queue: 0 due, 1 new, 2 rated Again today.
    let pick = || -> Result<Option<(u8, ReviewCard)>> {
        Ok(conn
            .query_row(
                &format!(
                    "SELECT CASE WHEN s.card_id IS NULL THEN 1 WHEN {again} THEN 2 ELSE 0 END AS place,
                            c.id, c.direction, {ITEM_COLUMNS} {from} AND {in_queue} AND (s.card_id IS NOT NULL OR ?3 > 0)
                     ORDER BY place, s.due_day, {NEW_ORDER}, c.direction = 'production'
                     LIMIT 1"
                ),
                params![lang, today, new_left],
                |r| Ok((r.get(0)?, ReviewCard { card_id: r.get(1)?, direction: from_sql(2, r.get(2)?)?, item: item_row_at(r, 3)? })),
            )
            .optional()?)
    };
    let mut picked = pick()?;
    let mut undrawn = undrawn(conn, data, language)?;
    if new_left > 0 && new_available == 0 && picked.as_ref().is_none_or(|(place, _)| *place == 2) && !undrawn.is_empty() {
        let (rank, e) = undrawn.remove(0);
        let tx = conn.unchecked_transaction()?;
        add_word_from_entry(&tx, language, &e, Origin::Starter, Some(rank))?;
        tx.commit()?;
        new_available += 2;
        picked = pick()?;
    }
    let card = picked.map(|(_, c)| c);
    // "All done" on a day with ratings meets the Daily goal, however the queue emptied: a rating,
    // a suspend or delete, or a lower New card limit.
    if card.is_none() && reviewed_today > 0 {
        conn.execute("INSERT OR IGNORE INTO queue_cleared (language, day) VALUES (?1, ?2)", params![lang, today])?;
    }
    // Each undrawn Word brings a Recognition and a Production card.
    let new_total = new_available + 2 * undrawn.len() as u32;
    let new = new_total.min(new_left);
    Ok(Queue { card, reviewed_today, daily_goal, due, new, more_new: new_total - new, more_ahead })
}

/// Today-only shortcuts: let `new_cards` more new Cards in past the New card limit, and bring
/// forward the `ahead` Cards due soonest (one per Item, as siblings hold each other back).
pub fn add_extras(conn: &Connection, language: Language, new_cards: u32, ahead: u32, now: &str) -> Result<()> {
    let lang = language.code();
    let today = day_of(conn, now)?;
    let tx = conn.unchecked_transaction()?;
    if new_cards > 0 {
        tx.execute(
            "INSERT INTO extra_new (language, day, cards) VALUES (?1, ?2, ?3)
             ON CONFLICT DO UPDATE SET cards = cards + excluded.cards",
            params![lang, today, new_cards],
        )?;
    }
    if ahead > 0 {
        let QueueSql { from, ahead: not_due, .. } = queue_sql();
        let soonest: Vec<(String, String)> = tx
            .prepare(&format!(
                "SELECT c.id, c.item_id {from} AND {not_due}
                 ORDER BY s.due_day, {NEW_ORDER}, c.direction = 'production'"
            ))?
            .query_map(params![lang, today], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut items = std::collections::HashSet::new();
        for (card_id, _) in soonest.into_iter().filter(|(_, item)| items.insert(item.clone())).take(ahead as usize) {
            tx.execute("INSERT INTO review_ahead (card_id, day) VALUES (?1, ?2)", params![card_id, today])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub(crate) fn day_of(conn: &Connection, at: &str) -> Result<i64> {
    Ok(conn.query_row(&format!("SELECT {}", study_day("?1")), [at], |r| r.get(0))?)
}

/// Rates a Card 1–4 (Again, Hard, Good, Easy): appends it to the log and updates the FSRS cache.
pub fn rate(conn: &Connection, card_id: &str, rating: u8, at: &str) -> Result<()> {
    if !(1..=4).contains(&rating) {
        return Err(Error::Invalid(format!("a rating is 1–4, not {rating}")));
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO review_log (id, card_id, reviewed_at, source, rating) VALUES (?1, ?2, ?3, 'review', ?4)",
        params![new_id(), card_id, at, rating],
    )?;
    schedule(&tx, card_id, rating, at)?;
    tx.commit()?;
    Ok(())
}

/// One FSRS step for one rating: the only code that writes `card_state`, used live and on replay.
fn schedule(conn: &Connection, card_id: &str, rating: u8, at: &str) -> Result<()> {
    let day = day_of(conn, at)?;
    let retention: f32 = conn.query_row(
        "SELECT l.desired_retention FROM card c JOIN item i ON i.id = c.item_id
         JOIN language_settings l ON l.language = i.language WHERE c.id = ?1",
        [card_id],
        |r| r.get(0),
    )?;
    let prev: Option<(fsrs::MemoryState, i64)> = conn
        .query_row(
            "SELECT stability, difficulty, stability_fast, last_day FROM card_state WHERE card_id = ?1",
            [card_id],
            |r| Ok((fsrs::MemoryState { stability: r.get(0)?, difficulty: r.get(1)?, stability_fast: r.get(2)? }, r.get(3)?)),
        )
        .optional()?;
    let elapsed = prev.map_or(0, |(_, last)| (day - last).max(0)) as u32;
    let fsrs_err = |e: fsrs::FSRSError| Error::Invalid(format!("FSRS: {e:?}"));
    let next = fsrs::FSRS::default().next_states(prev.map(|(m, _)| m), retention, elapsed).map_err(fsrs_err)?;
    let state = match rating {
        1 => next.again,
        2 => next.hard,
        3 => next.good,
        _ => next.easy,
    };
    let interval = state.interval.round().max(1.0) as i64;
    let m = state.memory;
    conn.execute(
        "INSERT OR REPLACE INTO card_state (card_id, stability, difficulty, stability_fast, last_day, due_day)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![card_id, m.stability, m.difficulty, m.stability_fast, day, day + interval],
    )?;
    Ok(())
}

/// Rebuilds the FSRS cache from scratch by replaying every `source = review` row of the log, in order.
// Nothing calls it yet: it's what a future FSRS version or parameter change runs.
#[allow(dead_code)]
pub fn rebuild_cache(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM card_state", [])?;
    let rows: Vec<(String, u8, String)> = tx
        // UUIDv7 ids sort by creation time; reviewed_at doesn't, across UTC offsets.
        // ponytail: one device's clock; merging logs from several devices would need a sync-safe order.
        .prepare("SELECT card_id, rating, reviewed_at FROM review_log WHERE source = 'review' ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (card_id, rating, at) in rows {
        schedule(&tx, &card_id, rating, &at)?;
    }
    tx.commit()?;
    Ok(())
}

/// A dictionary lookup of `headword`. If it's an existing Word, logs a fail signal against its
/// Recognition card (never scheduled) and returns the Word's id.
pub fn log_lookup(conn: &Connection, language: Language, headword: &str, at: &str) -> Result<Option<String>> {
    let found: Option<(String, String)> = conn
        .query_row(
            "SELECT i.id, c.id FROM item i JOIN card c ON c.item_id = i.id AND c.direction = 'recognition'
             WHERE i.language = ?1 AND i.kind = 'word' AND i.norm = ?2 AND i.deleted_at IS NULL",
            [language.code(), headword.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((item_id, card_id)) = found else { return Ok(None) };
    log_signal(conn, &card_id, "dictionary", false, at)?;
    Ok(Some(item_id))
}

/// Appends a signal (`source` is `dictionary` or `evaluator`) to the log. Replay skips it, so it
/// never changes scheduling (ADR 0002).
pub(crate) fn log_signal(conn: &Connection, card_id: &str, source: &str, pass: bool, at: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO review_log (id, card_id, reviewed_at, source, outcome) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![new_id(), card_id, at, source, if pass { "pass" } else { "fail" }],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, langdata};

    fn zh() -> LangData {
        langdata::fixture(Language::Zh, &[("我", "I"), ("你", "you"), ("银行", "bank"), ("工作", "to work")], &[], &[])
    }

    fn texts(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| i.text.as_str()).collect()
    }

    #[test]
    fn starter_words_are_drawn_one_at_a_time_in_deck_order() {
        let conn = db::open_in_memory().unwrap();
        assert!(list_items(&conn, Language::Zh).unwrap().is_empty(), "a fresh database has no Items");
        let q = next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap();
        assert_eq!(q.card.unwrap().item.text, "我");
        assert_eq!(texts(&list_items(&conn, Language::Zh).unwrap()), ["我"], "only what's drawn is listed");
        // Four Words, two Cards each, all new: the undrawn ones count too.
        assert_eq!((q.new, q.more_new), (8, 0));
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 3, MON_9AM).unwrap();
        let q = next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap();
        assert_eq!((q.new, q.more_new), (3, 5));
        assert!(list_items(&conn, Language::Nl).unwrap().is_empty());
    }

    const MON_9AM: &str = "2026-12-28T09:00:00+01:00";

    /// Rates every Card the queue offers with `rating`, returning what was shown. A Card rated Again
    /// comes back the same day; that second showing is rated Good so the queue empties.
    fn drain(conn: &Connection, at: &str, rating: u8) -> Vec<(String, Direction)> {
        let mut shown = Vec::new();
        let mut seen = std::collections::HashSet::new();
        while let Some(c) = next_card(conn, &zh(), Language::Zh, at).unwrap().card {
            let again = !seen.insert(c.card_id.clone());
            assert!(shown.len() < 100, "the queue never empties: {shown:?}");
            if !again {
                shown.push((c.item.text.clone(), c.direction));
            }
            rate(conn, &c.card_id, if again { 3 } else { rating }, at).unwrap();
        }
        shown
    }

    #[test]
    fn new_cards_come_in_deck_order_up_to_the_new_card_limit() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 3, MON_9AM).unwrap();
        let shown = drain(&conn, MON_9AM, 3);
        assert_eq!(shown, [("我".into(), Direction::Recognition), ("你".into(), Direction::Recognition), ("银行".into(), Direction::Recognition)]);
        assert_eq!(next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap().reviewed_today, 3);
    }

    #[test]
    fn rating_one_card_holds_its_sibling_until_the_next_4am() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 1, MON_9AM).unwrap();
        assert_eq!(drain(&conn, MON_9AM, 3), [("我".into(), Direction::Recognition)]);
        // 3:59 the next morning is still Monday's Study day.
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 10, MON_9AM).unwrap();
        let tue_359 = "2026-12-29T03:59:00+01:00";
        let first = next_card(&conn, &zh(), Language::Zh, tue_359).unwrap().card.unwrap();
        assert_eq!((first.item.text.as_str(), first.direction), ("你", Direction::Recognition));
        // From 4 am the Production card is back.
        let first = next_card(&conn, &zh(), Language::Zh, "2026-12-29T04:00:00+01:00").unwrap().card.unwrap();
        assert_eq!((first.item.text.as_str(), first.direction), ("我", Direction::Production));
    }

    /// (card_id, due_day, stability) for every scheduled Card.
    fn cache(conn: &Connection) -> Vec<(String, i64, f64)> {
        let mut stmt = conn.prepare("SELECT card_id, due_day, stability FROM card_state ORDER BY card_id").unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(|r| r.unwrap()).collect()
    }

    #[test]
    fn wiping_the_cache_and_replaying_the_log_gives_the_same_due_dates() {
        let conn = db::open_in_memory().unwrap();
        for (day, rating) in [("2026-12-28", 3), ("2026-12-29", 1), ("2027-01-03", 4), ("2027-01-20", 2)] {
            drain(&conn, &format!("{day}T10:00:00+01:00"), rating);
        }
        let live = cache(&conn);
        assert!(live.len() >= 8, "every Card got scheduled: {live:?}");
        conn.execute("DELETE FROM card_state", []).unwrap();
        rebuild_cache(&conn).unwrap();
        assert_eq!(cache(&conn), live);
    }

    #[test]
    fn signals_are_logged_but_never_change_scheduling() {
        let conn = db::open_in_memory().unwrap();
        drain(&conn, MON_9AM, 3);
        let before = cache(&conn);
        let wo = list_items(&conn, Language::Zh).unwrap().into_iter().find(|i| i.text == "我").unwrap();
        assert_eq!(log_lookup(&conn, Language::Zh, "我", "2026-12-29T10:00:00+01:00").unwrap(), Some(wo.id));
        assert_eq!(log_lookup(&conn, Language::Zh, "猫", "2026-12-29T10:00:00+01:00").unwrap(), None);
        let signals: i64 = conn
            .query_row("SELECT count(*) FROM review_log WHERE source = 'dictionary' AND outcome = 'fail'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(signals, 1);
        assert_eq!(cache(&conn), before);
        conn.execute("DELETE FROM card_state", []).unwrap();
        rebuild_cache(&conn).unwrap();
        assert_eq!(cache(&conn), before, "replay skips signals");
    }

    /// Every starter Word drawn, each with its Recognition card rated Good on Monday.
    fn drawn() -> Connection {
        let conn = db::open_in_memory().unwrap();
        drain(&conn, MON_9AM, 3);
        conn
    }

    #[test]
    fn adding_an_existing_word_opens_it_instead_of_creating_a_duplicate() {
        let conn = drawn();
        let data = zh();
        let bank = list_items(&conn, Language::Zh).unwrap().into_iter().find(|i| i.text == "银行").unwrap();
        assert_eq!(add_word(&conn, &data, Language::Zh, "银行", Origin::Dictionary).unwrap(), bank.id);
        assert_eq!(list_items(&conn, Language::Zh).unwrap().len(), 4);
        // A deleted Word comes back rather than being duplicated.
        delete_item(&conn, &bank.id, MON_9AM).unwrap();
        assert_eq!(add_word(&conn, &data, Language::Zh, "银行", Origin::Dictionary).unwrap(), bank.id);
        assert_eq!(get_item(&conn, &bank.id).unwrap().text, "银行");
        assert!(add_word(&conn, &data, Language::Zh, "猫", Origin::Dictionary).is_err(), "no dictionary entry");
    }

    #[test]
    fn an_undrawn_starter_word_is_added_to_the_backlog_and_never_drawn() {
        let conn = db::open_in_memory().unwrap();
        // Not "already in deck": there's no Word for it yet.
        assert_eq!(log_lookup(&conn, Language::Zh, "工作", MON_9AM).unwrap(), None);
        let id = add_word(&conn, &zh(), Language::Zh, "工作", Origin::Dictionary).unwrap();
        let item = get_item(&conn, &id).unwrap();
        assert_eq!((item.kind, item.origin, item.gloss.as_str()), (Kind::Word, Origin::Dictionary, "to work"));
        let shown: Vec<String> = drain(&conn, MON_9AM, 3).into_iter().map(|(t, _)| t).collect();
        assert_eq!(shown, ["工作", "我", "你", "银行"], "the Backlog first, and no second 工作");
    }

    #[test]
    fn backlog_items_come_before_any_starter_draw_oldest_first() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 1, MON_9AM).unwrap();
        assert_eq!(drain(&conn, MON_9AM, 3), [("我".into(), Direction::Recognition)]);
        add_word(&conn, &zh(), Language::Zh, "银行", Origin::Dictionary).unwrap();
        add_sentence(&conn, Language::Zh, "我在银行工作。", "I work at a bank.", None, Origin::Tutor).unwrap();
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 10, MON_9AM).unwrap();
        let tue = "2026-12-29T10:00:00+01:00";
        let shown: Vec<String> = drain(&conn, tue, 3).into_iter().map(|(t, _)| t).collect();
        // 我's Production card is a drawn starter Word's; 你 and 工作 are drawn after it.
        assert_eq!(shown, ["银行", "我在银行工作。", "我", "你", "工作"]);
    }

    #[test]
    fn the_new_card_limit_and_extras_span_the_backlog_and_starter_draws() {
        let conn = db::open_in_memory().unwrap();
        add_word(&conn, &zh(), Language::Zh, "银行", Origin::Dictionary).unwrap();
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 2, MON_9AM).unwrap();
        let q = next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap();
        assert_eq!((q.new, q.more_new), (2, 6), "银行's two Cards and three undrawn Words");
        assert_eq!(drain(&conn, MON_9AM, 3), [("银行".into(), Direction::Recognition), ("我".into(), Direction::Recognition)]);
        add_extras(&conn, Language::Zh, 1, 0, MON_9AM).unwrap();
        assert_eq!(drain(&conn, MON_9AM, 3), [("你".into(), Direction::Recognition)]);
    }

    #[test]
    fn a_deleted_drawn_starter_word_is_never_drawn_again() {
        let conn = db::open_in_memory().unwrap();
        let wo = next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap().card.unwrap().item;
        delete_item(&conn, &wo.id, MON_9AM).unwrap();
        let q = next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap();
        assert_eq!(q.new + q.more_new, 6, "three Words left to draw");
        let shown: Vec<String> = drain(&conn, MON_9AM, 3).into_iter().map(|(t, _)| t).collect();
        assert_eq!(shown, ["你", "银行", "工作"]);
    }

    #[test]
    fn pruning_an_old_import_drops_untouched_starter_words_and_keeps_the_rest() {
        let conn = db::open_in_memory().unwrap();
        let data = langdata::fixture(
            Language::Zh,
            &[("我", "I"), ("你", "you"), ("银行", "bank"), ("工作", "to work"), ("猫", "cat"), ("狗", "dog"), ("书", "book")],
            &[],
            &[],
        );
        // What the old eager import left behind.
        for (rank, e) in data.starter_deck().unwrap().iter().enumerate() {
            add_word_from_entry(&conn, Language::Zh, e, Origin::Starter, Some(rank as u32 + 1)).unwrap();
        }
        conn.execute("UPDATE language_settings SET starter_to_prune = 1 WHERE language = 'zh'", []).unwrap();
        let id = |text: &str| list_items(&conn, Language::Zh).unwrap().into_iter().find(|i| i.text == text).unwrap().id;
        let card = |text: &str| conn.query_row("SELECT id FROM card WHERE item_id = ?1 AND direction = 'recognition'", [id(text)], |r| r.get::<_, String>(0)).unwrap();
        rate(&conn, &card("我"), 3, MON_9AM).unwrap();
        set_suspended(&conn, &id("你"), true).unwrap();
        let edit = |text: &str, gloss: &str, note: &str| ItemEdit { text: text.into(), reading: None, gender: None, gloss: gloss.into(), note: note.into() };
        update_item(&conn, &id("银行"), &edit("银行", "bank", "a note")).unwrap();
        update_item(&conn, &id("工作"), &edit("工作", "work; job", "")).unwrap();
        log_lookup(&conn, Language::Zh, "猫", MON_9AM).unwrap();
        delete_item(&conn, &id("狗"), MON_9AM).unwrap();

        prune_starter(&conn, &data, Language::Zh).unwrap();
        prune_starter(&conn, &data, Language::Zh).unwrap();
        assert_eq!(texts(&list_items(&conn, Language::Zh).unwrap()), ["我", "你", "银行", "工作", "猫"], "书 is pruned");
        let q = next_card(&conn, &data, Language::Zh, MON_9AM).unwrap();
        assert_eq!(q.new + q.more_new, 2 + 2 + 2 + 2, "银行, 工作 and 猫's Cards, and 书 to draw; the deleted 狗 stays out");
    }

    #[test]
    fn suspend_and_delete_remove_an_items_cards_from_review_and_keep_the_log() {
        let conn = db::open_in_memory().unwrap();
        drain(&conn, MON_9AM, 1);
        let items = list_items(&conn, Language::Zh).unwrap();
        let log_rows = || conn.query_row("SELECT count(*) FROM review_log", [], |r| r.get::<_, i64>(0)).unwrap();
        let logged = log_rows();

        set_suspended(&conn, &items[0].id, true).unwrap();
        delete_item(&conn, &items[1].id, MON_9AM).unwrap();
        let tue = "2026-12-29T10:00:00+01:00";
        let mut shown: Vec<String> = Vec::new();
        while let Some(c) = next_card(&conn, &zh(), Language::Zh, tue).unwrap().card {
            shown.push(c.item.text.clone());
            rate(&conn, &c.card_id, 3, tue).unwrap();
        }
        assert!(!shown.is_empty());
        assert!(!shown.iter().any(|t| t == "我" || t == "你"), "{shown:?}");
        assert!(log_rows() >= logged, "the log is never pruned");
        assert!(get_item(&conn, &items[0].id).unwrap().suspended);
        assert!(!list_items(&conn, Language::Zh).unwrap().iter().any(|i| i.id == items[1].id));

        set_suspended(&conn, &items[0].id, false).unwrap();
        let next = next_card(&conn, &zh(), Language::Zh, "2026-12-30T10:00:00+01:00").unwrap().card.unwrap();
        assert_eq!(next.item.text, "我", "resumed Cards are overdue");
    }

    #[test]
    fn the_learner_edits_card_facing_fields_and_the_note() {
        let conn = drawn();
        let wo = list_items(&conn, Language::Zh).unwrap().remove(0);
        let edit = ItemEdit { text: "我".into(), reading: Some("wǒ".into()), gender: None, gloss: "I; me".into(), note: "first person".into() };
        update_item(&conn, &wo.id, &edit).unwrap();
        let wo = get_item(&conn, &wo.id).unwrap();
        assert_eq!((wo.reading.as_deref(), wo.gloss.as_str(), wo.note.as_str()), (Some("wǒ"), "I; me", "first person"));
    }

    #[test]
    fn editing_a_words_text_keeps_it_the_word_for_its_dictionary_headword() {
        let conn = drawn();
        let bank = list_items(&conn, Language::Zh).unwrap().into_iter().find(|i| i.text == "银行").unwrap();
        let edit = ItemEdit { text: "銀行".into(), reading: None, gender: None, gloss: "bank".into(), note: String::new() };
        update_item(&conn, &bank.id, &edit).unwrap();
        assert_eq!(add_word(&conn, &zh(), Language::Zh, "银行", Origin::Dictionary).unwrap(), bank.id);
        assert_eq!(log_lookup(&conn, Language::Zh, "银行", MON_9AM).unwrap(), Some(bank.id));
    }

    #[test]
    fn editing_a_sentence_into_another_one_is_refused() {
        let conn = db::open_in_memory().unwrap();
        add_sentence(&conn, Language::Nl, "Ik ben thuis.", "I'm home.", None, Origin::Tutor).unwrap();
        let other = add_sentence(&conn, Language::Nl, "Ik ben moe.", "I'm tired.", None, Origin::Tutor).unwrap();
        let clash = ItemEdit { text: "ik ben thuis".into(), reading: None, gender: None, gloss: "I'm home.".into(), note: String::new() };
        assert!(update_item(&conn, &other, &clash).is_err());
    }

    #[test]
    fn sentences_dedupe_on_normalised_text_and_corrections_get_only_a_production_card() {
        let conn = db::open_in_memory().unwrap();
        let a = add_sentence(&conn, Language::Nl, "Ik  belde hem op.", "I called him.", None, Origin::Tutor).unwrap();
        let b = add_sentence(&conn, Language::Nl, " ik belde hem op", "I rang him.", None, Origin::Evaluator).unwrap();
        assert_eq!(a, b);
        let c = add_sentence(&conn, Language::Nl, "Ik ben gegaan.", "I went.", Some("Ik heb gegaan."), Origin::Evaluator).unwrap();
        assert_eq!(get_item(&conn, &c).unwrap().kind, Kind::Correction);
        let cards: i64 = conn.query_row("SELECT count(*) FROM card WHERE item_id = ?1", [&c], |r| r.get(0)).unwrap();
        assert_eq!(cards, 1);
    }

    /// Against the files `scripts/build_langdata.py` builds: `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs the built data files"]
    fn the_built_starter_decks_import() {
        let conn = db::open_in_memory().unwrap();
        for (code, language) in [("zh", Language::Zh), ("nl", Language::Nl)] {
            let data = LangData::open(&std::path::Path::new("data").join(format!("{code}.sqlite")), language).unwrap();
            let q = next_card(&conn, &data, language, MON_9AM).unwrap();
            assert_eq!((q.new, q.due), (10, 0));
            assert!(q.more_new > 1000, "{code}: {}", q.more_new);
            assert_eq!(list_items(&conn, language).unwrap().len(), 1, "{code}: one Word drawn");
            println!("{code}: first {:?}", q.card.unwrap().item);
        }
    }

    #[test]
    fn a_card_rated_again_comes_back_the_same_day_until_rated_otherwise() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 2, MON_9AM).unwrap();
        let first = next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap().card.unwrap();
        rate(&conn, &first.card_id, 1, MON_9AM).unwrap();
        // The other new Card first, then the one rated Again; Good lets it go.
        assert_eq!(drain(&conn, MON_9AM, 3), [("你".into(), Direction::Recognition), ("我".into(), Direction::Recognition)]);
        // Rated Again twice: back twice.
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 1, MON_9AM).unwrap();
        let mut shown = Vec::new();
        for rating in [1, 1, 3] {
            let c = next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap().card.unwrap();
            shown.push(c.item.text.clone());
            rate(&conn, &c.card_id, rating, MON_9AM).unwrap();
        }
        assert_eq!(shown, ["我", "我", "我"]);
        assert_eq!(next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap().card, None);
    }

    #[test]
    fn extra_new_cards_apply_to_today_only() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 1, MON_9AM).unwrap();
        drain(&conn, MON_9AM, 3);
        let q = next_card(&conn, &zh(), Language::Zh, MON_9AM).unwrap();
        assert_eq!((q.card, q.more_new), (None, 6), "three unseen Words, two Cards each");
        add_extras(&conn, Language::Zh, 2, 0, MON_9AM).unwrap();
        assert_eq!(drain(&conn, MON_9AM, 3), [("你".into(), Direction::Recognition), ("银行".into(), Direction::Recognition)]);
        // Tomorrow the New card limit is back to 1.
        assert_eq!(next_card(&conn, &zh(), Language::Zh, "2026-12-29T10:00:00+01:00").unwrap().new, 1);
    }

    #[test]
    fn extra_reviews_bring_forward_the_cards_due_soonest_once() {
        let conn = db::open_in_memory().unwrap();
        drain(&conn, MON_9AM, 4);
        drain(&conn, "2026-12-29T10:00:00+01:00", 4);
        let wed = "2026-12-30T10:00:00+01:00";
        let q = next_card(&conn, &zh(), Language::Zh, wed).unwrap();
        assert_eq!((q.card, q.more_ahead), (None, 8));
        add_extras(&conn, Language::Zh, 0, 2, wed).unwrap();
        let shown = drain(&conn, wed, 3);
        // Monday's Recognition cards are due before Tuesday's Production cards.
        assert_eq!(shown, [("我".into(), Direction::Recognition), ("你".into(), Direction::Recognition)]);
        // 我 and 你's Production cards are held back by their siblings today.
        assert_eq!(next_card(&conn, &zh(), Language::Zh, wed).unwrap().more_ahead, 4);
    }
}
