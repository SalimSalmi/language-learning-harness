//! The Progress screen, computed from the review log on every open: no stored counters.

use crate::cards::{day_of, study_day, study_day_date};
use crate::error::Result;
use crate::settings::Language;
use rusqlite::{Connection, params};
use serde::Serialize;
use specta::Type;

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub streak: u32,
    pub longest_streak: u32,
    /// Words whose Recognition card has FSRS stability of at least 21 days.
    pub known_words: u32,
    /// Conversations with at least one Learner message.
    pub conversations: u32,
    /// The last 30 Study days, ending today.
    pub days: Vec<Day>,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    /// The Study day's date, `YYYY-MM-DD`.
    pub date: String,
    /// Card ratings that day.
    pub reviews: u32,
    /// The Daily goal in force that day.
    pub goal: u32,
    /// The goal was reached, or the day's queue was cleared ("All done").
    pub met: bool,
}

/// A Word is known once its Recognition card's FSRS stability reaches this many days.
const KNOWN_STABILITY_DAYS: f64 = 21.0;

/// Ratings per Study day in `language`, oldest first. Signals aren't ratings, so they never count.
fn reviews_per_day(conn: &Connection, language: Language) -> Result<Vec<(i64, u32)>> {
    let day = study_day("r.reviewed_at");
    let mut stmt = conn.prepare(&format!(
        "SELECT {day} AS d, count(*) FROM review_log r JOIN card c ON c.id = r.card_id JOIN item i ON i.id = c.item_id
         WHERE i.language = ?1 AND r.source = 'review' GROUP BY d ORDER BY d"
    ))?;
    Ok(stmt.query_map([language.code()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
}

/// Study days in `language`, oldest first: a Card rated or a Conversation message sent that day.
fn study_days(conn: &Connection, language: Language) -> Result<Vec<i64>> {
    let (rated, sent) = (study_day("r.reviewed_at"), study_day("m.sent_at"));
    let mut stmt = conn.prepare(&format!(
        "SELECT {rated} AS d FROM review_log r JOIN card c ON c.id = r.card_id JOIN item i ON i.id = c.item_id
         WHERE i.language = ?1 AND r.source = 'review'
         UNION
         SELECT {sent} FROM message m JOIN conversation v ON v.id = m.conversation_id WHERE v.language = ?1 AND m.role = 'learner'
         ORDER BY d"
    ))?;
    Ok(stmt.query_map([language.code()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

pub fn stats(conn: &Connection, language: Language, now: &str) -> Result<Progress> {
    let today = day_of(conn, now)?;
    let days = reviews_per_day(conn, language)?;
    // Runs of consecutive Study days, as (last day, length). No freezes.
    let mut runs: Vec<(i64, u32)> = Vec::new();
    for d in study_days(conn, language)? {
        match runs.last_mut() {
            Some((last, len)) if *last == d - 1 => (*last, *len) = (d, *len + 1),
            _ => runs.push((d, 1)),
        }
    }
    // Today not studied yet doesn't break the streak until today's Study day ends.
    let streak = runs.last().filter(|(last, _)| *last >= today - 1).map_or(0, |r| r.1);
    let known_words = conn.query_row(
        "SELECT count(*) FROM item i JOIN card c ON c.item_id = i.id AND c.direction = 'recognition'
         JOIN card_state s ON s.card_id = c.id
         WHERE i.language = ?1 AND i.kind = 'word' AND NOT i.suspended AND i.deleted_at IS NULL AND s.stability >= ?2",
        params![language.code(), KNOWN_STABILITY_DAYS],
        |r| r.get(0),
    )?;
    let mut chart = Vec::with_capacity(30);
    for d in today - 29..=today {
        let date = study_day_date(conn, d)?;
        let reviews = days.iter().find(|x| x.0 == d).map_or(0, |x| x.1);
        let goal = conn.query_row(
            "SELECT daily_goal FROM daily_goal_log WHERE language = ?1 AND day <= ?2 ORDER BY day DESC LIMIT 1",
            params![language.code(), d],
            |r| r.get(0),
        )?;
        let cleared: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM queue_cleared WHERE language = ?1 AND day = ?2)",
            params![language.code(), d],
            |r| r.get(0),
        )?;
        chart.push(Day { date, reviews, goal, met: reviews >= goal || cleared });
    }
    Ok(Progress {
        streak,
        longest_streak: runs.iter().map(|r| r.1).max().unwrap_or(0),
        known_words,
        conversations: conn.query_row(
            "SELECT count(*) FROM conversation v WHERE v.language = ?1
             AND EXISTS (SELECT 1 FROM message m WHERE m.conversation_id = v.id AND m.role = 'learner')",
            [language.code()],
            |r| r.get(0),
        )?,
        days: chart,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{self, ensure_starter, next_card, rate};
    use crate::{db, langdata};

    fn with_starter() -> Connection {
        let conn = db::open_in_memory().unwrap();
        let data = langdata::fixture(Language::Zh, &[("我", "I"), ("你", "you"), ("银行", "bank"), ("工作", "to work")], &[], &[]);
        ensure_starter(&conn, &data, Language::Zh).unwrap();
        conn
    }

    /// Rates the next Card in the queue at `at`.
    fn review(conn: &Connection, at: &str, rating: u8) {
        let c = next_card(conn, Language::Zh, at).unwrap().card.expect("a Card to review");
        rate(conn, &c.card_id, rating, at).unwrap();
    }

    #[test]
    fn the_streak_counts_study_days_that_end_at_4am_and_breaks_on_a_gap_day() {
        let conn = with_starter();
        // Mon, then Tue at 3:30 am (still Monday's Study day), Wed, Thu: Tue's Study day is a gap.
        for at in ["2026-12-28T10:00:00+01:00", "2026-12-29T03:30:00+01:00", "2026-12-30T10:00:00+01:00", "2026-12-31T10:00:00+01:00"] {
            review(&conn, at, 3);
        }
        let p = stats(&conn, Language::Zh, "2026-12-31T20:00:00+01:00").unwrap();
        assert_eq!((p.streak, p.longest_streak), (2, 2));
        // Friday before anything is rated: the streak still stands until Friday's Study day ends.
        assert_eq!(stats(&conn, Language::Zh, "2027-01-01T12:00:00+01:00").unwrap().streak, 2);
        // Saturday 3:59 am is still Friday; at 4 am Friday is missed and the streak is gone.
        assert_eq!(stats(&conn, Language::Zh, "2027-01-02T03:59:00+01:00").unwrap().streak, 2);
        assert_eq!(stats(&conn, Language::Zh, "2027-01-02T04:00:00+01:00").unwrap().streak, 0);
        // Mon at 3:30 am is one day with Mon at 10, so it adds nothing; a rating at 4 am would.
        review(&conn, "2027-01-02T04:00:00+01:00", 3);
        let p = stats(&conn, Language::Zh, "2027-01-02T05:00:00+01:00").unwrap();
        assert_eq!((p.streak, p.longest_streak), (1, 2));
        assert_eq!(stats(&conn, Language::Nl, "2027-01-02T05:00:00+01:00").unwrap().streak, 0, "per language");
    }

    #[test]
    fn a_known_word_has_a_recognition_card_stable_for_21_days_and_isnt_suspended_or_deleted() {
        let conn = with_starter();
        crate::settings::set_daily_targets(&conn, Language::Zh, 50, 1, "2026-12-28T09:00:00+01:00").unwrap();
        review(&conn, "2026-12-28T10:00:00+01:00", 4);
        let later = "2027-03-01T10:00:00+01:00";
        assert_eq!(stats(&conn, Language::Zh, later).unwrap().known_words, 0, "one Easy isn't 21 days stable");
        // 我's Recognition card is due again; a second Easy makes it known.
        let c = next_card(&conn, Language::Zh, later).unwrap().card.unwrap();
        assert_eq!((c.item.text.as_str(), c.direction), ("我", cards::Direction::Recognition));
        rate(&conn, &c.card_id, 4, later).unwrap();
        assert_eq!(stats(&conn, Language::Zh, later).unwrap().known_words, 1);

        cards::set_suspended(&conn, &c.item.id, true).unwrap();
        assert_eq!(stats(&conn, Language::Zh, later).unwrap().known_words, 0, "suspended");
        cards::set_suspended(&conn, &c.item.id, false).unwrap();
        cards::delete_item(&conn, &c.item.id, later).unwrap();
        assert_eq!(stats(&conn, Language::Zh, later).unwrap().known_words, 0, "deleted");
    }

    #[test]
    fn the_chart_shows_ratings_per_study_day_for_the_last_30_days_without_signals() {
        let conn = with_starter();
        review(&conn, "2026-12-28T10:00:00+01:00", 3);
        review(&conn, "2026-12-28T11:00:00+01:00", 3);
        review(&conn, "2026-12-29T03:30:00+01:00", 3);
        cards::log_lookup(&conn, Language::Zh, "我", "2026-12-30T10:00:00+01:00").unwrap();
        let p = stats(&conn, Language::Zh, "2026-12-30T12:00:00+01:00").unwrap();
        assert_eq!(p.conversations, 0);
        assert_eq!(p.days.len(), 30);
        let day = |d: &Day| (d.date.clone(), d.reviews);
        assert_eq!(day(&p.days[0]), ("2026-12-01".into(), 0));
        assert_eq!(
            p.days[27..].iter().map(day).collect::<Vec<_>>(),
            [("2026-12-28".into(), 3), ("2026-12-29".into(), 0), ("2026-12-30".into(), 0)],
        );
    }

    #[test]
    fn changing_the_daily_goal_leaves_the_days_before_it_alone() {
        let conn = with_starter();
        crate::settings::set_daily_targets(&conn, Language::Zh, 1, 10, "2026-12-27T10:00:00+01:00").unwrap();
        review(&conn, "2026-12-28T10:00:00+01:00", 3);
        // Raised on Tuesday at 3:30 am, which is still Monday's Study day: Monday is judged against 2.
        crate::settings::set_daily_targets(&conn, Language::Zh, 2, 10, "2026-12-29T03:30:00+01:00").unwrap();
        review(&conn, "2026-12-29T10:00:00+01:00", 3);
        review(&conn, "2026-12-29T11:00:00+01:00", 3);
        review(&conn, "2026-12-30T10:00:00+01:00", 3);
        crate::settings::set_daily_targets(&conn, Language::Zh, 5, 10, "2026-12-31T10:00:00+01:00").unwrap();
        let p = stats(&conn, Language::Zh, "2026-12-31T12:00:00+01:00").unwrap();
        let goals = |d: &Day| (d.date.clone(), d.reviews, d.goal);
        assert_eq!(
            p.days[25..].iter().map(goals).collect::<Vec<_>>(),
            [
                ("2026-12-27".into(), 0, 1),
                ("2026-12-28".into(), 1, 2),
                ("2026-12-29".into(), 2, 2),
                ("2026-12-30".into(), 1, 2),
                ("2026-12-31".into(), 0, 5),
            ],
        );
        assert_eq!(p.days[0].goal, 50, "before the first change: the default");
    }

    #[test]
    fn clearing_the_days_queue_meets_the_daily_goal_even_below_it() {
        let conn = with_starter();
        // Monday: four new Cards, all rated, so the queue is cleared at 4 of 50.
        let mon = "2026-12-28T10:00:00+01:00";
        while next_card(&conn, Language::Zh, mon).unwrap().card.is_some() {
            review(&conn, mon, 3);
        }
        // Tuesday: one rating, with Cards still left.
        review(&conn, "2026-12-29T10:00:00+01:00", 3);
        assert!(next_card(&conn, Language::Zh, "2026-12-29T10:00:00+01:00").unwrap().card.is_some());
        let p = stats(&conn, Language::Zh, "2026-12-29T12:00:00+01:00").unwrap();
        let met = |d: &Day| (d.date.clone(), d.reviews, d.met);
        assert_eq!(p.days[28..].iter().map(met).collect::<Vec<_>>(), [("2026-12-28".into(), 4, true), ("2026-12-29".into(), 1, false)]);
    }

    #[test]
    fn suspending_the_last_card_left_also_clears_the_days_queue() {
        let conn = with_starter();
        let mon = "2026-12-28T10:00:00+01:00";
        for _ in 0..3 {
            review(&conn, mon, 3);
        }
        let last = next_card(&conn, Language::Zh, mon).unwrap().card.unwrap();
        cards::set_suspended(&conn, &last.item.id, true).unwrap();
        // The Review screen refetches its queue and shows "All done".
        assert_eq!(next_card(&conn, Language::Zh, mon).unwrap().card, None);
        let p = stats(&conn, Language::Zh, mon).unwrap();
        assert_eq!((p.days[29].reviews, p.days[29].met), (3, true));
    }

    #[test]
    fn a_conversation_message_makes_a_study_day_and_counts_the_conversation() {
        use crate::conversation::{self, Scenario};
        let conn = with_starter();
        crate::settings::set_level(&conn, Language::Zh, "HSK 3.0 band 1").unwrap();
        let scenario = Scenario { setting: "A café.".into(), partner_role: "the waiter".into(), learner_role: "a guest".into(), goal: String::new() };
        let m = crate::llm::ModelRef { provider: crate::llm::Provider::Ollama, model: "gemma3".into() };
        review(&conn, "2026-12-28T10:00:00+01:00", 3);
        // Tuesday: no ratings, only a Conversation message, so the streak carries on and the chart shows no reviews.
        let tue = "2026-12-29T10:00:00+01:00";
        let talked = conversation::start(&conn, Language::Zh, "Coffee", &scenario, tue).unwrap();
        conversation::add_partner(&conn, &talked, "你好！", &m, tue).unwrap();
        conversation::add_learner(&conn, &talked, "你好。", tue).unwrap();
        // Opened but never answered: not a Conversation the tile counts.
        let idle = conversation::start(&conn, Language::Zh, "Tea", &scenario, tue).unwrap();
        conversation::add_partner(&conn, &idle, "你好！", &m, tue).unwrap();

        let p = stats(&conn, Language::Zh, "2026-12-29T20:00:00+01:00").unwrap();
        assert_eq!((p.streak, p.conversations), (2, 1));
        assert_eq!(p.days[29].reviews, 0);
        assert_eq!(stats(&conn, Language::Nl, "2026-12-29T20:00:00+01:00").unwrap().conversations, 0, "per language");
    }
}
