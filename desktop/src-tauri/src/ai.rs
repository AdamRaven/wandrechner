//! Wall / window / Balkonfenster / Leibung detection from a photo/plan via the Claude API (raw HTTP – there is no
//! official Rust SDK).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

const MODEL: &str = "claude-opus-5-5";
const API_URL: &str = "https://api.anthropic.com/v1/messages";

const INTRO: &str = "Du hilfst einem Bauarbeiter, die Wandflächen für eine Isolierung zu berechnen. \
Auf dem Bild ist ein Plan, eine Skizze, eine Notiz oder ein Foto mit Maßen.\n\n";

const RULES: &str = "\n\
- Breite und Höhe immer in Metern angeben (cm bzw. mm umrechnen, z.B. 250 cm = 2.5).\n\
- Ist ein Maß nicht lesbar oder fehlt es, setze 0, damit der Nutzer es selbst nachträgt.\n\
- Schreibe in \"note\" einen kurzen deutschen Hinweis, falls etwas unsicher war oder nichts erkennbar ist; sonst einen leeren String.";

fn prompt(kind: &str) -> Result<String, String> {
    let task = match kind {
        "walls" => "Lies alle Wände mit Name, Breite, Höhe und Anzahl aus.\n\
- Mehrere gleiche Wände (z.B. \"2x\" oder \"je\") zu einer Zeile mit passender Anzahl zusammenfassen, sonst Anzahl 1.\n\
- Namen aus dem Bild nehmen (z.B. Raum oder Himmelsrichtung). Steht keiner da, nummerieren: \"Wand 1\", \"Wand 2\", ...\n\
- Nur Wände übernehmen, keine Fenster, Türen oder Böden.",
        "windows" => "Lies alle Fenster mit Name, Breite, Höhe und Anzahl aus. Fenstertüren und Balkontüren zählen als Fenster.\n\
- Breite und Höhe sind die Maße EINES Fensters. Mehrere gleiche Fenster (z.B. \"3x\" oder \"je\") zu einer Zeile mit passender Anzahl zusammenfassen, sonst Anzahl 1.\n\
- Namen aus dem Bild nehmen (z.B. Raum oder Fensterbezeichnung). Steht keiner da, nummerieren: \"Fenster 1\", \"Fenster 2\", ...\n\
- Nur Fenster übernehmen, keine Wände und keine normalen Türen.",
        "balkon" => "Lies alle Balkonfenster bzw. Balkontür-Elemente mit Name, Breite, Höhe, Breite 2, Höhe 2 und Anzahl aus.\n\
- Breite und Höhe = Außenmaß des gesamten Elements (EIN Stück).\n\
- Breite 2 und Höhe 2 = der Teil, der davon abgezogen wird (z.B. das Brüstungsfeld unter dem Fensterteil neben der Tür). Gibt es keinen solchen Teil, setze beide auf 0.\n\
- Mehrere gleiche Elemente (z.B. \"2x\" oder \"je\") zu einer Zeile mit passender Anzahl zusammenfassen, sonst Anzahl 1.\n\
- Namen aus dem Bild nehmen (z.B. Raum). Steht keiner da, nummerieren: \"Balkonfenster 1\", \"Balkonfenster 2\", ...\n\
- Nur Balkonfenster/-türen übernehmen, keine normalen Fenster und keine Wände.",
        "extras" => "Lies alle Fensterleibungen (bzw. Türleibungen) mit Name, Breite, Höhe, Höhe 2 und Anzahl aus.\n\
- Breite = obere/untere Leibung, Höhe = linke Seite, Höhe 2 = rechte Seite. Sind beide Seiten gleich hoch oder ist nur eine Höhe angegeben, setze Höhe 2 auf 0.\n\
- Ist nur die Fenster- bzw. Öffnungsgröße angegeben, nimm deren Breite und Höhe.\n\
- Mehrere gleiche Leibungen (z.B. \"3x\" oder \"je\") zu einer Zeile mit passender Anzahl zusammenfassen, sonst Anzahl 1.\n\
- Namen aus dem Bild nehmen (z.B. Raum oder Fensterbezeichnung). Steht keiner da, nummerieren: \"Leibung 1\", \"Leibung 2\", ...",
        _ => return Err(format!("Unbekannter Typ: {kind}")),
    };
    Ok(format!("{INTRO}{task}{RULES}"))
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Detection {
    pub items: Vec<Value>, // shape follows schema(kind)
    pub note: String,
}

fn schema(kind: &str) -> Value {
    let mut props = json!({
        "name": { "type": "string" },
        "width": { "type": "number" },
        "height": { "type": "number" },
        "count": { "type": "integer" }
    });
    let mut required = vec!["name", "width", "height", "count"];
    if kind == "extras" || kind == "balkon" {
        props["height2"] = json!({ "type": "number" });
        required.push("height2");
    }
    if kind == "balkon" {
        props["width2"] = json!({ "type": "number" });
        required.push("width2");
    }
    json!({
        "type": "object",
        "properties": {
            "items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": props,
                    "required": required,
                    "additionalProperties": false
                }
            },
            "note": { "type": "string" }
        },
        "required": ["items", "note"],
        "additionalProperties": false
    })
}

pub fn key_file(config_dir: PathBuf) -> PathBuf {
    config_dir.join("anthropic_api_key.txt")
}

pub fn load_key(config_dir: PathBuf) -> Option<String> {
    std::fs::read_to_string(key_file(config_dir))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("ANTHROPIC_API_KEY").ok().filter(|s| !s.is_empty()))
}

pub async fn detect(kind: &str, api_key: &str, image_base64: &str, media_type: &str) -> Result<Detection, String> {
    let prompt = prompt(kind)?;
    let body = json!({
        "model": MODEL,
        "max_tokens": 16000,
        "fallbacks": "default",
        "output_config": {
            "effort": "medium",
            "format": { "type": "json_schema", "schema": schema(kind) }
        },
        "messages": [{
            "role": "user",
            "content": [
                { "type": "image", "source": { "type": "base64", "media_type": media_type, "data": image_base64 } },
                { "type": "text", "text": prompt }
            ]
        }]
    });

    let res = reqwest::Client::new()
        .post(API_URL)
        .header("x-api-key", api_key)
        .header("anthropic-version", "2026-10-21")
        .header("anthropic-beta", "server-side-fallback-2026-07-01")
        .header("content-type", "application/json")
        .timeout(std::time::Duration::from_secs(300))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Keine Verbindung zur KI möglich: {e}"))?;

    let status = res.status();
    let data: Value = res.json().await.map_err(|e| format!("Ungültige Antwort: {e}"))?;
    if !status.is_success() {
        let msg = data["error"]["message"].as_str().unwrap_or("unbekannter Fehler");
        return Err(match status.as_u16() {
            401 | 403 => format!("AUTH: API-Schlüssel ungültig ({msg})"),
            429 => "Zu viele Anfragen – bitte kurz warten und erneut versuchen.".into(),
            _ => format!("KI-Fehler {status}: {msg}"),
        });
    }

    match data["stop_reason"].as_str() {
        Some("refusal") => return Err("Die KI hat dieses Bild abgelehnt.".into()),
        Some("max_tokens") => return Err("Die Antwort der KI war zu lang – bitte ein kleineres Bild probieren.".into()),
        _ => {}
    }

    let text = data["content"]
        .as_array()
        .and_then(|blocks| blocks.iter().find(|b| b["type"] == "text"))
        .and_then(|b| b["text"].as_str())
        .ok_or("Die KI hat keine Daten geliefert.")?;

    serde_json::from_str(text).map_err(|e| format!("Antwort der KI nicht lesbar: {e}"))
}
