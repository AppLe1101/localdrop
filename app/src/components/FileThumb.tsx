import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type { FilePreview } from "../types";

type Cat = "image" | "video" | "audio" | "archive" | "pdf" | "doc" | "sheet" | "slides" | "code" | "text" | "app" | "other";
const EXT: Record<Exclude<Cat, "other">, string[]> = {
  image: ["png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "svg", "tiff", "raw"],
  video: ["mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv"],
  audio: ["mp3", "wav", "flac", "m4a", "aac", "ogg", "opus"],
  archive: ["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "dmg", "iso"],
  pdf: ["pdf"],
  doc: ["doc", "docx", "odt", "rtf", "pages"],
  sheet: ["xls", "xlsx", "ods", "csv", "numbers"],
  slides: ["ppt", "pptx", "odp", "key"],
  code: ["rs", "js", "ts", "tsx", "jsx", "py", "c", "cpp", "h", "java", "go", "html", "css", "sh", "sql", "kt", "swift", "json", "xml", "yaml", "yml", "toml"],
  text: ["txt", "md", "log", "ini"],
  app: ["exe", "msi", "apk", "app", "deb", "rpm", "appimage"],
};
const TINT: Record<Cat, string> = {
  image: "#30D158", video: "#FF453A", audio: "#FF9F0A", archive: "#B07CFF", pdf: "#FF453A", doc: "#0A84FF",
  sheet: "#30D158", slides: "#FF9F0A", code: "#5AC8FA", text: "#8E8E93", app: "#64D2FF", other: "#8E8E93",
};

const FOLDER = <><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/></>;
const FILE = <><path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/></>;
const SHAPE: Record<Cat, ReactNode> = {
  image: <><rect x="3" y="3" width="18" height="18" rx="4" /><circle cx="9" cy="9" r="2" /><path d="m21 15-3.1-3.1a2 2 0 0 0-2.8 0L6 21" /></>,
  video: <><rect x="2" y="4" width="20" height="16" rx="5" /><path d="m10 9 5 3-5 3z" /></>,
  audio: <><path d="M9 18V5l12-2v13" /><circle cx="6" cy="18" r="3" /><circle cx="18" cy="16" r="3" /></>,
  archive: <><rect x="3" y="3" width="18" height="5" rx="1" /><path d="M5 8v11a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8M10 12h4" /></>,
  pdf: <>{FILE}<path d="M8 13h8M8 17h5" /></>,
  doc: <>{FILE}<path d="M8 13h8M8 17h6" /></>,
  sheet: <>{FILE}<path d="M8 13h8M8 17h8M12 11v8" /></>,
  slides: <>{FILE}<rect x="8" y="12" width="8" height="5" /></>,
  code: <>{FILE}<path d="m10 13-2 2 2 2M14 13l2 2-2 2" /></>,
  text: <>{FILE}<path d="M8 13h8M8 17h8" /></>,
  app: <><rect width="20" height="16" x="2" y="4" rx="2"/><path d="M6 8h.01"/><path d="M10 8h.01"/><path d="M14 8h.01"/></>,
  other: FOLDER,
};

export const extOf = (n: string) => (n.includes(".") ? n.split(".").pop()!.toLowerCase() : "");
export const catOf = (name: string): Cat =>
  ((Object.keys(EXT) as Exclude<Cat, "other">[]).find((c) => EXT[c].includes(extOf(name))) ?? "other") as Cat;

export function FileIcon({ name, size = 40 }: { name: string; size?: number }) {
  const c = catOf(name);
  return (
    <span className="fileicon" style={{ width: size, height: size, color: TINT[c], background: TINT[c] + "26" }}>
      <svg width={size * 0.5} height={size * 0.5} viewBox="0 0 24 24" fill="none" stroke="currentColor"
        strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden>{SHAPE[c]}</svg>
    </span>
  );
}

const cache = new Map<string, FilePreview>();
export function useFilePreview(path: string | null | undefined, big = false) {
  const key = `${big ? "b" : "s"}:${path}`;
  const [v, setV] = useState<FilePreview | null>(path ? cache.get(key) ?? null : null);
  useEffect(() => {
    if (!path) return;
    const hit = cache.get(key);
    if (hit) { setV(hit); return; }
    let alive = true;
    invoke<FilePreview>("file_preview", { path, big })
      .then((r) => { cache.set(key, r); if (alive) setV(r); })
      .catch(() => alive && setV({ kind: "other", data: null, text: null, size: 0 }));
    return () => { alive = false; };
  }, [key, path, big]);
  return v;
}

export function Thumb({ path, name, size = 40 }: { path?: string | null; name: string; size?: number }) {
  const c = catOf(name);
  const p = useFilePreview(c === "image" ? path : null);
  if (p?.kind === "image" && p.data) return <img className="thumb" style={{ width: size, height: size }} src={p.data} alt="" />;
  return <FileIcon name={name} size={size} />;
}

export function IncomingPreview({ kind, name, preview }: { kind: "files" | "text"; name: string; preview: string | null }) {
  if (kind === "text") return <p className="preview">{preview ?? ""}</p>;
  if (preview?.startsWith("img:")) return <img className="inc-thumb" src={`data:image/jpeg;base64,${preview.slice(4)}`} alt="" />;
  if (preview?.startsWith("txt:")) return <pre className="preview">{preview.slice(4)}</pre>;
  return <FileIcon name={name} size={64} />;
}

export function PreviewModal({ path, name, onClose }: { path: string; name: string; onClose: () => void }) {
  const p = useFilePreview(path, true);
  useEffect(() => {
    const k = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [onClose]);
  return (
    <div className="overlay" onClick={onClose}>
      <div className="card glass strong pv-card" onClick={(e) => e.stopPropagation()}>
        <h2>{name}</h2>
        {!p && <p className="hint">Загрузка…</p>}
        {p?.kind === "image" && p.data && <img className="pv-img" src={p.data} alt="" />}
        {p?.kind === "text" && <pre className="pv-text">{p.text}</pre>}
        {p?.kind === "other" && <FileIcon name={name} size={84} />}
        <div className="actions">
          <button className="pill primary lg" onClick={() => invoke("open_path", { path }).catch(() => {})}>Открыть</button>
          <button className="pill lg" onClick={() => revealItemInDir(path).catch(() => {})}>Показать в папке</button>
          <button className="pill lg" onClick={onClose}>Закрыть</button>
        </div>
      </div>
    </div>
  );
}