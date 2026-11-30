import { useCallback, useEffect, useState } from "react";
import type { CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ask } from "@tauri-apps/plugin-dialog";
import { hue, initial } from "../format";
import type { Toast } from "../useLocalDrop";
import type { DeviceInfo, Peer, ManualView } from "../types";

interface Props {
  peers: Peer[];
  notify: (t: Omit<Toast, "id">, ttl?: number) => void;
}

export default function DevicesView({ peers, notify }: Props) {
  const [devices, setDevices] = useState<DeviceInfo[] | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [ip, setIp] = useState("");
  const [label, setLabel] = useState("");
  const [busy, setBusy] = useState(false);
  const [manual, setManual] = useState<ManualView[]>([]);
  const loadManual = useCallback(() => {
    invoke<ManualView[]>("list_manual_peers").then(setManual).catch(() => {});
  }, []);
  useEffect(() => { loadManual(); }, [loadManual, peers]);

  const load = useCallback(async () => {
    try {
      setDevices(await invoke<DeviceInfo[]>("list_devices"));
    } catch (e) {
      notify({ kind: "error", title: "Не удалось загрузить устройства", text: String(e) });
    }
  }, [notify]);

  useEffect(() => {
    load();
  }, [load]);

  const act = async (fn: () => Promise<unknown>) => {
    try {
      await fn();
    } catch (e) {
      notify({ kind: "error", title: "Ошибка", text: String(e) });
    }
    load();
  };

  const online = (d: DeviceInfo) => peers.some((p) => p.fp === d.fingerprint);

  const saveName = (d: DeviceInfo) => {
    const name = draft.trim();
    setEditing(null);
    if (name && name !== d.name) act(() => invoke("rename_device", { fingerprint: d.fingerprint, name }));
  };

  const forget = async (d: DeviceInfo) => {
    const ok = await ask(
      `Забыть «${d.name}»? При следующей передаче устройство снова потребует подтверждения.`,
      { title: "Забыть устройство", kind: "warning" },
    );
    if (ok) act(() => invoke("forget_device", { prefix: d.fingerprint }));
  };

  const sorted = [...(devices ?? [])].sort(
    (a, b) => Number(b.trusted) - Number(a.trusted) || a.name.localeCompare(b.name),
  );

  const addIp = async () => {
    if (!ip.trim() || busy) return;
    setBusy(true);
    try {
      await invoke("add_manual_peer", { addr: ip, name: label.trim() || null });
      setIp(""); setLabel("");
      notify({ kind: "success", title: "Устройство добавлено", text: "Оно появилось на радаре" }, 3000);
      loadManual(); load();
    } catch (e) {
      notify({ kind: "error", title: "Не удалось добавить", text: String(e) }, 7000);
    } finally {
      setBusy(false);
    }
  };
  const removeIp = async (addr: string) => {
    await invoke("remove_manual_peer", { addr }).catch(() => {});
    loadManual();
  };

  return (
    <section className="page">
      <h2>Устройства</h2>
      <p className="sub">
        Доверенные устройства могут отправлять вам файлы без подтверждения. Устройство попадает в список
        после первой успешной передачи.
      </p>
      <div className="day">Добавить по IP-адресу</div>
      <div className="group glass">
        <div className="srow">
          <input className="input grow" placeholder="192.168.1.20 или 192.168.1.20:53317" value={ip}
            onChange={(e) => setIp(e.target.value)} onKeyDown={(e) => e.key === "Enter" && addIp()} />
          <input className="input" placeholder="Имя (необязательно)" value={label} maxLength={40}
            onChange={(e) => setLabel(e.target.value)} onKeyDown={(e) => e.key === "Enter" && addIp()} />
          <button className="pill primary" disabled={busy || !ip.trim()} onClick={addIp}>
            {busy ? "Проверяем…" : "Добавить"}
          </button>
        </div>
        {manual.map((m) => {
          const on = peers.some((p) => p.id === `manual:${m.addr}`);
          return (
            <div className="srow" key={m.addr}>
              <i className={"st" + (on ? " on" : "")} />
              <div className="grow">
                <div className="label">{m.name || m.addr}</div>
                <div className="value">{m.addr} · {on ? "в сети" : "не отвечает или найдено автоматически"}</div>
              </div>
              <button className="icon-btn danger" title="Удалить" onClick={() => removeIp(m.addr)}>✕</button>
            </div>
          );
        })}
      </div>
      <p className="sub">Адрес этого устройства для ввода на другом показан в Настройках. Чтобы устройство увидело вас на радаре, добавьте ваш адрес и на нём.</p>

      {devices && sorted.length === 0 ? (
        <p className="empty-page">Пока нет известных устройств.<br />Они появятся здесь после первой передачи.</p>
      ) : (
        <div className="group glass">
          <ul className="list">
            {sorted.map((d) => (
              <li className="dev-row" key={d.fingerprint}>
                <span className="avatar sm" style={{ "--h": hue(d.name) } as CSSProperties}>
                  {initial(d.name)}
                </span>
                <div className="dev-main">
                  {editing === d.fingerprint ? (
                    <input
                      className="input"
                      autoFocus
                      value={draft}
                      maxLength={40}
                      onChange={(e) => setDraft(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") saveName(d);
                        if (e.key === "Escape") setEditing(null);
                      }}
                      onBlur={() => setEditing(null)}
                    />
                  ) : (
                    <span className="dev-name">{d.name}</span>
                  )}
                  <small className="hint">
                    <i className={"st" + (online(d) ? " on" : "")} />
                    {online(d) ? "В сети" : "Не в сети"} • {d.fingerprint.slice(0, 16)}
                  </small>
                </div>
                <span className="trust">
                  Доверять
                  <button
                    role="switch"
                    aria-checked={d.trusted}
                    className={"switch" + (d.trusted ? " on" : "")}
                    onClick={() =>
                      act(() => invoke("set_device_trusted", { fingerprint: d.fingerprint, trusted: !d.trusted }))
                    }
                  />
                </span>
                <button
                  className="icon-btn"
                  title="Переименовать"
                  onClick={() => {
                    setEditing(d.fingerprint);
                    setDraft(d.name);
                  }}
                >
                  ✎
                </button>
                <button className="icon-btn danger" title="Забыть" onClick={() => forget(d)}>✕</button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}