import { useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { apiFetch } from "../api";

// Shrinks the photo (phones produce >5 MB images) and returns base64 JPEG.
function imageToBase64(file, maxSide = 1568) {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      const scale = Math.min(1, maxSide / Math.max(img.width, img.height));
      const canvas = document.createElement("canvas");
      canvas.width = Math.round(img.width * scale);
      canvas.height = Math.round(img.height * scale);
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      URL.revokeObjectURL(url);
      resolve(canvas.toDataURL("image/jpeg", 0.9).split(",")[1]);
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error("Bild konnte nicht gelesen werden"));
    };
    img.src = url;
  });
}

const KINDS = {
  walls: {
    one: "Wandzeile",
    many: "Wandzeilen",
    none: "Keine Wände im Bild erkannt.",
    title: "Wände automatisch aus einem Foto oder Plan auslesen",
    color: "text-blue-600 hover:bg-blue-50",
    spinner: "border-blue-600",
  },
  windows: {
    one: "Fensterzeile",
    many: "Fensterzeilen",
    none: "Keine Fenster im Bild erkannt.",
    title: "Fenster automatisch aus einem Foto oder Plan auslesen",
    color: "text-amber-600 hover:bg-amber-50",
    spinner: "border-amber-600",
  },
  balkon: {
    endpoint: "windows",
    one: "Balkonfensterzeile",
    many: "Balkonfensterzeilen",
    none: "Keine Balkonfenster im Bild erkannt.",
    title: "Balkonfenster automatisch aus einem Foto oder Plan auslesen",
    color: "text-cyan-600 hover:bg-cyan-50",
    spinner: "border-cyan-600",
    // Breite 2 / Höhe 2 = 0 means "nothing subtracted" -> stored empty.
    prepare: (item) => ({
      ...item,
      type: "balkon",
      width2: item.width2 || null,
      height2: item.height2 || null,
    }),
  },
  extras: {
    one: "Leibungszeile",
    many: "Leibungszeilen",
    none: "Keine Leibungen im Bild erkannt.",
    title: "Leibungen automatisch aus einem Foto oder Plan auslesen",
    color: "text-emerald-600 hover:bg-emerald-50",
    spinner: "border-emerald-600",
    // Höhe 2 = 0 means "not given" -> stored empty, calculation uses Höhe.
    prepare: (item, extraType) => ({
      ...item,
      type: extraType || "leibung",
      height2: item.height2 || null,
    }),
  },
};

// kind: "walls" | "windows" | "balkon" | "extras"
// extraType (only for kind="extras"): "leibung" | "leibung_gross" – which Leibung table to fill.
export default function ImageImport({ kind, extraType, pageId, onDone }) {
  const k = KINDS[kind];
  const fileInput = useRef(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState(null); // { type: "error" | "info", text }
  const [showKeyModal, setShowKeyModal] = useState(false);
  const [apiKey, setApiKey] = useState("");

  const start = async () => {
    setMessage(null);
    const hasKey = await invoke("has_api_key").catch(() => false);
    if (!hasKey) {
      setShowKeyModal(true);
      return;
    }
    fileInput.current?.click();
  };

  const saveKey = async (e) => {
    e.preventDefault();
    await invoke("set_api_key", { key: apiKey });
    setApiKey("");
    setShowKeyModal(false);
    fileInput.current?.click();
  };

  const handleFile = async (e) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    setBusy(true);
    setMessage(null);
    try {
      const imageBase64 = await imageToBase64(file);
      const result = await invoke("analyze_image", {
        kind,
        imageBase64,
        mediaType: "image/jpeg",
      });
      for (const item of result.items) {
        await apiFetch(`/api/pages/${pageId}/${k.endpoint || kind}`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(k.prepare ? k.prepare(item, extraType) : item),
        });
      }
      const n = result.items.length;
      if (n === 0) {
        setMessage({ type: "error", text: result.note || k.none });
      } else {
        const text = `${n} ${n !== 1 ? k.many : k.one} aus dem Bild übernommen – bitte kurz prüfen.`;
        setMessage({ type: "info", text: result.note ? `${text} ${result.note}` : text });
      }
      onDone();
    } catch (err) {
      const text = String(err?.message ?? err);
      if (text.startsWith("AUTH:")) {
        setMessage({ type: "error", text: text.slice(5).trim() });
        setShowKeyModal(true);
      } else {
        setMessage({ type: "error", text });
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <button
        onClick={start}
        disabled={busy}
        className={`flex items-center gap-1 px-3 py-1.5 text-sm ${k.color} rounded-lg transition cursor-pointer disabled:opacity-60 disabled:cursor-wait`}
        title={k.title}
      >
        {busy ? (
          <div className={`animate-spin h-4 w-4 border-2 ${k.spinner} border-t-transparent rounded-full`} />
        ) : (
          <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z"
            />
          </svg>
        )}
        <span className="hidden sm:inline">{busy ? "Bild wird gelesen…" : "Aus Bild"}</span>
      </button>
      <input ref={fileInput} type="file" accept="image/*" className="hidden" onChange={handleFile} />

      {message && (
        <div className="fixed bottom-4 left-1/2 -translate-x-1/2 z-40 w-[calc(100%-2rem)] max-w-lg">
          <div
            className={`flex items-start gap-3 px-4 py-3 rounded-xl shadow-lg border text-sm ${
              message.type === "error"
                ? "bg-red-50 border-red-200 text-red-700"
                : "bg-green-50 border-green-200 text-green-800"
            }`}
          >
            <span className="flex-1">{message.text}</span>
            <button onClick={() => setMessage(null)} className="opacity-60 hover:opacity-100 cursor-pointer">
              ✕
            </button>
          </div>
        </div>
      )}

      {showKeyModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
          <div
            className="absolute inset-0 bg-black/40 backdrop-blur-sm"
            onClick={() => setShowKeyModal(false)}
          />
          <div className="relative bg-white rounded-2xl shadow-2xl w-full max-w-md p-6">
            <h3 className="text-xl font-bold text-gray-900 mb-2">KI-Schlüssel</h3>
            <p className="text-sm text-gray-500 mb-4">
              Zum Auslesen von Bildern wird ein Anthropic API-Schlüssel benötigt. Er wird nur auf
              diesem PC gespeichert.
            </p>
            <form onSubmit={saveKey} className="space-y-4">
              <input
                type="password"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                required
                autoFocus
                className="w-full px-4 py-3 rounded-xl border border-gray-200 focus:border-blue-500 focus:ring-2 focus:ring-blue-200 outline-none transition"
                placeholder="sk-ant-..."
              />
              <div className="flex gap-3">
                <button
                  type="button"
                  onClick={() => setShowKeyModal(false)}
                  className="flex-1 py-3 px-4 bg-gray-100 hover:bg-gray-200 text-gray-700 font-medium rounded-xl transition cursor-pointer"
                >
                  Abbrechen
                </button>
                <button
                  type="submit"
                  className="flex-1 py-3 px-4 bg-blue-600 hover:bg-blue-700 text-white font-medium rounded-xl transition cursor-pointer"
                >
                  Speichern
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </>
  );
}
