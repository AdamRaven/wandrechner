//! WandRechner Pro – desktop backend.
//!
//! Replaces the former Next.js API routes + Prisma/Postgres with a local SQLite
//! database. The frontend keeps calling the same `/api/...` paths; they are
//! routed here through the single `api` command.

mod db;

use serde::Serialize;
use serde_json::Value;
use std::sync::Mutex;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

pub struct AppState {
    pub conn: Mutex<rusqlite::Connection>,
}

#[derive(Serialize)]
pub struct ApiResponse {
    pub status: u16,
    pub data: Value,
}

#[tauri::command]
fn api(
    state: tauri::State<'_, AppState>,
    method: String,
    path: String,
    body: Option<Value>,
) -> ApiResponse {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let body = body.unwrap_or(Value::Null);
    match db::route(&conn, &method, &path, &body) {
        Ok((status, data)) => ApiResponse { status, data },
        Err(e) => {
            eprintln!("[api] {method} {path}: {e}");
            ApiResponse {
                status: 500,
                data: serde_json::json!({ "error": e.to_string() }),
            }
        }
    }
}

#[tauri::command]
async fn save_text_file(
    app: tauri::AppHandle,
    filename: String,
    content: String,
) -> Result<(), String> {
    let picked = app
        .dialog()
        .file()
        .set_file_name(&filename)
        .add_filter("Textdatei", &["txt"])
        .blocking_save_file();
    let Some(file) = picked else { return Ok(()) }; // user cancelled
    let path = file.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, content).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open(&dir.join("wandrechner.db"))?;
            app.manage(AppState { conn: Mutex::new(conn) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api, save_text_file])
        .run(tauri::generate_context!())
        .expect("error while running WandRechner Pro");
}
