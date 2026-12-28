mod db;
mod error;
mod langdata;
mod settings;

use rusqlite::Connection;
use settings::{Language, LanguageInfo, Settings, Theme};
use std::sync::Mutex;
use tauri::{Manager, State};

// ponytail: one connection behind a global lock; a pool if commands ever contend.
struct Db(Mutex<Connection>);

type CmdResult<T> = Result<T, String>;

fn with_db<T>(db: &State<Db>, f: impl FnOnce(&Connection) -> error::Result<T>) -> CmdResult<T> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    f(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn languages() -> Vec<LanguageInfo> {
    settings::languages()
}

#[tauri::command]
fn get_settings(db: State<Db>) -> CmdResult<Settings> {
    with_db(&db, |c| Ok(settings::get(c)?))
}

#[tauri::command]
fn set_active_language(db: State<Db>, language: Language) -> CmdResult<()> {
    with_db(&db, |c| settings::set_active_language(c, language))
}

#[tauri::command]
fn set_theme(db: State<Db>, theme: Theme) -> CmdResult<()> {
    with_db(&db, |c| Ok(settings::set_theme(c, theme)?))
}

#[tauri::command]
fn set_level(db: State<Db>, language: Language, level: String) -> CmdResult<()> {
    with_db(&db, |c| settings::set_level(c, language, &level))
}

#[tauri::command]
fn set_pinyin(db: State<Db>, language: Language, on: bool) -> CmdResult<()> {
    with_db(&db, |c| Ok(settings::set_pinyin(c, language, on)?))
}

fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new().commands(tauri_specta::collect_commands![
        languages,
        get_settings,
        set_active_language,
        set_theme,
        set_level,
        set_pinyin,
    ])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    builder
        .export(specta_typescript::Typescript::default(), "../src/bindings.ts")
        .expect("failed to export TypeScript bindings");

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(Db(Mutex::new(db::open(&dir.join("harness.db"))?)));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    /// Regenerates `src/bindings.ts` without launching the app (`cargo test export_bindings`).
    #[test]
    fn export_bindings() {
        super::specta_builder()
            .export(specta_typescript::Typescript::default(), "../src/bindings.ts")
            .unwrap();
    }
}
