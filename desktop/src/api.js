// fetch()-compatible shim: routes the former Next.js /api/* calls to the Rust backend.
import { invoke } from "@tauri-apps/api/core";

export async function apiFetch(url, options = {}) {
  const method = (options.method || "GET").toUpperCase();
  const body = options.body ? JSON.parse(options.body) : null;
  try {
    const res = await invoke("api", { method, path: url, body });
    return {
      ok: res.status >= 200 && res.status < 300,
      status: res.status,
      json: async () => res.data,
    };
  } catch (err) {
    console.error("[api]", method, url, err);
    return { ok: false, status: 500, json: async () => ({ error: String(err) }) };
  }
}

export async function saveTextFile(filename, content) {
  try {
    await invoke("save_text_file", { filename, content });
  } catch (err) {
    alert("Fehler beim Speichern: " + err);
  }
}
