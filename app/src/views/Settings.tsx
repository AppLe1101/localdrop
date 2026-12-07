import { useEffect, useState } from "react";
import type { ReactNode } from "react";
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

const MODES: { key: Visibility; title: string; text: string }[] = [
  {
    key: "everyone",
    title: "Все",
    text: "Принимать передачи от любых устройств в сети. Неизвестные устройства потребуют вашего подтверждения.",
  },
  {
    key: "trustedOnly",
    title: "Только доверенные",
    text: "Всё, кроме доверенных устройств, отклоняется автоматически. Другие устройства по-прежнему видят вас в сети.",
  },
  {
    key: "off",
    title: "Выключено",
    text: "Ничего не принимать и скрыть устройство из списков. Отправлять файлы можно по-прежнему.",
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

type Disc = SettingsData["discoverable"];
const DISC: { key: Disc; title: string; text: string }[] = [
  { key: "everyone", title: "Все", text: "Устройство видно на радарах всех устройств в сети." },
  { key: "trustedOnly", title: "Только доверенные", text: "Видят только устройства из вашего списка доверенных. Остальным оно не показывается." },
  { key: "nobody", title: "Никто", text: "Устройство не объявляет себя в сети. Вы по-прежнему видите других." },
];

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
          <div className="grow">
            <div className="label">Отпечаток</div>
            <div className="value">Сверяйте его при добавлении устройств</div>
          </div>
          <code className="value">{info?.fpShort}</code>
        </div>
        {!addrs || addrs.ips.length === 0 ? (
          <div className="srow"><div className="grow"><div className="label">Нет подключения к сети</div></div></div>
        ) : (
          addrs.ips.map((ip, i) => (
            <div className="srow" key={ip}>
              <div className="grow">
                <div className="label">{i === 0 ? "Основной адрес" : "Дополнительный адрес"}</div>
                {i === 0 && <div className="value">Введите его на другом устройстве: Устройства → Добавить по IP</div>}
              </div>
              <code className="value">{ip}:{addrs.port}</code>
              <button className="pill" onClick={() =>
                navigator.clipboard.writeText(`${ip}:${addrs.port}`).then(() => notify({ kind: "success", title: "Адрес скопирован" }, 1500))}>
                Копировать
              </button>
            </div>
          ))
        )}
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
              <span className="radio" />
              <span>
                <b>{m.title}</b>
                <small>{m.text}</small>
              </span>
            </button>
          ))}
        </div>
        <div className="settings-download">
      <div className="settings-subheading">Приём файлов</div>
        <div className="srow">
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
              <span className="radio" />
              <span><b>{m.title}</b><small>{m.text}</small></span>
            </button>
          ))}
        </div>
      </div>

      <div className="day">Drop Zone</div>
      <div className="group glass">
        <div className="srow">
          <div className="grow">
            <div className="label">Горячая клавиша</div>
            <div className="value">Открывает и закрывает Drop Zone из любого приложения</div>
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
          <div className="grow">
            <div className="label">Запускать при входе в систему</div>
            <div className="value">Приложение стартует свёрнутым в трей</div>
          </div>
          <button role="switch" aria-checked={data.autostart}
            className={"switch" + (data.autostart ? " on" : "")} onClick={() => toggle("autostart")} />
        </div>
        <div className="srow">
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
          <div className="grow"><div className="label">Проверять автоматически</div></div>
          <button
            role="switch"
            aria-checked={auto}
            className={"switch" + (auto ? " on" : "")}
            onClick={() => { setAutoCheck(!auto); setAuto(!auto); }}
          />
        </div>
        <div className="srow">
          <div className="grow"><div className="label">Версия LocalDrop</div></div>
          <code className="value">{ver}</code>
        </div>
      </div>

      <div className="day">О приложении</div>
      <div className="group glass">
        <div className="srow">
          <div className="grow"><div className="label">Приветствие</div><div className="value">Короткая подсказка по приложению</div></div>
          <button className="pill" onClick={() => window.dispatchEvent(new Event("ld-welcome"))}>Показать</button>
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