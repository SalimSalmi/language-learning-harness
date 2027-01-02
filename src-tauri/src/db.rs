//! The app DB: one SQLite file in the app data dir, migrated on open.

use rusqlite::Connection;
use std::path::Path;

/// Plain SQL migrations, applied in order. `PRAGMA user_version` holds how many have run.
/// Append only: never edit or reorder a migration that has shipped.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_settings.sql"),
    include_str!("../migrations/0002_cards.sql"),
    include_str!("../migrations/0003_extras.sql"),
    include_str!("../migrations/0004_daily_goal_log.sql"),
    include_str!("../migrations/0005_queue_cleared.sql"),
    include_str!("../migrations/0006_providers.sql"),
    include_str!("../migrations/0007_conversations.sql"),
    include_str!("../migrations/0008_lazy_starter.sql"),
    include_str!("../migrations/0009_evaluator.sql"),
];

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    migrate(Connection::open(path)?)
}

#[cfg(test)]
pub fn open_in_memory() -> rusqlite::Result<Connection> {
    migrate(Connection::open_in_memory()?)
}

fn migrate(mut conn: Connection) -> rusqlite::Result<Connection> {
    conn.pragma_update(None, "foreign_keys", true)?;
    let done: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(done as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as i64 + 1)?;
        tx.commit()?;
    }
    Ok(conn)
}
