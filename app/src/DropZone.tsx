import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { baseName, hue, initial } from "./format";
import { Thumb } from "./components/FileThumb";
import type { CoreEvent, Peer, SendResult } from "./types";
import "./App.css";

type Phase = "waiting" | "active" | "done" | "rejected" | "cancelled" | "failed";
interface St { id: number; phase: Phase; done: number; total: number; code?: string; error?: string }

const COLS = 3;
const RING = 2 * Math.PI * 46;
const lsGet = (k: string): string[] => {
  try { return JSON.parse(localStorage.getItem(k) ?? "[]"); } catch { return []; }
};
const lsSet = (k: string, v: string[]) => {
  try { localStorage.setItem(k, JSON.stringify(v)); } catch { }
};
const keyOf = (p: Peer) => p.fp ?? `n:${p.name}`;
const isUnresolvedService = (name: string) => {
  const n = name.toLowerCase();
  return n.startsWith("ld-") && n.endsWith("._localdrop._udp.local.");
};
const hide = () => invoke("hide_dropzone").catch(() => {});
const active = (s?: St) => s?.phase === "waiting" || s?.phase === "active";

function Cell(props: {
  p: Peer; idx: number; picked: boolean; fav: boolean; cur: boolean; hover: boolean; st?: St;
  onClick: () => void; onSend: () => void; onFav: () => void; onCancel: () => void;
}) {
  const { p, idx, picked, fav, cur, hover, st } = props;
  const frac = st && st.total > 0 ? st.done / st.total : 0;
  const caption = !st ? (hover ? "Отпустите" : "")
    : st.phase === "waiting" ? (st.code ? st.code : "Ждём ответа…")
    : st.phase === "active" ? `${Math.round(frac * 100)}%`
    : st.phase === "done" ? "Отправлено ✓"
    : st.phase === "rejected" ? "Отклонено"
    : st.phase === "cancelled" ? "Отменено"
    : (st.error ?? "Ошибка").slice(0, 36);
  const bad = st && (st.phase === "failed" || st.phase === "rejected" || st.phase === "cancelled");
  return (
    <div
      className={"dzc" + (hover ? " hover" : "") + (cur ? " cur" : "") + (picked ? " picked" : "")}
      data-peer-id={p.id} title={p.name}
      onClick={props.onClick} onDoubleClick={props.onSend}
    >
      <span className="bubble">
        <span className="avatar" style={{ "--h": hue(p.name) } as CSSProperties}>{initial(p.name)}</span>
        {active(st) && (
          <svg className={"ring" + (st!.phase === "waiting" ? " spin" : "")} viewBox="0 0 100 100">
            <circle cx="50" cy="50" r="46" className="ring-bg" />
            <circle cx="50" cy="50" r="46" className="ring-fg" strokeDasharray={RING}
              strokeDashoffset={st!.phase === "waiting" ? RING * 0.75 : RING * (1 - frac)} transform="rotate(-90 50 50)" />
          </svg>
        )}
        {!st && <span className="check">{picked ? "✓" : ""}</span>}
        {active(st) && (
          <span className="cancel-x" role="button" title="Отменить"
            onClick={(e) => { e.stopPropagation(); props.onCancel(); }}>✕</span>
        )}
        {idx < 9 && <span className="dz-num">{idx + 1}</span>}
        <span className={"dz-pin" + (fav ? " on" : "")} role="button" title={fav ? "Убрать из избранного" : "В избранное"}
          onClick={(e) => { e.stopPropagation(); props.onFav(); }}>{fav ? <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="#ff9f0a" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round"><path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z"/></svg> : <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round"><path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z"/></svg>}</span>
      </span>
      <span className="peer-name">{p.name}</span>
      <span className="peer-status" style={bad ? { color: "var(--danger)" } : undefined}>{caption}</span>
    </div>
  );
}

export default function DropZone() {
  const [peers, setPeers] = useState<Peer[]>([]);
  const [files, setFiles] = useState<string[]>([]);
  const [text, setText] = useState<string | null>(null);
  const [picked, setPicked] = useState<string[]>([]);
  const [cursor, setCursor] = useState(0);
  const [hover, setHover] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const [states, setStates] = useState<Record<string, St>>({});
  const [favs, setFavs] = useState<string[]>(() => lsGet("ld-dz-fav"));
  const [recent, setRecent] = useState<string[]>(() => lsGet("ld-dz-recent"));
  const [msg, setMsg] = useState<string | null>(null);
  const idToPeer = useRef(new Map<number, string>());

  const gridRef = useRef<HTMLDivElement>(null);
  const [edges, setEdges] = useState({ top: false, bottom: false});
  const syncEdges = useCallback(() => {
    const el = gridRef.current;
    if (!el) return;
    setEdges({
      top: el.scrollTop > 4,
      bottom: el.scrollTop + el.clientHeight < el.scrollHeight - 4,
    });
  }, []);
  

  const ordered = useMemo(() => {
    const rank = (p: Peer) => {
      const k = keyOf(p);
      const f = favs.indexOf(k);
      if (f >= 0) return f;
      const r = recent.indexOf(k);
      return r >= 0 ? 100 + r : 1000;
    };
    return peers
      .filter((p) => !isUnresolvedService(p.name))
      .sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name));
  }, [peers, favs, recent]);

  const L = useRef({ ordered, picked, cursor, files, text });
  L.current = { ordered, picked, cursor, files, text };

  useEffect(() => {
    setPicked((p) => p.filter((id) => ordered.some((x) => x.id === id)));
    setCursor((c) => Math.max(0, Math.min(c, ordered.length - 1)));
  }, [ordered]);

  const addFiles = useCallback((paths: string[]) => {
    if (!paths.length) return;
    setMsg(null);
    setText(null);
    setFiles((f) => [...new Set([...f, ...paths])]);
  }, []);

  const sendNow = useCallback(async (targets: Peer[], f: string[], t: string | null) => {
    if (!targets.length || (!f.length && t === null)) return;
    setMsg(null);
    const batch = targets.length > 1 ? crypto.randomUUID() : null;
    setRecent((r) => {
      const keys = targets.map(keyOf);
      const next = [...keys, ...r.filter((k) => !keys.includes(k))].slice(0, 12);
      lsSet("ld-dz-recent", next);
      return next;
    });
    setFiles([]); setText(null); setPicked([]);
    await Promise.all(targets.map(async (p) => {
      const run = (allowConflict: boolean) =>
        !f.length && t !== null
          ? invoke<SendResult>("send_text", { peerId: p.id, text: t, allowConflict, batch })
          : invoke<SendResult>("send_files", { peerId: p.id, paths: f, allowConflict, batch });
      try {
        let res = await run(false);
        if (res.outcome === "nameConflict") {
          const ok = await ask(
            `«${p.name}»: устройство с таким именем раньше имело другой отпечаток. Это может быть переустановка приложения, а может быть подмена. Всё равно отправить?`,
            { title: "Возможная подмена устройства", kind: "warning" },
          );
          if (!ok) {
            setStates((s) => { const n = { ...s }; delete n[p.id]; return n; });
            return;
          }
          res = await run(true);
        }
      } catch (e) {
        setStates((s) => ({ ...s, [p.id]: { id: 0, phase: "failed", done: 0, total: 0, error: String(e) } }));
      }
    }));
  }, []);

  const pasteClip = useCallback(async () => {
    try {
      const c = await invoke<{ files: string[]; text: string | null }>("read_clipboard");
      if (c.files.length) addFiles(c.files);
      else if (c.text?.trim()) { setFiles([]); setText(c.text); setMsg(null); }
      else setMsg("Буфер обмена пуст");
    } catch (e) {
      setMsg(String(e));
    }
  }, [addFiles]);
  const pasteRef = useRef(pasteClip);
  pasteRef.current = pasteClip;

  const targetsNow = () => {
    const { ordered: o, picked: pk, cursor: c } = L.current;
    const sel = o.filter((p) => pk.includes(p.id));
    return sel.length ? sel : o[c] ? [o[c]] : [];
  };
  const sendPicked = () => sendNow(targetsNow(), L.current.files, L.current.text);

  const togglePick = (id: string) => {
    setStates((s) => {
      const st = s[id];
      if (st && !active(st) && st.phase !== "done") { const n = { ...s }; delete n[id]; return n; }
      return s;
    });
    setPicked((p) => (p.includes(id) ? p.filter((x) => x !== id) : [...p, id]));
  };

  const toggleFav = (p: Peer) =>
    setFavs((f) => {
      const k = keyOf(p);
      const next = f.includes(k) ? f.filter((x) => x !== k) : [...f, k];
      lsSet("ld-dz-fav", next);
      return next;
    });

  useEffect(() => {
    let alive = true;
    const un: Array<() => void> = [];
    const reg = (p: Promise<() => void>) => p.then((u) => (alive ? un.push(u) : u()));

    const onCore = (ev: CoreEvent) => {
      const peer = idToPeer.current.get(ev.id);
      if (!peer) return;
      const upd = (patch: Partial<St>) =>
        setStates((s) => (s[peer] && s[peer].id === ev.id ? { ...s, [peer]: { ...s[peer], ...patch } } : s));
      switch (ev.type) {
        case "peerCode": upd({ code: ev.trusted ? undefined : ev.code }); break;
        case "progress": upd({ phase: "active", done: ev.done, total: ev.total, code: undefined }); break;
        case "finished": upd({ phase: "done", code: undefined }); break;
        case "rejected": upd({ phase: "rejected", code: undefined }); break;
        case "cancelled": upd({ phase: "cancelled", code: undefined }); break;
        case "failed": upd({ phase: "failed", error: ev.error, code: undefined }); break;
      }
    };

    (async () => {
      await Promise.all([
        reg(listen<Peer>("peer-found", (e) => setPeers((l) => [...l.filter((p) => p.id !== e.payload.id), e.payload]))),
        reg(listen<string>("peer-lost", (e) => setPeers((l) => l.filter((p) => p.id !== e.payload)))),
        reg(listen<{ id: number; peerId: string; name: string }>("send-queued", (e) => {
          idToPeer.current.set(e.payload.id, e.payload.peerId);
          setStates((s) => ({ ...s, [e.payload.peerId]: { id: e.payload.id, phase: "waiting", done: 0, total: 0 } }));
        })),
        reg(listen<CoreEvent>("core-event", (e) => onCore(e.payload))),
        reg(listen("dz-paste", () => pasteRef.current())),
        reg(listen("dz-shown", () => invoke<Peer[]>("list_peers").then((l) => alive && setPeers(l)).catch(() => {}))),
      ]);
      const list = await invoke<Peer[]>("list_peers");
      if (alive) setPeers(list);
    })();
    return () => { alive = false; un.forEach((u) => u()); };
  }, []);

  // app accepted
  useEffect(() => {
    const v = Object.values(states);
    if (!v.length || !v.every((s) => s.phase === "done")) return;
    const t = setTimeout(() => { setStates({}); hide(); }, 1600);
    return () => clearTimeout(t);
  }, [states]);

  // drop
  useEffect(() => {
    let alive = true;
    let un: (() => void) | undefined;
    const peerAt = (pos: { x: number; y: number }) => {
      const r = window.devicePixelRatio || 1;
      const el = document.elementFromPoint(pos.x / r, pos.y / r);
      return el?.closest<HTMLElement>("[data-peer-id]")?.dataset.peerId ?? null;
    };
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") {
          setDragging(true);
          setHover(peerAt(p.position));
        } else if (p.type === "drop") {
          const target = peerAt(p.position);
          setDragging(false);
          setHover(null);
          if (!p.paths.length) return;
          const peer = target ? L.current.ordered.find((x) => x.id === target) : undefined;
          if (peer) sendNow([peer], [...new Set([...L.current.files, ...p.paths])], null);
          else addFiles(p.paths);
        } else {
          setDragging(false);
          setHover(null);
        }
      })
      .then((u) => (alive ? (un = u) : u()));
    return () => { alive = false; un?.(); };
  }, [addFiles, sendNow]);

  // keyboard & paste
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA") return;
      const n = L.current.ordered.length;
      if (e.key === "Escape") return void hide();
      if (/^[1-9]$/.test(e.key)) {
        const p = L.current.ordered[Number(e.key) - 1];
        if (p) togglePick(p.id);
        return;
      }
      const move = (d: number) => setCursor((c) => Math.max(0, Math.min(c + d, n - 1)));
      if (e.key === "ArrowRight") move(1);
      else if (e.key === "ArrowLeft") move(-1);
      else if (e.key === "ArrowDown") { e.preventDefault(); move(COLS); }
      else if (e.key === "ArrowUp") { e.preventDefault(); move(-COLS); }
      else if (e.key === " ") {
        e.preventDefault();
        const p = L.current.ordered[L.current.cursor];
        if (p) togglePick(p.id);
      } else if (e.key === "Enter") sendPicked();
    };
    const onPaste = (e: ClipboardEvent) => {
      e.preventDefault();
      const t = e.clipboardData?.getData("text/plain");
      const hasFiles = !!e.clipboardData && (e.clipboardData.files.length > 0 || e.clipboardData.types.includes("Files"));
      if (!hasFiles && t && t.trim()) { setFiles([]); setText(t); setMsg(null); }
      else pasteRef.current();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("paste", onPaste);
    return () => { window.removeEventListener("keydown", onKey); window.removeEventListener("paste", onPaste); };
  }, []);

  const hasShelf = files.length > 0 || text !== null;
  const canSend = hasShelf && ordered.length > 0;
  const nPick = picked.length;

  useEffect(() => {
    syncEdges();
    const el = gridRef.current;
    if (!el) return;
    const ro = new ResizeObserver(syncEdges);
    ro.observe(el);
    return () => ro.disconnect();
  }, [syncEdges, ordered.length, hasShelf]);

  return (
    <main className={"dz2" + (dragging ? " dragging" : "") + (hasShelf ? " has-shelf" : "")}>
      <div className="bg" />
      <header className="dz-head" data-tauri-drag-region>
        <span className="dz-title" data-tauri-drag-region>Drop Zone</span>
        <button className="dz-close icon-btn" title="Закрыть (Esc)" onClick={hide} aria-label="Закрыть">✕</button>
      </header>

      <section className={"shelf glass" + (hasShelf ? " filled" : "")}>
        {!hasShelf ? (
          <div className="shelf-empty">
            <p className="hint">Перетащите файлы сюда</p>
            <p className="shelf-sub">или вставьте из буфера • Ctrl+V</p>
          </div>
        ) : (
          <>
            <div className="shelf-head">
              <b>{text !== null ? "Текст" : `Полка • ${files.length}`}</b>
              <button className="link" onClick={() => { setFiles([]); setText(null); }}>Очистить</button>
            </div>
            {text !== null ? (
              <p className="shelf-text">{text.slice(0, 180)}</p>
            ) : (
              <ul className="shelf-list">
                {files.map((p) => (
                  <li key={p} title={p}>
                    <Thumb path={p} name={baseName(p)} size={28} />
                    <span style={{width: "100%"}}>{baseName(p)}</span>
                    <button className="icon-btn" aria-label="Убрать" onClick={() => setFiles((f) => f.filter((x) => x !== p))}>✕</button>
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
      </section>

      <div className={"dz-scroll" + (edges.top ? " fade-top" : "") + (edges.bottom ? " fade-bot" : "")}>
        <div className="dz-grid" ref={gridRef} onScroll={syncEdges}>
          {ordered.length === 0 && (
            <div className="dz-empty">
              <p className="hint">Устройства не найдены</p>
              <p className="shelf-sub">Добавить по IP можно в главном окне</p>
            </div>
          )}
          {ordered.map((p, i) => (
            <Cell
              key={p.id} p={p} idx={i} st={states[p.id]}
              picked={picked.includes(p.id)} fav={favs.includes(keyOf(p))} cur={i === cursor} hover={hover === p.id}
              onClick={() => { setCursor(i); togglePick(p.id); }}
              onSend={() => sendNow([p], files, text)}
              onFav={() => toggleFav(p)}
              onCancel={() => states[p.id] && invoke("cancel_transfer", { id: states[p.id].id }).catch(() => {})}
            />
          ))}
        </div>
        <div className="dz-fx top" aria-hidden />
        <div className="dz-fx bot" aria-hidden />
      </div>

      {msg && <p className="dz-msg">{msg}</p>}

      <footer className="dz-foot">
        <div className="dz-actions">
          <button className="pill dz-btn" onClick={pasteClip} title="Из буфера обмена">
            <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><rect width="8" height="4" x="8" y="2" rx="1" ry="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/></svg>
          </button>
          <button className="pill dz-btn" onClick={async () => {
            const r = await open({ multiple: true });
            addFiles(Array.isArray(r) ? r : r ? [r] : []);
          }}>
            <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M15 2h-4a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2V8"/><path d="M16.706 2.706A2.4 2.4 0 0 0 15 2v5a1 1 0 0 0 1 1h5a2.4 2.4 0 0 0-.706-1.706z"/><path d="M5 7a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h8a2 2 0 0 0 1.732-1"/></svg>
          </button>
        </div>
        <button className="pill primary dz-send" disabled={!canSend} onClick={sendPicked}>
          Отправить{nPick > 1 ? ` • ${nPick}` : ""}
        </button>
      </footer>

      <p className="dz-keys">
        <span className="kbd">1–9</span> отметить
        <span className="kbd">Пробел</span>
        <span className="kbd">Enter</span> отправить
        <span className="dz-keys-sep">•</span>
        двойной клик - сразу
      </p>
    </main>
  );
}