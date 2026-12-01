//! WandRechner Pro – desktop backend.
//!
//! Replaces the former Next.js API routes + Prisma/Postgres with a local SQLite
//! database. The frontend keeps calling the same `/api/...` paths; they are
//! routed here through the single `api` command.

mod ai;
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
async fn save_binary_file(
    app: tauri::AppHandle,
    filename: String,
    data: Vec<u8>,
) -> Result<(), String> {
    let picked = app
        .dialog()
        .file()
        .set_file_name(&filename)
        .add_filter("PDF-Dokument", &["pdf"])
        .blocking_save_file();
    let Some(file) = picked else { return Ok(()) }; // user cancelled
    let path = file.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    // open the finished PDF right away
    let _ = open_file(&path);
    Ok(())
}

fn open_file(path: &std::path::Path) -> std::io::Result<std::process::Child> {
    #[cfg(target_os = "windows")]
    return std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    return std::process::Command::new("open").arg(path).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    return std::process::Command::new("xdg-open").arg(path).spawn();
}

fn config_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[tauri::command]
fn has_api_key(app: tauri::AppHandle) -> Result<bool, String> {
    Ok(ai::load_key(config_dir(&app)?).is_some())
}

#[tauri::command]
fn set_api_key(app: tauri::AppHandle, key: String) -> Result<(), String> {
    std::fs::write(ai::key_file(config_dir(&app)?), key.trim()).map_err(|e| e.to_string())
}

#[tauri::command]
async fn analyze_image(
    app: tauri::AppHandle,
    kind: String,
    image_base64: String,
    media_type: String,
) -> Result<ai::Detection, String> {
    let key = ai::load_key(config_dir(&app)?).ok_or("AUTH: Kein API-Schlüssel hinterlegt")?;
    ai::detect(&kind, &key, &image_base64, &media_type).await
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
        .invoke_handler(tauri::generate_handler![
            api,
            save_binary_file,
            has_api_key,
            set_api_key,
            analyze_image
        ])
        .run(tauri::generate_context!())
        .expect("error while running WandRechner Pro");
}
