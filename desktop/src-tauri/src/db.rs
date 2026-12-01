//! SQLite storage and the `/api/...` routes (ported 1:1 from the Next.js routes).

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde_json::{json, Value};
use std::path::Path;

type Res = rusqlite::Result<(u16, Value)>;

const SCHEMA: &str = r#"
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS project (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, date TEXT NOT NULL, created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS page (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, "order" INTEGER NOT NULL DEFAULT 0,
  project_id TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS wall (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, width REAL NOT NULL, height REAL NOT NULL,
  count INTEGER NOT NULL DEFAULT 1,
  page_id TEXT NOT NULL REFERENCES page(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS window (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, manual_area REAL, width REAL NOT NULL,
  height REAL NOT NULL, count INTEGER NOT NULL DEFAULT 1,
  type TEXT NOT NULL DEFAULT 'standard', width2 REAL, height2 REAL,
  page_id TEXT NOT NULL REFERENCES page(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS extra (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, type TEXT NOT NULL DEFAULT 'standard',
  width REAL, height REAL, height2 REAL, count INTEGER NOT NULL DEFAULT 1,
  page_id TEXT NOT NULL REFERENCES page(id) ON DELETE CASCADE
);
"#;

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(SCHEMA)?;
    migrate(&conn)?;
    Ok(conn)
}

/// Adds columns introduced after the first release to existing databases.
fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let cols: Vec<String> = conn
        .prepare("SELECT name FROM pragma_table_info('window')")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for (col, def) in [
        ("type", "TEXT NOT NULL DEFAULT 'standard'"),
        ("width2", "REAL"),
        ("height2", "REAL"),
    ] {
        if !cols.iter().any(|c| c == col) {
            conn.execute_batch(&format!("ALTER TABLE window ADD COLUMN {col} {def}"))?;
        }
    }
    Ok(())
}

fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

fn now_iso() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

/// Mirrors `new Date(date).toISOString()` for the values the UI sends.
fn normalize_date(s: &str) -> String {
    if let Ok(d) = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return format!("{d}T00:00:00.000Z");
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
        return dt
            .with_timezone(&chrono::Utc)
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string();
    }
    s.to_string()
}

// ---- JS-compatible parsing (parseFloat / parseInt semantics) ----

fn leading_number(s: &str, allow_fraction: bool) -> Option<f64> {
    let s = s.trim_start();
    let mut end = 0;
    let mut best = None;
    for (i, c) in s.char_indices() {
        let ok = c.is_ascii_digit()
            || (i == 0 && (c == '-' || c == '+'))
            || (allow_fraction && (c == '.' || c == 'e' || c == 'E' || c == '-' || c == '+'));
        if !ok {
            break;
        }
        end = i + c.len_utf8();
        if let Ok(v) = s[..end].parse::<f64>() {
            best = Some(v);
        }
    }
    let _ = end;
    best
}

/// `parseFloat(v)`; returns None for NaN.
fn js_float(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => leading_number(s, true),
        _ => None,
    }
}

/// `parseInt(v) || 1`
fn js_count(v: &Value) -> i64 {
    let n = match v {
        Value::Number(n) => n.as_f64().map(|f| f.trunc() as i64),
        Value::String(s) => leading_number(s, false).map(|f| f as i64),
        _ => None,
    };
    match n {
        Some(0) | None => 1,
        Some(n) => n,
    }
}

/// `v != null ? parseFloat(v) : null` (NaN stored as null)
fn opt_float(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { js_float(v) }
}

/// `v != null && v !== "" ? parseFloat(v) : null`
fn manual_area(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::String(s) if s.is_empty() => None,
        _ => js_float(v),
    }
}

fn str_or<'a>(v: &'a Value, fallback: &'a str) -> &'a str {
    match v.as_str() {
        Some(s) if !s.is_empty() => s,
        _ => fallback,
    }
}

fn not_found(msg: &str) -> (u16, Value) {
    (404, json!({ "error": msg }))
}

// ---- Row -> JSON ----

fn project_json(r: &Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
        "date": r.get::<_, String>(2)?, "createdAt": r.get::<_, String>(3)?,
    }))
}
fn page_json(r: &Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
        "order": r.get::<_, i64>(2)?, "projectId": r.get::<_, String>(3)?,
    }))
}
fn wall_json(r: &Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
        "width": r.get::<_, f64>(2)?, "height": r.get::<_, f64>(3)?,
        "count": r.get::<_, i64>(4)?, "pageId": r.get::<_, String>(5)?,
    }))
}
fn window_json(r: &Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
        "manualArea": r.get::<_, Option<f64>>(2)?,
        "width": r.get::<_, f64>(3)?, "height": r.get::<_, f64>(4)?,
        "count": r.get::<_, i64>(5)?, "pageId": r.get::<_, String>(6)?,
        "type": r.get::<_, String>(7)?,
        "width2": r.get::<_, Option<f64>>(8)?, "height2": r.get::<_, Option<f64>>(9)?,
    }))
}
fn extra_json(r: &Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
        "type": r.get::<_, String>(2)?,
        "width": r.get::<_, Option<f64>>(3)?, "height": r.get::<_, Option<f64>>(4)?,
        "height2": r.get::<_, Option<f64>>(5)?,
        "count": r.get::<_, i64>(6)?, "pageId": r.get::<_, String>(7)?,
    }))
}

const PROJECT_COLS: &str = "id, name, date, created_at";
const PAGE_COLS: &str = r#"id, name, "order", project_id"#;
const WALL_COLS: &str = "id, name, width, height, count, page_id";
const WINDOW_COLS: &str = "id, name, manual_area, width, height, count, page_id, type, width2, height2";
const EXTRA_COLS: &str = "id, name, type, width, height, height2, count, page_id";

fn get_one(
    conn: &Connection,
    table: &str,
    cols: &str,
    id: &str,
    f: fn(&Row) -> rusqlite::Result<Value>,
) -> rusqlite::Result<Option<Value>> {
    conn.query_row(&format!("SELECT {cols} FROM \"{table}\" WHERE id = ?1"), [id], f)
        .optional()
}

fn list(
    conn: &Connection,
    sql: &str,
    arg: &str,
    f: fn(&Row) -> rusqlite::Result<Value>,
) -> rusqlite::Result<Vec<Value>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([arg], f)?;
    rows.collect()
}

fn children(conn: &Connection, page_id: &str) -> rusqlite::Result<(Value, Value, Value)> {
    let walls = list(conn, &format!("SELECT {WALL_COLS} FROM wall WHERE page_id = ?1 ORDER BY rowid"), page_id, wall_json)?;
    let windows = list(conn, &format!("SELECT {WINDOW_COLS} FROM window WHERE page_id = ?1 ORDER BY rowid"), page_id, window_json)?;
    let extras = list(conn, &format!("SELECT {EXTRA_COLS} FROM extra WHERE page_id = ?1 ORDER BY rowid"), page_id, extra_json)?;
    Ok((walls.into(), windows.into(), extras.into()))
}

fn delete(conn: &Connection, table: &str, id: &str, msg: &str, missing: &str) -> Res {
    let n = conn.execute(&format!("DELETE FROM \"{table}\" WHERE id = ?1"), [id])?;
    Ok(if n == 0 { not_found(missing) } else { (200, json!({ "message": msg })) })
}

// ---- Router ----

pub fn route(conn: &Connection, method: &str, path: &str, b: &Value) -> Res {
    let path = path.split('?').next().unwrap_or("");
    let seg: Vec<&str> = path.trim_matches('/').split('/').collect();
    match (method, seg.as_slice()) {
        // /api/projects
        ("GET", ["api", "projects"]) => {
            let mut stmt = conn.prepare(&format!(
                "SELECT {PROJECT_COLS} FROM project ORDER BY created_at DESC, rowid DESC"
            ))?;
            let rows: Vec<Value> = stmt.query_map([], project_json)?.collect::<Result<_, _>>()?;
            Ok((200, rows.into()))
        }
        ("POST", ["api", "projects"]) => {
            let name = b["name"].as_str().unwrap_or("");
            let date = b["date"].as_str().unwrap_or("");
            if name.is_empty() || date.is_empty() {
                return Ok((400, json!({ "error": "Name und Datum erforderlich" })));
            }
            let id = new_id();
            conn.execute(
                "INSERT INTO project (id, name, date, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![id, name, normalize_date(date), now_iso()],
            )?;
            Ok((201, get_one(conn, "project", PROJECT_COLS, &id, project_json)?.unwrap()))
        }

        // /api/projects/:id
        ("GET", ["api", "projects", id]) => {
            let Some(mut project) = get_one(conn, "project", PROJECT_COLS, id, project_json)? else {
                return Ok(not_found("Projekt nicht gefunden"));
            };
            let mut pages = list(
                conn,
                &format!("SELECT {PAGE_COLS} FROM page WHERE project_id = ?1 ORDER BY \"order\" ASC, rowid ASC"),
                id,
                page_json,
            )?;
            for page in pages.iter_mut() {
                let pid = page["id"].as_str().unwrap_or_default().to_string();
                let (walls, windows, extras) = children(conn, &pid)?;
                page["walls"] = walls;
                page["windows"] = windows;
                page["extras"] = extras;
            }
            project["pages"] = pages.into();
            Ok((200, project))
        }
        ("DELETE", ["api", "projects", id]) => {
            delete(conn, "project", id, "Projekt gelöscht", "Projekt nicht gefunden")
        }

        // /api/projects/:id/pages
        ("POST", ["api", "projects", id, "pages"]) => {
            let name = b["name"].as_str().unwrap_or("");
            if name.is_empty() {
                return Ok((400, json!({ "error": "Name erforderlich" })));
            }
            if get_one(conn, "project", PROJECT_COLS, id, project_json)?.is_none() {
                return Ok(not_found("Projekt nicht gefunden"));
            }
            let order: i64 =
                conn.query_row("SELECT COUNT(*) FROM page WHERE project_id = ?1", [id], |r| r.get(0))?;
            let pid = new_id();
            conn.execute(
                r#"INSERT INTO page (id, name, "order", project_id) VALUES (?1, ?2, ?3, ?4)"#,
                params![pid, name, order, id],
            )?;
            let mut page = get_one(conn, "page", PAGE_COLS, &pid, page_json)?.unwrap();
            page["walls"] = json!([]);
            page["windows"] = json!([]);
            page["extras"] = json!([]);
            Ok((201, page))
        }

        // /api/pages/:pageId
        ("PUT", ["api", "pages", pid]) => {
            let n = conn.execute(
                "UPDATE page SET name = COALESCE(?1, name) WHERE id = ?2",
                params![b["name"].as_str(), pid],
            )?;
            if n == 0 {
                return Ok(not_found("Seite nicht gefunden"));
            }
            Ok((200, get_one(conn, "page", PAGE_COLS, pid, page_json)?.unwrap()))
        }
        ("DELETE", ["api", "pages", pid]) => {
            delete(conn, "page", pid, "Seite gelöscht", "Seite nicht gefunden")
        }

        // /api/pages/:pageId/walls|windows|extras
        ("POST", ["api", "pages", pid, kind]) => {
            if get_one(conn, "page", PAGE_COLS, pid, page_json)?.is_none() {
                return Ok(not_found("Seite nicht gefunden"));
            }
            let id = new_id();
            match *kind {
                "walls" => {
                    conn.execute(
                        "INSERT INTO wall (id, name, width, height, count, page_id) VALUES (?1,?2,?3,?4,?5,?6)",
                        params![
                            id,
                            str_or(&b["name"], "Wand"),
                            js_float(&b["width"]).unwrap_or(0.0),
                            js_float(&b["height"]).unwrap_or(0.0),
                            js_count(&b["count"]),
                            pid
                        ],
                    )?;
                    Ok((201, get_one(conn, "wall", WALL_COLS, &id, wall_json)?.unwrap()))
                }
                "windows" => {
                    conn.execute(
                        "INSERT INTO window (id, name, manual_area, width, height, count, page_id, type, width2, height2) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                        params![
                            id,
                            str_or(&b["name"], "Fenster"),
                            manual_area(&b["manualArea"]),
                            js_float(&b["width"]).unwrap_or(0.0),
                            js_float(&b["height"]).unwrap_or(0.0),
                            js_count(&b["count"]),
                            pid,
                            str_or(&b["type"], "standard"),
                            opt_float(&b["width2"]),
                            opt_float(&b["height2"])
                        ],
                    )?;
                    Ok((201, get_one(conn, "window", WINDOW_COLS, &id, window_json)?.unwrap()))
                }
                "extras" => {
                    conn.execute(
                        "INSERT INTO extra (id, name, type, width, height, height2, count, page_id) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![
                            id,
                            str_or(&b["name"], "Neuer Eintrag"),
                            str_or(&b["type"], "standard"),
                            opt_float(&b["width"]),
                            opt_float(&b["height"]),
                            opt_float(&b["height2"]),
                            js_count(&b["count"]),
                            pid
                        ],
                    )?;
                    Ok((201, get_one(conn, "extra", EXTRA_COLS, &id, extra_json)?.unwrap()))
                }
                _ => Ok(not_found("Route nicht gefunden")),
            }
        }

        // /api/walls/:id
        ("PUT", ["api", "walls", id]) => {
            let n = conn.execute(
                "UPDATE wall SET name = COALESCE(?1, name), width = ?2, height = ?3, count = ?4 WHERE id = ?5",
                params![
                    b["name"].as_str(),
                    js_float(&b["width"]).unwrap_or(0.0),
                    js_float(&b["height"]).unwrap_or(0.0),
                    js_count(&b["count"]),
                    id
                ],
            )?;
            if n == 0 {
                return Ok(not_found("Wand nicht gefunden"));
            }
            Ok((200, get_one(conn, "wall", WALL_COLS, id, wall_json)?.unwrap()))
        }
        ("DELETE", ["api", "walls", id]) => delete(conn, "wall", id, "Wand gelöscht", "Wand nicht gefunden"),

        // /api/windows/:id
        ("PUT", ["api", "windows", id]) => {
            let n = conn.execute(
                "UPDATE window SET name = COALESCE(?1, name), manual_area = ?2, width = ?3, height = ?4, count = ?5, type = ?6, width2 = ?7, height2 = ?8 WHERE id = ?9",
                params![
                    b["name"].as_str(),
                    manual_area(&b["manualArea"]),
                    js_float(&b["width"]).unwrap_or(0.0),
                    js_float(&b["height"]).unwrap_or(0.0),
                    js_count(&b["count"]),
                    str_or(&b["type"], "standard"),
                    opt_float(&b["width2"]),
                    opt_float(&b["height2"]),
                    id
                ],
            )?;
            if n == 0 {
                return Ok(not_found("Fenster nicht gefunden"));
            }
            Ok((200, get_one(conn, "window", WINDOW_COLS, id, window_json)?.unwrap()))
        }
        ("DELETE", ["api", "windows", id]) => {
            delete(conn, "window", id, "Fenster gelöscht", "Fenster nicht gefunden")
        }

        // /api/extras/:id
        ("PUT", ["api", "extras", id]) => {
            let n = conn.execute(
                "UPDATE extra SET name = COALESCE(?1, name), type = ?2, width = ?3, height = ?4, height2 = ?5, count = ?6 WHERE id = ?7",
                params![
                    b["name"].as_str(),
                    str_or(&b["type"], "standard"),
                    opt_float(&b["width"]),
                    opt_float(&b["height"]),
                    opt_float(&b["height2"]),
                    js_count(&b["count"]),
                    id
                ],
            )?;
            if n == 0 {
                return Ok(not_found("Eintrag nicht gefunden"));
            }
            Ok((200, get_one(conn, "extra", EXTRA_COLS, id, extra_json)?.unwrap()))
        }
        ("DELETE", ["api", "extras", id]) => {
            delete(conn, "extra", id, "Eintrag gelöscht", "Eintrag nicht gefunden")
        }

        _ => Ok(not_found("Route nicht gefunden")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(SCHEMA).unwrap();
        c
    }

    #[test]
    fn balkon_window_and_migration() {
        let c = Connection::open_in_memory().unwrap();
        // simulate a database from the first release (no type/width2/height2)
        c.execute_batch(&SCHEMA.replace(
            "  type TEXT NOT NULL DEFAULT 'standard', width2 REAL, height2 REAL,\n",
            "",
        ))
        .unwrap();
        migrate(&c).unwrap();
        migrate(&c).unwrap(); // idempotent
        let (_, p) = route(&c, "POST", "/api/projects", &json!({"name": "B", "date": "2026-12-01"})).unwrap();
        let (_, page) = route(&c, "POST", &format!("/api/projects/{}/pages", p["id"].as_str().unwrap()), &json!({"name": "EG"})).unwrap();
        let pid = page["id"].as_str().unwrap();
        let (s, w) = route(&c, "POST", &format!("/api/pages/{pid}/windows"), &json!({"name": "Balkon", "type": "balkon", "width": 3, "height": 2.4, "width2": 1, "height2": 1.4, "count": 1})).unwrap();
        assert_eq!(s, 201);
        assert_eq!(w["type"], "balkon");
        assert_eq!(w["height2"].as_f64(), Some(1.4));
        let wid = w["id"].as_str().unwrap();
        let (_, w) = route(&c, "PUT", &format!("/api/windows/{wid}"), &json!({"name": "Balkon", "type": "balkon", "width": 3, "height": 2.4, "width2": null, "height2": 1.4, "count": 2})).unwrap();
        assert_eq!(w["width2"], Value::Null);
        assert_eq!(w["count"], 2);
    }

    #[test]
    fn js_parsing() {
        assert_eq!(js_float(&json!("2.5m")), Some(2.5));
        assert_eq!(js_float(&json!("")), None);
        assert_eq!(js_float(&json!(3)), Some(3.0));
        assert_eq!(js_count(&json!("")), 1);
        assert_eq!(js_count(&json!("4")), 4);
        assert_eq!(js_count(&json!(2.9)), 2);
        assert_eq!(manual_area(&json!("")), None);
        assert_eq!(normalize_date("2026-12-01"), "2026-12-01T00:00:00.000Z");
    }

    #[test]
    fn full_flow_and_cascade() {
        let c = mem();
        let (s, p) = route(&c, "POST", "/api/projects", &json!({"name": "Bau", "date": "2026-12-01"})).unwrap();
        assert_eq!(s, 201);
        let pid = p["id"].as_str().unwrap().to_string();
        assert_eq!(route(&c, "POST", "/api/projects", &json!({"name": ""})).unwrap().0, 400);

        let (_, page) = route(&c, "POST", &format!("/api/projects/{pid}/pages"), &json!({"name": "EG"})).unwrap();
        let page_id = page["id"].as_str().unwrap().to_string();
        let (_, wall) = route(&c, "POST", &format!("/api/pages/{page_id}/walls"), &json!({"name": "", "width": "4", "height": 2.5, "count": "2"})).unwrap();
        assert_eq!(wall["name"], "Wand");
        assert_eq!(wall["count"], 2);
        route(&c, "POST", &format!("/api/pages/{page_id}/windows"), &json!({"name": "F1", "manualArea": "", "width": 2, "height": 1.5, "count": 1})).unwrap();
        route(&c, "POST", &format!("/api/pages/{page_id}/extras"), &json!({"name": "L", "type": "leibung", "width": 1, "height": 2, "height2": null, "count": 1})).unwrap();

        let wid = wall["id"].as_str().unwrap();
        let (s, w) = route(&c, "PUT", &format!("/api/walls/{wid}"), &json!({"name": "Nord", "width": 5, "height": 3, "count": 1})).unwrap();
        assert_eq!((s, w["width"].as_f64()), (200, Some(5.0)));

        let (_, full) = route(&c, "GET", &format!("/api/projects/{pid}"), &Value::Null).unwrap();
        let pg = &full["pages"][0];
        assert_eq!(pg["walls"].as_array().unwrap().len(), 1);
        assert_eq!(pg["windows"][0]["manualArea"], Value::Null);
        assert_eq!(pg["windows"][0]["type"], "standard");
        assert_eq!(pg["extras"][0]["height2"], Value::Null);

        route(&c, "DELETE", &format!("/api/projects/{pid}"), &Value::Null).unwrap();
        let n: i64 = c.query_row("SELECT COUNT(*) FROM wall", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
        let (_, all) = route(&c, "GET", "/api/projects", &Value::Null).unwrap();
        assert_eq!(all.as_array().unwrap().len(), 0);
    }
}
