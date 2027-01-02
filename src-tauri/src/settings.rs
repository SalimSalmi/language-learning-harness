//! App-wide and per-Target-language settings, stored in the app DB.

use rusqlite::{Connection, Result};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Zh,
    Nl,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::Zh, Language::Nl];

    pub fn code(self) -> &'static str {
        match self {
            Language::Zh => "zh",
            Language::Nl => "nl",
        }
    }

    /// The Learner's Level options, on the language's native scale. The label is what gets stored
    /// and what prompts are given.
    pub fn levels(self) -> Vec<String> {
        match self {
            Language::Zh => (1..=9).map(|b| format!("HSK 3.0 band {b}")).collect(),
            Language::Nl => ["A1", "A2", "B1", "B2", "C1", "C2"].iter().map(|l| format!("CEFR {l}")).collect(),
        }
    }

    pub fn from_code(code: &str) -> Language {
        match code {
            "nl" => Language::Nl,
            _ => Language::Zh,
        }
    }
}

/// Fixed facts about a Target language that the frontend needs to render its settings.
#[derive(Serialize, Type, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LanguageInfo {
    pub language: Language,
    pub name: &'static str,
    pub levels: Vec<String>,
    pub has_pinyin: bool,
}

pub fn languages() -> Vec<LanguageInfo> {
    Language::ALL
        .iter()
        .map(|&language| LanguageInfo {
            language,
            name: match language {
                Language::Zh => "Chinese",
                Language::Nl => "Dutch",
            },
            levels: language.levels(),
            has_pinyin: language == Language::Zh,
        })
        .collect()
}

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

impl Theme {
    fn code(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    fn from_code(code: &str) -> Theme {
        match code {
            "light" => Theme::Light,
            "dark" => Theme::Dark,
            _ => Theme::System,
        }
    }
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LanguageSettings {
    pub language: Language,
    /// `None` until the Learner first opens the language and picks one.
    pub level: Option<String>,
    pub pinyin: bool,
    /// Card ratings per day: a goal, not a cap.
    pub daily_goal: u32,
    /// Cards shown for the first time per day.
    pub new_card_limit: u32,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `None` on a fresh install, until the Learner picks their first Target language.
    pub active_language: Option<Language>,
    pub theme: Theme,
    pub languages: Vec<LanguageSettings>,
}

pub fn get(conn: &Connection) -> Result<Settings> {
    let (lang, theme): (Option<String>, String) = conn.query_row(
        "SELECT active_language, theme FROM app_settings WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let languages = Language::ALL
        .iter()
        .map(|&language| {
            conn.query_row(
                "SELECT level, pinyin, daily_goal, new_card_limit FROM language_settings WHERE language = ?1",
                [language.code()],
                |r| {
                    Ok(LanguageSettings {
                        language,
                        level: r.get(0)?,
                        pinyin: r.get(1)?,
                        daily_goal: r.get(2)?,
                        new_card_limit: r.get(3)?,
                    })
                },
            )
        })
        .collect::<Result<_>>()?;
    Ok(Settings { active_language: lang.as_deref().map(Language::from_code), theme: Theme::from_code(&theme), languages })
}

/// Only a language whose Level has been picked can be active, so the app never runs without a Level.
pub fn set_active_language(conn: &Connection, language: Language) -> crate::error::Result<()> {
    let changed = conn.execute(
        "UPDATE app_settings SET active_language = ?1 WHERE id = 1
           AND EXISTS (SELECT 1 FROM language_settings WHERE language = ?1 AND level IS NOT NULL)",
        [language.code()],
    )?;
    if changed == 0 {
        return Err(crate::error::Error::Invalid(format!("pick a Level for {language:?} before switching to it")));
    }
    Ok(())
}

pub fn set_theme(conn: &Connection, theme: Theme) -> Result<()> {
    conn.execute("UPDATE app_settings SET theme = ?1 WHERE id = 1", [theme.code()])?;
    Ok(())
}

pub fn set_level(conn: &Connection, language: Language, level: &str) -> crate::error::Result<()> {
    if !language.levels().iter().any(|l| l == level) {
        return Err(crate::error::Error::Invalid(format!("{level:?} is not a Level for {language:?}")));
    }
    conn.execute(
        "UPDATE language_settings SET level = ?1 WHERE language = ?2",
        [level, language.code()],
    )?;
    Ok(())
}

/// The language's Level label, as prompts get it. A language is opened only once it has one.
pub fn level(conn: &Connection, language: Language) -> crate::error::Result<String> {
    let level: Option<String> =
        conn.query_row("SELECT level FROM language_settings WHERE language = ?1", [language.code()], |r| r.get(0))?;
    level.ok_or_else(|| crate::error::Error::Invalid("pick a Level in Settings first".into()))
}

pub fn set_pinyin(conn: &Connection, language: Language, on: bool) -> Result<()> {
    conn.execute(
        "UPDATE language_settings SET pinyin = ?1 WHERE language = ?2",
        rusqlite::params![on, language.code()],
    )?;
    Ok(())
}

/// A new Daily goal applies from the Study day of `at` on; days before it keep the goal they had.
pub fn set_daily_targets(conn: &Connection, language: Language, daily_goal: u32, new_card_limit: u32, at: &str) -> crate::error::Result<()> {
    if daily_goal == 0 {
        return Err(crate::error::Error::Invalid("the Daily goal must be at least 1".into()));
    }
    conn.execute(
        "UPDATE language_settings SET daily_goal = ?1, new_card_limit = ?2 WHERE language = ?3",
        rusqlite::params![daily_goal, new_card_limit, language.code()],
    )?;
    conn.execute(
        "INSERT INTO daily_goal_log (language, day, daily_goal) VALUES (?1, ?2, ?3)
         ON CONFLICT DO UPDATE SET daily_goal = excluded.daily_goal",
        rusqlite::params![language.code(), crate::cards::day_of(conn, at)?, daily_goal],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn fresh_db_has_defaults_and_no_level_yet() {
        let conn = db::open_in_memory().unwrap();
        let s = get(&conn).unwrap();
        assert_eq!(s.active_language, None, "the Learner picks their first language");
        assert_eq!(s.theme, Theme::System);
        assert_eq!(s.languages.len(), 2);
        for l in &s.languages {
            assert_eq!(l.level, None, "{:?} should ask for its Level on first open", l.language);
            assert!(l.pinyin);
            assert_eq!((l.daily_goal, l.new_card_limit), (50, 10));
        }
    }

    #[test]
    fn settings_survive_reopening_the_db() {
        let path = std::env::temp_dir().join(format!("harness-settings-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let conn = db::open(&path).unwrap();
            set_level(&conn, Language::Nl, "CEFR B1").unwrap();
            set_active_language(&conn, Language::Nl).unwrap();
            set_theme(&conn, Theme::Dark).unwrap();
            set_pinyin(&conn, Language::Zh, false).unwrap();
            set_daily_targets(&conn, Language::Nl, 30, 5, "2026-12-28T09:00:00+01:00").unwrap();
        }
        let s = get(&db::open(&path).unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(s.active_language, Some(Language::Nl));
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(
            s.languages,
            vec![
                LanguageSettings { language: Language::Zh, level: None, pinyin: false, daily_goal: 50, new_card_limit: 10 },
                LanguageSettings { language: Language::Nl, level: Some("CEFR B1".into()), pinyin: true, daily_goal: 30, new_card_limit: 5 },
            ]
        );
    }

    #[test]
    fn level_must_come_from_the_languages_own_scale() {
        let conn = db::open_in_memory().unwrap();
        assert!(set_level(&conn, Language::Zh, "CEFR A1").is_err());
        assert!(set_level(&conn, Language::Nl, "HSK 3.0 band 1").is_err());
        assert!(set_level(&conn, Language::Zh, "HSK 3.0 band 10").is_err());
        set_level(&conn, Language::Zh, "HSK 3.0 band 9").unwrap();
        set_level(&conn, Language::Nl, "CEFR C2").unwrap();
        let s = get(&conn).unwrap();
        assert_eq!(s.languages[0].level.as_deref(), Some("HSK 3.0 band 9"));
        assert_eq!(s.languages[1].level.as_deref(), Some("CEFR C2"));
    }

    #[test]
    fn a_language_cant_be_activated_before_its_level_is_picked() {
        let conn = db::open_in_memory().unwrap();
        assert!(set_active_language(&conn, Language::Nl).is_err());
        assert_eq!(get(&conn).unwrap().active_language, None);

        set_level(&conn, Language::Nl, "CEFR A2").unwrap();
        set_active_language(&conn, Language::Nl).unwrap();
        assert_eq!(get(&conn).unwrap().active_language, Some(Language::Nl));
    }
}
