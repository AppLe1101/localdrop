import { useEffect, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Toast } from "../useLocalDrop";
import type { MyInfo, SettingsData, Visibility } from "../types";
import { getTheme, setTheme, type Theme } from "../theme";
import { checkForUpdates, getAutoCheck, installUpdate, setAutoCheck, useUpdater } from "../updater";
import { human } from "../format";
import { getVersion } from "@tauri-apps/api/app";
import { getFx, setFx, type Fx } from "../fx";

const MODES: { key: Visibility; title: string; text: string, accent: string; icon: ReactNode }[] = [
  {
    key: "everyone",
    title: "Все",
    text: "Принимать передачи от любых устройств в сети. Неизвестные устройства потребуют вашего подтверждения.",
    accent: "#3b82f6",
    icon: <><circle cx="12" cy="12" r="9" /><path d="M2 12h20M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" /></>,
  },
  {
    key: "trustedOnly",
    title: "Только доверенные",
    text: "Всё, кроме доверенных устройств, отклоняется автоматически. Другие устройства по-прежнему видят вас в сети.",
    accent: "#10b981",
    icon: <><path d="M2 21a8 8 0 0 1 8-8 5 5 0 1 1 4.845-3.759"/><path d="M22 17.5c0 2.5-1.75 3.75-3.83 4.474a.5.5 0 0 1-.335-.005C15.75 21.25 14 20 14 17.5V14a.5.5 0 0 1 .5-.499c1 0 2.25-.6 3.12-1.36a.6.6 0 0 1 .76-.001c.875.765 2.12 1.36 3.12 1.36a.5.5 0 0 1 .5.5z"/></>,
  },
  {
    key: "off",
    title: "Выключено",
    text: "Ничего не принимать и скрыть устройство из списков. Отправлять файлы можно по-прежнему.",
    accent: "#ef4444",
    icon: <><circle cx="12" cy="12" r="9" /><path d="m4.9 4.9 14.2 14.2" /></>,
  },
];

type Disc = SettingsData["discoverable"];
const DISC: { key: Disc; title: string; text: string; icon: ReactNode; accent: string }[] = [
  {
    key: "everyone",
    title: "Все",
    text: "Устройство видно на радарах всех устройств в сети.",
    accent: "#3b82f6",
    icon: <><path d="M4.9 19.1C1 15.2 1 8.8 4.9 4.9" /><path d="M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5" /><circle cx="12" cy="12" r="2" /><path d="M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5" /><path d="M19.1 4.9C23 8.8 23 15.1 19.1 19" /></>,
  },
  {
    key: "trustedOnly",
    title: "Только доверенные",
    text: "Видят только устройства из вашего списка доверенных. Остальным оно не показывается.",
    accent: "#10b981",
    icon: <><path d="M2 21a8 8 0 0 1 8-8 5 5 0 1 1 4.845-3.759"/><path d="M22 17.5c0 2.5-1.75 3.75-3.83 4.474a.5.5 0 0 1-.335-.005C15.75 21.25 14 20 14 17.5V14a.5.5 0 0 1 .5-.499c1 0 2.25-.6 3.12-1.36a.6.6 0 0 1 .76-.001c.875.765 2.12 1.36 3.12 1.36a.5.5 0 0 1 .5.5z"/></>,
  },
  {
    key: "nobody",
    title: "Никто",
    text: "Устройство не объявляет себя в сети. Вы по-прежнему видите других.",
    accent: "#ef4444",
    icon: <><path d="M9.88 9.88a3 3 0 1 0 4.24 4.24" /><path d="M10.73 5.08A10.43 10.43 0 0 1 12 5c7 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68" /><path d="M6.61 6.61A13.526 13.526 0 0 0 2 12s3 7 10 7a9.74 9.74 0 0 0 5.39-1.61" /><line x1="2" x2="22" y1="2" y2="22" /></>,
  },
];

const LINKS: { label: string; hint: string; url: string; icon: ReactNode }[] = [
  {
    label: "Страница приложения",
    hint: "ablochko.com",
    url: "https://ablochko.com/products/LocalDrop",
    icon: <><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" /></>,
  },
  {
    label: "Сообщить о проблеме",
    hint: "GitHub Issues",
    url: "https://github.com/AppLe1101/localdrop/issues",
    icon: <><circle cx="12" cy="12" r="9" /><path d="M12 8v5M12 16h.01" /></>,
  },
  {
    label: "Конфиденциальность",
    hint: "Политика",
    url: "https://ablochko.com/info/privacy.html",
    icon: <path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z" />,
  },
];

function SvgIcon({ children, size = 16 }: { children: ReactNode; size?: number }) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      {children}
    </svg>
  );
}

function IconBadge({ color, children, size = 34 }: { color: string; children: ReactNode; size?: number }) {
  const style: CSSProperties = {
    width: size,
    height: size,
    borderRadius: Math.round(size * 0.34),
    background: `color-mix(in srgb, ${color} 18%, transparent)`,
    border: `1px solid color-mix(in srgb, ${color} 32%, transparent)`,
    color,
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    flexShrink: 0,
  };
  return <span style={style}>{children}</span>;
}

interface Props {
  info: MyInfo | null;
  notify: (t: Omit<Toast, "id">, ttl?: number) => void;
  onChanged: () => void;
}

const DEFAULT_HOTKEY = "CommandOrControl+Alt+D";
const pretty = (a: string) =>
  a ? a.replace("CommandOrControl", "Ctrl").replace(/Key([A-Z])$/, "$1").replace(/Digit(\d)$/, "$1") : "Отключено";
function toAccel(e: KeyboardEvent): string | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return null;
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  return mods.length ? [...mods, e.code].join("+") : "";
}

export default function SettingsView({ info, notify, onChanged }: Props) {
  const [data, setData] = useState<SettingsData | null>(null);
  const [name, setName] = useState("");
  const [capturing, setCapturing] = useState(false);
  const [theme, setThemeState] = useState<Theme>(getTheme());
  const [ver, setVer] = useState("");
  const [fx, setFxState] = useState<Fx>(getFx());
  useEffect(() => { getVersion().then(setVer).catch(() => {}); }, []);

  useEffect(() => {
    let alive = true;
    let un: (() => void) | undefined;
    invoke<SettingsData>("get_settings").then((s) => {
      setData(s);
      setName(s.deviceName);
    });
    listen("info-changed", () => invoke<SettingsData>("get_settings").then(setData)).then((u) =>
      alive ? (un = u) : u(),
    );
    return () => {
      alive = false;
      un?.();
    };
  }, []);

  const fail = (title: string) => (e: unknown) => notify({ kind: "error", title, text: String(e) }, 6000);
  const saved = () => notify({ kind: "success", title: "Сохранено" }, 2000);

  const saveName = async () => {
    try {
      const i = await invoke<MyInfo>("set_device_name", { name });
      setData((d) => d && { ...d, deviceName: i.name });
      setName(i.name);
      onChanged();
      saved();
    } catch (e) {
      fail("Не удалось сохранить имя")(e);
    }
  };

  const setMode = async (mode: Visibility) => {
    try {
      await invoke("set_visibility", { mode });
      setData((d) => d && { ...d, visibility: mode });
      onChanged();
    } catch (e) {
      fail("Не удалось изменить режим")(e);
    }
  };

  const setDisc = async (mode: Disc) => {
    try {
      await invoke("set_discoverable", { mode });
      setData((d) => d && { ...d, discoverable: mode });
    } catch (e) {
      fail("Не удалось изменить видимость")(e);
    }
  };

  const setDir = async (path: string) => {
    try {
      const dir = await invoke<string>("set_download_dir", { path });
      setData((d) => d && { ...d, downloadDir: dir });
      saved();
    } catch (e) {
      fail("Не удалось изменить папку")(e);
    }
  };

  const chooseDir = async () => {
    const r = await open({ directory: true, multiple: false, defaultPath: data?.downloadDir });
    if (typeof r === "string") setDir(r);
  };

  const toggle = async (key: "autostart" | "quitOnClose") => {
    if (!data) return;
    const v = !data[key];
    try {
      if (key === "autostart") await invoke("set_autostart", { enabled: v });
      else await invoke("set_quit_on_close", { quit: v });
      setData((d) => d && { ...d, [key]: v });
    } catch (e) {
      fail("Не удалось изменить настройку")(e);
    }
  };

  const saveHotkey = async (accel: string) => {
    try {
      const v = await invoke<string>("set_hotkey", { accel });
      setData((d) => d && { ...d, hotkey: v });
      saved();
    } catch (e) {
      fail("Не удалось назначить сочетание")(e);
    }
  };

  useEffect(() => {
    if (!capturing) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.key === "Escape") return setCapturing(false);
      const a = toAccel(e);
      if (a === null) return;
      setCapturing(false);
      if (a === "") return notify({ kind: "warn", title: "Нужен модификатор", text: "Добавьте Ctrl, Alt или Shift" }, 3000);
      saveHotkey(a);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [capturing]);

  const upd = useUpdater();
  const [auto, setAuto] = useState(getAutoCheck());

  const [addrs, setAddrs] = useState<{ ips: string[]; port: number } | null>(null);
  useEffect(() => {
    const load = () => invoke<{ ips: string[]; port: number }>("my_addresses").then(setAddrs).catch(() => {});
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, []);

  if (!data) return <section className="page" />;

  return (
    <section className="page">
      <h2>Настройки</h2>

      <div className="group glass">
        <div className="srow">
          <IconBadge color="#3b82f6">
            <SvgIcon><path d="M10 17H4a2 2 0 01-2-2V5a2 2 0 012-2h16a2 2 0 012 2v4.536" /><path d="M19 21h-5" /><path d="M20 13h-6" /><path d="M22 17h-8" /><path d="M8 21h2" /></SvgIcon>
          </IconBadge>
          <div className="grow">
            <div className="label">Имя устройства</div>
            <div className="value">Так вас видят другие устройства</div>
          </div>
          <input
            className="input"
            value={name}
            maxLength={40}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && name.trim() !== data.deviceName && saveName()}
          />
          <button className="pill primary" disabled={!name.trim() || name.trim() === data.deviceName} onClick={saveName}>
            Сохранить
          </button>
        </div>
        <div className="srow">
          <IconBadge color="#10b981">
            <SvgIcon><path d="M12 10a2 2 0 0 0-2 2c0 1.02-.1 2.51-.26 4"/><path d="M14 13.12c0 2.38 0 6.38-1 8.88"/><path d="M17.29 21.02c.12-.6.43-2.3.5-3.02"/><path d="M2 12a10 10 0 0 1 18-6"/><path d="M2 16h.01"/><path d="M21.8 16c.2-2 .131-5.354 0-6"/><path d="M5 19.5C5.5 18 6 15 6 12a6 6 0 0 1 .34-2"/><path d="M8.65 22c.21-.66.45-1.32.57-2"/><path d="M9 6.8a6 6 0 0 1 9 5.2v2"/></SvgIcon>
          </IconBadge>
          <div className="grow">
            <div className="label">Отпечаток</div>
            <div className="value">Сверяйте его при добавлении устройств</div>
          </div>
          <code className="value">{info?.fpShort}</code>
        </div>
        {!addrs || addrs.ips.length === 0 ? (
          <div className="srow">
            <IconBadge color="#f59e0b">
              <SvgIcon><path d="M12 20h.01" /><path d="M8.5 16.429a5 5 0 0 1 7 0" /><path d="M5 12.859a10 10 0 0 1 5.17-2.69" /><path d="M10.684 5.826a15 15 0 0 1 8.416 2.933" /><line x1="2" x2="22" y1="2" y2="22" /></SvgIcon>
            </IconBadge>
            <div className="grow">
              <div className="label">Нет подключения к сети</div>
            </div>
          </div>
        ) : (
          addrs.ips.map((ip, i) => (
            <div className="srow" key={ip}>
              <IconBadge color={i === 0 ? "#06b6d4" : "#64748b"}>
                <SvgIcon><rect x="2" y="3" width="20" height="14" rx="2" /><line x1="8" x2="16" y1="21" y2="21" /><line x1="12" x2="12" y1="17" y2="21" /></SvgIcon>
              </IconBadge>
              <div className="grow">
                <div className="label">{i === 0 ? "Основной адрес" : "Дополнительный адрес"}</div>
                {i === 0 && <div className="value"><p style={{padding: 0, margin: 0}}>Введите его на другом устройстве:</p> Устройства → Добавить по IP</div>}
              </div>
              <code className="value">{ip}:{addrs.port}</code>
              <button className="pill" onClick={() =>
                navigator.clipboard.writeText(`${ip}:${addrs.port}`).then(() => notify({ kind: "success", title: "Адрес скопирован" }, 1500))}>
                Копировать
              </button>
            </div>
          ))
        )}

        <div className="group glass">
          <div className="srow">
            <div className="grow">
              <div className="label">Журнал обнаружения</div>
              <div className="value">Помогает разобраться, почему устройство не появляется</div>
            </div>
            <button className="pill" onClick={() =>
              invoke<string[]>("discovery_log")
                .then((l) => navigator.clipboard.writeText(l.join("\n")))
                .then(() => notify({ kind: "success", title: "Журнал скопирован" }, 1500))}>
              Копировать
            </button>
          </div>
        </div>
      </div>

      <div className="day">Кто может отправлять вам файлы</div>
      <div className="group glass settings-transfer-group">
        <div className="opts">
          {MODES.map((m) => (
            <button
              key={m.key}
              className={"opt" + (data.visibility === m.key ? " on" : "")}
              onClick={() => setMode(m.key)}
            >
              <IconBadge color={m.accent} size={32}>
                <SvgIcon size={15}>{m.icon}</SvgIcon>
              </IconBadge>
              
              <span style={{width: "100%"}}>
                <b>{m.title}</b>
                <small>{m.text}</small>
              </span>
              <span className="radio" />
            </button>
          ))}
        </div>
        <div className="settings-download">
      <div className="settings-subheading">Приём файлов</div>
        <div className="srow">
          <IconBadge color="#3b82f6">
            <SvgIcon><path d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z" /></SvgIcon>
          </IconBadge>
          <div className="grow">
            <div className="label">Папка загрузок</div>
            <div className="value">{data.downloadDir}</div>
          </div>
          <button className="pill" title="Изменить…" onClick={chooseDir}><svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M13 21h8"/><path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/></svg></button>
          <button className="pill" onClick={() => setDir("")}>По умолчанию</button>
        </div>
        </div>
      </div>

      <div className="day">Кто видит это устройство</div>
      <div className="group glass">
        <div className="opts">
          {DISC.map((m) => (
            <button key={m.key} className={"opt" + (data.discoverable === m.key ? " on" : "")} onClick={() => setDisc(m.key)}>
              <IconBadge color={m.accent} size={32}>
                <SvgIcon size={15}>{m.icon}</SvgIcon>
              </IconBadge>
              <span style={{width: "100%"}}><b>{m.title}</b><small>{m.text}</small></span>
              <span className="radio" />
            </button>
          ))}
        </div>
      </div>

      <div className="day">Drop Zone</div>
      <div className="group glass">
        <div className="srow">
          <IconBadge color="#a855f7">
            <SvgIcon><rect width="20" height="16" x="2" y="4" rx="2" /><path d="M6 8h.01M10 8h.01M14 8h.01M18 8h.01M8 12h.01M12 12h.01M16 12h.01M7 16h10" /></SvgIcon>
          </IconBadge>
          <div className="grow">
            <div className="label">Горячая клавиша</div>
            <div className="value"><p style={{padding: 0, margin: 0}}>Открывает и закрывает Drop Zone</p> из любого приложения</div>
          </div>
          <kbd className="kbd">{capturing ? "Нажмите сочетание…" : pretty(data.hotkey)}</kbd>
          <button className="pill" onClick={() => setCapturing((v) => !v)}>{capturing ? "Отмена" : "Изменить"}</button>
          <button className="pill" title="По умолчанию" onClick={() => saveHotkey(DEFAULT_HOTKEY)}><svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg></button>
          <button className="pill" title="Отключить" onClick={() => saveHotkey("")}><svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg></button>
        </div>
      </div>

      <div className="day">Оформление</div>
      <div className="group glass">
        <div className="srow">
          <IconBadge color="#f59e0b">
            <SvgIcon><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" /></SvgIcon>
          </IconBadge>
          <div className="grow">
            <div className="label">Тема</div>
            <div className="value">«Системная» следует настройке Windows или macOS</div>
          </div>
          <div className="seg">
            {([["system", "Системная"], ["light", "Светлая"], ["dark", "Тёмная"]] as [Theme, string][]).map(([k, l]) => (
              <button key={k} className={theme === k ? "on" : ""} onClick={() => { setTheme(k); setThemeState(k); }}>
                {l}
              </button>
            ))}
          </div>
        </div>
        <div className="srow">
          <IconBadge color="#6366f1">
            <SvgIcon><path d="M12 3h.01"/><path d="M12 9h.01"/><path d="M15 6h.01"/><path d="M18 3h.01"/><path d="M21 6v13a2 2 0 0 1-2 2H6"/><path d="M3 12h.01"/><path d="M3 18h.01"/><path d="M3 6h.01"/><path d="M6 15h.01"/><path d="M6 3h.01"/><path d="M6 9h.01"/><path d="M9 12h.01"/><path d="M9 6h.01"/></SvgIcon>
          </IconBadge>
          <div className="grow">
            <div className="label">Эффект размытия</div>
            <div className="value">«Авто» отключает размытие, если нет аппаратного ускорения. Выключите, если интерфейс тормозит</div>
          </div>
          <div className="seg">
            {([["auto", "Авто"], ["on", "Вкл"], ["off", "Выкл"]] as [Fx, string][]).map(([k, l]) => (
              <button key={k} className={fx === k ? "on" : ""} onClick={() => { setFx(k); setFxState(k); }}>{l}</button>
            ))}
          </div>
        </div>
      </div>

      <div className="day">Запуск и фон</div>
      <div className="group glass">
        <div className="srow">
          <IconBadge color="#10b981">
            <SvgIcon><path d="M12 2v10" /><path d="M18.4 6.6a9 9 0 1 1-12.77.04" /></SvgIcon>
          </IconBadge>
          <div className="grow">
            <div className="label">Запускать при входе в систему</div>
            <div className="value">Приложение стартует свёрнутым в трей</div>
          </div>
          <button role="switch" aria-checked={data.autostart}
            className={"switch" + (data.autostart ? " on" : "")} onClick={() => toggle("autostart")} />
        </div>
        <div className="srow">
          <IconBadge color="#64748b">
            <SvgIcon><rect width="18" height="18" x="3" y="3" rx="2" /><path d="M9 9h6v6H9z" /></SvgIcon>
          </IconBadge>
          <div className="grow">
            <div className="label">Выходить при закрытии окна</div>
            <div className="value">Иначе приложение остаётся в трее и продолжает принимать файлы</div>
          </div>
          <button role="switch" aria-checked={data.quitOnClose}
            className={"switch" + (data.quitOnClose ? " on" : "")} onClick={() => toggle("quitOnClose")} />
        </div>
      </div>

      <div className="day">Обновления</div>
      <div className="group glass">
        <div className="srow">
          <IconBadge color="#0ea5e9">
            <SvgIcon><path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" /><path d="M3 3v5h5" /><path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" /><path d="M16 16h5v5" /></SvgIcon>
          </IconBadge>
          <div className="grow">
            <div className="label">
              {upd.s === "checking" && "Проверка…"}
              {upd.s === "uptodate" && "Установлена последняя версия"}
              {upd.s === "available" && `Доступна версия ${upd.version}`}
              {upd.s === "downloading" &&
                `Загрузка… ${upd.total ? Math.floor((upd.done * 100) / upd.total) + "%" : human(upd.done)}`}
              {upd.s === "installing" && "Установка…"}
              {upd.s === "error" && "Не удалось проверить обновления"}
              {upd.s === "idle" && "Обновления"}
            </div>
            <div className="value">
              {upd.s === "available" && upd.notes
                ? upd.notes.slice(0, 300)
                : upd.s === "error"
                  ? upd.msg
                  : "Версия ставится после подтверждения, приложение перезапустится"}
            </div>
          </div>
          {upd.s === "available" ? (
            <button className="pill primary" onClick={() => installUpdate()}>Установить</button>
          ) : (
            <button
              className="pill"
              disabled={upd.s === "checking" || upd.s === "downloading" || upd.s === "installing"}
              onClick={() => checkForUpdates(false)}
            >
              Проверить
            </button>
          )}
        </div>
        <div className="srow">
          <IconBadge color="#8b5cf6">
            <SvgIcon><path d="M12 6v6l4 2" /><circle cx="12" cy="12" r="10" /></SvgIcon>
          </IconBadge>
          <div className="grow"><div className="label">Проверять автоматически</div></div>
          <button
            role="switch"
            aria-checked={auto}
            className={"switch" + (auto ? " on" : "")}
            onClick={() => { setAutoCheck(!auto); setAuto(!auto); }}
          />
        </div>
        <div className="srow">
          <IconBadge color="#64748b">
            <SvgIcon><circle cx="12" cy="12" r="10" /><path d="M12 16v-4M12 8h.01" /></SvgIcon>
          </IconBadge>
          <div className="grow"><div className="label">Версия LocalDrop</div></div>
          <code className="value">{ver}</code>
        </div>
      </div>

      <div className="day">О приложении</div>
      <div className="group glass">
        <div className="srow">
          <IconBadge color="#ec4899">
            <SvgIcon><path d="M10 10.5V6a2 2 0 0 0-2-2 2 2 0 0 0-2 2v8" /><path d="M14 10V4a2 2 0 0 0-2-2 2 2 0 0 0-2 2v2" /><path d="M18 11V6a2 2 0 0 0-2-2 2 2 0 0 0-2 2" /><path d="M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15" /></SvgIcon>
          </IconBadge>
          <div className="grow"><div className="label">Приветствие</div><div className="value">Короткая подсказка по приложению</div></div>
          <button className="pill" onClick={() => window.dispatchEvent(new Event("ld-welcome"))}>Показать</button>
        </div>
        <div className="srow">
          <svg viewBox="0 0 32 32" width="32" height="32" fill="none" xmlns="http://www.w3.org/2000/svg"><g id="SVGRepo_bgCarrier" strokeWidth="0"></g><g id="SVGRepo_tracerCarrier" strokeLinecap="round" strokeLinejoin="round"></g><g id="SVGRepo_iconCarrier"><circle cx="16" cy="16" r="14" fill="url(#paint0_linear_87_7225)"></circle> <path d="M22.9866 10.2088C23.1112 9.40332 22.3454 8.76755 21.6292 9.082L7.36482 15.3448C6.85123 15.5703 6.8888 16.3483 7.42147 16.5179L10.3631 17.4547C10.9246 17.6335 11.5325 17.541 12.0228 17.2023L18.655 12.6203C18.855 12.4821 19.073 12.7665 18.9021 12.9426L14.1281 17.8646C13.665 18.3421 13.7569 19.1512 14.314 19.5005L19.659 22.8523C20.2585 23.2282 21.0297 22.8506 21.1418 22.1261L22.9866 10.2088Z" fill="white"></path> <defs> <linearGradient id="paint0_linear_87_7225" x1="16" y1="2" x2="16" y2="30" gradientUnits="userSpaceOnUse"> <stop stopColor="#37BBFE"></stop> <stop offset="1" stopColor="#007DBB"></stop> </linearGradient> </defs> </g></svg>
          <div className="grow"><div className="label">Telegram канал</div><div className="value">Телеграм канал разработчика</div></div>
          <button className="pill" onClick={() => openUrl("https://t.me/ablofko").catch(() => notify({ kind: "error", title: "Не удалось открыть ссылку", text: "https://t.me/ablofko" }, 5000),)}>Перейти</button>
        </div>
        <div className="srow">
          <div className="links-row">
            {LINKS.map((l) => (
              <button
                key={l.url}
                className="link-card glass"
                onClick={() =>
                  openUrl(l.url).catch(() =>
                    notify({ kind: "error", title: "Не удалось открыть ссылку", text: l.url }, 5000),
                  )
                }
              >
                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                  strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden>{l.icon}</svg>
                <b>{l.label}</b>
                <small>{l.hint}</small>
              </button>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}