mod settings;
#[cfg(windows)]
mod jumplist;

use anyhow::Context;
use ld_core::{Core, Decision, DeviceInfo, Direction, Event, Payload, SendOutcome, Visibility, PROTOCOL_VERSION};
use ld_crypto::{fp_hex, fp_short, Identity, TrustStore};
use ld_discovery::{Discovery, DiscoveryEvent, Peer};
use ld_storage::{History, NewRecord, Record};
use serde::{Serialize, Deserialize};
use settings::{Discoverable, ManualPeer, Settings};
use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use std::sync::atomic::{AtomicBool, Ordering, AtomicU64};
//use std::sync::atomic::AtomicU64;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::WindowEvent;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::broadcast::error::RecvError;
use clipboard_rs::{common::RustImage, Clipboard, ClipboardContext, ContentFormat};

struct TransferMeta {
    direction: Direction,
    name: String,
    size: u64,
    peer: String,
    text: Option<String>,
    batch: Option<String>,
}

struct AppState {
    core: Arc<Core>,
    client: quinn::Endpoint,
    web: Arc<ld_web::Hub>,
    name: Mutex<String>,
    fp_hex: String,
    fp_short: String,
    port: u16,
    data_dir: PathBuf,
    peers: Arc<Mutex<HashMap<String, Peer>>>,
    discovery: Discovery,
    history: Arc<History>,
    settings: Mutex<Settings>,
    meta: Arc<Mutex<HashMap<u64, TransferMeta>>>,
    last_trusted: Mutex<Vec<String>>,
    server: quinn::Endpoint,
    known: Arc<Mutex<HashMap<String, Peer>>>,
    health: Arc<Mutex<HashMap<String, u32>>>,
    dbg: Arc<Mutex<VecDeque<String>>>,
}

impl AppState {
    fn persist(&self) -> Result<(), String> {
        self.settings
            .lock()
            .unwrap()
            .save(&self.data_dir.join("settings.json"))
            .map_err(|e| e.to_string())
    }

    fn announce(&self) {
        mark_announce();
        let vis = self.core.visibility();
        let disc = self.settings.lock().unwrap().discoverable;
        if vis == Visibility::Off || disc == Discoverable::Nobody {
            self.discovery.unannounce();
            return;
        }
        let name = self.name.lock().unwrap().clone();
        let res = if disc == Discoverable::TrustedOnly {
            let trusted: Vec<String> = self.core.devices().into_iter().filter(|d| d.trusted).map(|d| d.fingerprint).collect();
            self.discovery.announce_hidden(self.port, &self.fp_hex, &trusted)
        } else {
            self.discovery.announce(&name, self.port, &self.fp_hex)
        };
        
        if let Err(e) = res {
            eprintln!("unable to update announce: {e:#}");
        }
    }

    fn sync_known(&self) {
        self.discovery.set_known(self.core.devices().into_iter().map(|d| (d.fingerprint, d.name)).collect());
    }

    fn refresh_trust(&self) {
        self.sync_known();
        let disc = self.settings.lock().unwrap().discoverable;
        if disc != Discoverable::TrustedOnly {
            return;
        }
        let mut t: Vec<String> = self.core.devices().into_iter().filter(|d| d.trusted).map(|d| d.fingerprint).collect();
        t.sort();
        let changed = {
            let mut g = self.last_trusted.lock().unwrap();
            if *g != t { *g = t; true } else { false }
        };
        if changed {
            self.announce();
        }
    }

    fn info(&self) -> MyInfo {
        MyInfo {
            name: self.name.lock().unwrap().clone(),
            fp_short: self.fp_short.clone(),
            visibility: self.core.visibility(),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PeerDto {
    id: String,
    name: String,
    addr: String,
    fp: Option<String>,
}

impl From<&Peer> for PeerDto {
    fn from(p: &Peer) -> Self {
        Self {
            id: p.id.clone(),
            name: p.name.clone(),
            addr: p.addrs.first().map(|a| a.to_string()).unwrap_or_default(),
            fp: p.fp.clone(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MyInfo {
    name: String,
    fp_short: String,
    visibility: Visibility,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    device_name: String,
    download_dir: String,
    visibility: Visibility,
    autostart: bool,
    quit_on_close: bool,
    hotkey: String,
    discoverable: Discoverable
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Queued {
    id: u64,
    peer_id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SendResult {
    id: u64,
    outcome: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FilePreview {
    kind: &'static str,
    data: Option<String>,
    text: Option<String>,
    size: u64,
}

// COMMANDS: GLOBAL
#[tauri::command]
fn my_info(state: State<'_, AppState>) -> MyInfo {
    state.info()
}

#[tauri::command]
fn list_peers(state: State<'_, AppState>) -> Vec<PeerDto> {
    state.peers.lock().unwrap().values().map(PeerDto::from).collect()
}

#[tauri::command]
fn respond_incoming(id: u64, decision: Decision, state: State<'_, AppState>) -> bool {
    state.core.respond(id, decision)
}

const DEFAULT_PORT: u16 = 53317;

fn parse_addr(s: &str) -> Result<SocketAddr, String> {
    let s = s.trim();
    let with_port = if s.contains(':') { s.to_string() } else { format!("{s}:{DEFAULT_PORT}") };
    let a: SocketAddr = with_port
        .parse()
        .map_err(|_| "Неверный адрес. Пример: 192.168.1.20 или 192.168.1.20:53317".to_string())?;
    if !a.is_ipv4() || a.ip().is_unspecified() || a.ip().is_multicast() {
        return Err("Нужен IPv4-адрес устройства в локальной сети".into());
    }
    Ok(a)
}

async fn probe_peer(state: &AppState, addr: SocketAddr, label: &str) -> Result<Peer, String> {
    let r = state
        .core
        .probe(&state.client, addr)
        .await
        .map_err(|e| format!("Не удалось подключиться к {addr}: {e:#}"))?;
    if r.fp_hex == state.fp_hex {
        return Err("Это адрес вашего собственного устройства".into());
    }
    let name = if !label.is_empty() {
        label.to_string()
    } else {
        r.known_name.unwrap_or_else(|| addr.ip().to_string())
    };
    Ok(Peer {
        id: format!("manual:{addr}"),
        name,
        addrs: vec![addr],
        fp: Some(r.fp_hex),
        ver: PROTOCOL_VERSION,
        seen: Instant::now(),
    })
}

fn show_manual(app: &AppHandle, state: &AppState, p: Peer) {
    let dup = state
        .peers
        .lock()
        .unwrap()
        .values()
        .any(|x| !x.id.starts_with("manual:") && x.fp.is_some() && x.fp == p.fp);
    if dup {
        return;
    }
    let dto = PeerDto::from(&p);
    state.known.lock().unwrap().insert(peer_key(&p), p.clone());
    state.peers.lock().unwrap().insert(p.id.clone(), p);
    let _ = app.emit("peer-found", dto);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManualView {
    addr: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MyAddrs {
    ips: Vec<String>,
    port: u16,
}

#[tauri::command]
async fn add_manual_peer(
    app: AppHandle,
    state: State<'_, AppState>,
    addr: String,
    name: Option<String>,
) -> Result<PeerDto, String> {
    let sa = parse_addr(&addr)?;
    let label = name.unwrap_or_default().trim().to_string();
    let p = probe_peer(&state, sa, &label).await?;
    {
        let mut s = state.settings.lock().unwrap();
        s.manual_peers.retain(|m| m.addr != sa.to_string());
        s.manual_peers.push(ManualPeer { addr: sa.to_string(), name: label });
    }
    state.persist()?;
    let dto = PeerDto::from(&p);
    show_manual(&app, &state, p);
    Ok(dto)
}

#[tauri::command]
fn list_manual_peers(state: State<'_, AppState>) -> Vec<ManualView> {
    state
        .settings
        .lock()
        .unwrap()
        .manual_peers
        .iter()
        .map(|m| ManualView { addr: m.addr.clone(), name: m.name.clone() })
        .collect()
}

#[tauri::command]
fn remove_manual_peer(app: AppHandle, addr: String, state: State<'_, AppState>) -> Result<(), String> {
    state.settings.lock().unwrap().manual_peers.retain(|m| m.addr != addr);
    state.persist()?;
    let id = format!("manual:{addr}");
    if state.peers.lock().unwrap().remove(&id).is_some() {
        let _ = app.emit("peer-lost", id);
    }
    Ok(())
}

#[tauri::command]
fn my_addresses(state: State<'_, AppState>) -> MyAddrs {
    MyAddrs { ips: ld_web::lan_ips(), port: state.port }
}

fn spawn_manual_refresh(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        loop {
            if let Some(state) = app.try_state::<AppState>() {
                let list = state.settings.lock().unwrap().manual_peers.clone();
                for m in list {
                    let Ok(sa) = m.addr.parse::<SocketAddr>() else { continue };
                    match probe_peer(&state, sa, &m.name).await {
                        Ok(p) => show_manual(&app, &state, p),
                        Err(_) => {
                            let id = format!("manual:{sa}");
                            if state.peers.lock().unwrap().remove(&id).is_some() {
                                let _ = app.emit("peer-lost", id);
                            }
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

static T0: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
static LAST_REBROWSE: AtomicU64 = AtomicU64::new(0);

fn peer_key(p: &Peer) -> String {
    p.fp.clone().unwrap_or_else(|| p.id.clone())
}

fn dlog(log: &Mutex<VecDeque<String>>, msg: impl AsRef<str>) {
    let t = T0.get_or_init(Instant::now).elapsed().as_secs_f32();
    let line = format!("+{t:7.1} c  {}", msg.as_ref());
    eprintln!("{line}");
    let mut g = log.lock().unwrap();
    if g.len() >= 300 {
        g.pop_front();
    }
    g.push_back(line);
}

#[derive(Serialize, Deserialize)]
struct CachedPeer {
    id: String,
    name: String,
    addrs: Vec<String>,
    fp: Option<String>,
    ver: u16,
}

fn load_peer_cache(dd: &Path) -> HashMap<String, Peer> {
    let list: Vec<CachedPeer> = std::fs::read(dd.join("peer_cache.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    list.into_iter()
        .filter_map(|c| {
            let addrs: Vec<SocketAddr> = c.addrs.iter().filter_map(|a| a.parse().ok()).collect();
            if addrs.is_empty() {
                return None;
            }
            let p = Peer { id: c.id, name: c.name, addrs, fp: c.fp, ver: c.ver, seen: Instant::now() };
            Some((peer_key(&p), p))
        })
        .collect()
}

fn save_peer_cache(dd: &Path, known: &HashMap<String, Peer>) {
    let list: Vec<CachedPeer> = known
        .values()
        .map(|p| CachedPeer {
            id: p.id.clone(),
            name: p.name.clone(),
            addrs: p.addrs.iter().map(|a| a.to_string()).collect(),
            fp: p.fp.clone(),
            ver: p.ver,
        })
        .collect();
    if let  Ok(b) = serde_json::to_vec(&list) {
        let _ = std::fs::write(dd.join("peer_cache.json"), b);
    }
}

async fn probe_alive(s: &AppState, p: &Peer) -> bool {
    for a in p.addrs.iter().take(3) {
        if let Ok(r) = s.core.probe(&s.client, *a).await {
            if p.fp.as_deref().map_or(true, |f| f == r.fp_hex) {
                return true;
            }
        }
    }
    false
}

async fn settle(app: &AppHandle, p: Peer, strict: bool) {
    let Some(s) = app.try_state::<AppState>() else { return };
    let key = peer_key(&p);
    if probe_alive(&s, &p).await {
        s.health.lock().unwrap().remove(&key);
        let dup = s.peers.lock().unwrap().values().any(|x| x.id != p.id && x.fp.is_some() && x.fp == p.fp);
        let present = s.peers.lock().unwrap().contains_key(&p.id);
        if !present && !dup {
            dlog(&s.dbg, format!("return to radar: {} (check passed)", p.name));
            let dto = PeerDto::from(&p);
            s.peers.lock().unwrap().insert(p.id.clone(), p);
            let _ = app.emit("peer-found", dto);
        }
        return;
    }
    let n = {
        let mut h = s.health.lock().unwrap();
        let e = h.entry(key.clone()).or_insert(0);
        *e += 1;
        *e
    };
    let remove_after = if strict { 5 } else { 6 };
    if n >= remove_after {
        if s.peers.lock().unwrap().remove(&p.id).is_some() {
            s.health.lock().unwrap().remove(&key);
            dlog(&s.dbg, format!("removed from radar: {} (unreachable, failed probes: {n})", p.name));
            let _ = app.emit("peer-lost", p.id.clone());
        }
    } else {
        dlog(&s.dbg, format!("probe failed for {} ({n}/{remove_after}); keeping visible", p.name));
    }
}

fn spawn_peer_health(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let mut round = 0u32;
        loop {
            if let Some(s) = app.try_state::<AppState>() {
                round += 1;
                if round % 6 == 0 {
                    let _ = s.discovery.rebrowse();
                }
                let list: Vec<Peer> = s.known.lock().unwrap().values().cloned().collect();
                for p in list {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move { settle(&app, p, false).await });
                }
            }
            tokio::time::sleep(Duration::from_secs(8)).await;
        }
    });
}

#[tauri::command]
fn discovery_log(state: State<'_, AppState>) -> Vec<String> {
    state.dbg.lock().unwrap().iter().cloned().collect()
}

async fn run_send(
    app: &AppHandle,
    state: &AppState,
    peer_id: String,
    payload: Payload,
    label: String,
    text: Option<String>,
    allow_conflict: bool,
    batch: Option<String>
) -> Result<SendResult, String> {
    let peer = state
        .peers
        .lock()
        .unwrap()
        .get(&peer_id)
        .cloned()
        .ok_or("Devise not available anymore")?;
    if peer.ver != PROTOCOL_VERSION {
        return Err(format!(
            "«{}» using other version of LocalDrop. Update app on both devices.",
            peer.name
        ));
    }
    let my_name = state.name.lock().unwrap().clone();
    let id = state.core.next_id();
    state.meta.lock().unwrap().insert(
        id,
        TransferMeta { direction: Direction::Send, name: label.clone(), size: 0, peer: peer.name.clone(), text, batch },
    );
    let _ = app.emit("send-queued", Queued { id, peer_id, name: label });

    let r = state
        .core
        .send(&state.client, &peer.addrs, payload, &my_name, Some(&peer.name), allow_conflict, id)
        .await;
    let outcome = match r {
        Ok(SendOutcome::Sent) => "sent",
        Ok(SendOutcome::Rejected) => "rejected",
        Ok(SendOutcome::NameConflict) => {
            state.meta.lock().unwrap().remove(&id);
            "nameConflict"
        },
        Ok(SendOutcome::Cancelled) => "cancelled",
        Err(_) => "failed"
    };
    Ok(SendResult { id, outcome })
}

#[tauri::command]
async fn send_files(
    app: AppHandle,
    state: State<'_, AppState>,
    peer_id: String,
    paths: Vec<String>,
    allow_conflict: bool,
    batch: Option<String>
) -> Result<SendResult, String> {
    if paths.is_empty() {
        return Err("Nothing to send".into());
    }
    let label = if paths.len() == 1 {
        Path::new(&paths[0]).file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string()
    } else {
        format!("Items: {}", paths.len())
    };
    let payload = Payload::Paths(paths.into_iter().map(PathBuf::from).collect());
    run_send(&app, &state, peer_id, payload, label, None, allow_conflict, batch).await
}

#[tauri::command]
async fn send_text(
    app: AppHandle,
    state: State<'_, AppState>,
    peer_id: String,
    text: String,
    allow_conflict: bool,
    batch: Option<String>
) -> Result<SendResult, String> {
    if text.trim().is_empty() {
        return Err("Text is empty".into());
    }
    run_send(&app, &state, peer_id, Payload::Text(text.clone()), "Text".into(), Some(text), allow_conflict, batch).await
}

// COMMANDS: DEVICES
#[tauri::command]
fn list_devices(state: State<'_, AppState>) -> Vec<DeviceInfo> {
    state.core.devices()
}

#[tauri::command]
fn forget_device(prefix: String, state: State<'_, AppState>) -> Result<usize, String> {
    let r = state.core.forget(&prefix).map_err(|e| e.to_string());
    state.refresh_trust();
    r
}

#[tauri::command]
fn set_device_trusted(fingerprint: String, trusted: bool, state: State<'_, AppState>) -> Result<bool, String> {
    let r = state.core.set_trusted(&fingerprint, trusted).map_err(|e| e.to_string());
    state.refresh_trust();
    r
}

#[tauri::command]
fn rename_device(fingerprint: String, name: String, state: State<'_, AppState>) -> Result<bool, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Name cannot be empty".into());
    }
    let r = state.core.rename_device(&fingerprint, name).map_err(|e| e.to_string());
    state.refresh_trust();
    r
}

// COMMANDS: HISTORY
#[tauri::command]
fn list_history(limit: Option<u32>, state: State<'_, AppState>) -> Result<Vec<Record>, String> {
    state.history.list(limit.unwrap_or(200)).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_history(id: i64, state: State<'_, AppState>) -> Result<(), String> {
    state.history.delete(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    state.history.clear().map_err(|e| e.to_string())
}

// COMMANDS: SETTINGS
#[tauri::command]
fn get_settings(app: AppHandle, state: State<'_, AppState>) -> SettingsView {
    let (quit_on_close, hotkey, discoverable) = {
        let s = state.settings.lock().unwrap();
        (s.quit_on_close, current_hotkey(&s), s.discoverable)
    };

    SettingsView {
        device_name: state.name.lock().unwrap().clone(),
        download_dir: state.core.download_dir().display().to_string(),
        visibility: state.core.visibility(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        quit_on_close,
        hotkey,
        discoverable,
    }
}

#[tauri::command]
fn set_device_name(name: String, state: State<'_, AppState>) -> Result<MyInfo, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Name cannot be empty".into());
    }
    if name.chars().count() > 40 {
        return Err("Name too long (max 40 symbols)".into());
    }
    state.web.set_device_name(&name);
    *state.name.lock().unwrap() = name.clone();
    state.settings.lock().unwrap().device_name = Some(name);
    state.persist()?;
    state.announce();
    
    Ok(state.info())
}

#[tauri::command]
fn set_visibility(app: AppHandle, mode: Visibility, state: State<'_, AppState>) -> Result<MyInfo, String> {
    apply_visibility(&app, mode)?;
    Ok(state.info())
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let m = app.autolaunch();
    if enabled { m.enable() } else { m.disable() }.map_err(|e| e.to_string())
}

#[tauri::command]
fn set_quit_on_close(quit: bool, state: State<'_, AppState>) -> Result<(), String> {
    state.settings.lock().unwrap().quit_on_close = quit;
    state.persist()
}

#[tauri::command]
fn hide_dropzone(app: AppHandle) {
    hide_dz(&app);
}

#[tauri::command]
async fn web_share(
    state: State<'_, AppState>,
    paths: Vec<String>,
    ttl_minutes: u32,
    max_downloads: Option<u32>,
    pin: Option<String>,
) -> Result<ld_web::SessionView, String> {
    let ttl = Duration::from_secs(ttl_minutes.clamp(1, 1440) as u64 * 60);
    let paths = paths.into_iter().map(PathBuf::from).collect();
    state
        .web
        .create_share(paths, ttl, max_downloads.map(|m| m.clamp(1, 1000)), pin)
        .await
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn web_receive(
    state: State<'_, AppState>,
    ttl_minutes: u32,
    max_mb: Option<u64>,
    pin: Option<String>
) -> Result<ld_web::SessionView, String> {
    let ttl = Duration::from_secs(ttl_minutes.clamp(1, 1440) as u64 * 60);
    let dir = state.core.download_dir().join("Из браузера");
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    state
        .web
        .create_receive(dir, ttl, max_mb.map(|m| m.saturating_mul(1024 * 1024)), pin)
        .await
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn web_sessions(state: State<'_, AppState>) -> Vec<ld_web::SessionView> {
    state.web.list()
}

#[tauri::command]
fn web_close(id: String, state: State<'_, AppState>) -> bool {
    state.web.close(&id)
}

#[tauri::command]
fn qr_svg(text: String) -> Result<String, String> {
    ld_web::qr_svg(&text).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_discoverable(mode: Discoverable, state: State<'_, AppState>) -> Result<(), String> {
    state.settings.lock().unwrap().discoverable = mode;
    state.persist()?;
    state.announce();
    Ok(())
}

static TRAY_OK: AtomicBool = AtomicBool::new(false);
static DZ_POS: Mutex<Option<(i32, i32)>> = Mutex::new(None);
static SELF_SEEN: AtomicBool = AtomicBool::new(false);
static ANNOUNCE_AT: AtomicU64 = AtomicU64::new(0);

struct TrayItems(Vec<(Visibility, CheckMenuItem<tauri::Wry>)>);

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn mark_announce() {
    SELF_SEEN.store(false, Ordering::Relaxed);
    ANNOUNCE_AT.store(now_secs(), Ordering::Relaxed);
}

const DEFAULT_HOTKEY: &str = "CommandOrControl+Alt+D";

fn current_hotkey(s: &Settings) -> String {
    s.dropzone_hotkey.clone().unwrap_or_else(|| DEFAULT_HOTKEY.into())
}

fn register_hotkey(app: &AppHandle, accel: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    gs.unregister_all().map_err(|e| e.to_string())?;
    if accel.is_empty() {
        return Ok(());
    }
    gs.on_shortcut(accel, |app, _, event| {
        if event.state() == ShortcutState::Pressed {
            toggle_dropzone(app);
        }
    })
    .map_err(|e| format!("Unable to set «{accel}»: {e}"))
}

fn save_dz_pos(app: &AppHandle) {
    let pos = *DZ_POS.lock().unwrap();
    let (Some(p), Some(s)) = (pos, app.try_state::<AppState>()) else { return };
    s.settings.lock().unwrap().dz_pos = Some(p);
    let _ = s.persist();
}

fn dz_on_screen(app: &AppHandle, x: i32, y: i32) -> bool {
    app.available_monitors().unwrap_or_default().iter().any(|m| {
        let (p, s) = (m.position(), m.size());
        x >= p.x - 40 && y >= p.y - 10 && x < p.x + s.width as i32 - 120 && y < p.y + s.height as i32 - 60
    })
}

fn hide_dz(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("dropzone") {
        save_dz_pos(app);
        let _ = w.hide();
    }
}

fn show_dropzone(app: &AppHandle) {
    let Some(w) = app.get_webview_window("dropzone") else {return};
    let saved = app.try_state::<AppState>().and_then(|s| {
        let p = s.settings.lock().unwrap().dz_pos;
        p
    });
    match saved.filter(|(x, y)| dz_on_screen(app, *x, *y)) {
        Some((x, y)) => {
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
        None => {
            if let (Ok(Some(m)), Ok(win)) = (app.primary_monitor(), w.outer_size()) {
                let (s, p) = (m.size(), m.position());
                let x = p.x + s.width as i32 - win.width as i32 - 24;
                let y = p.y + s.height as i32 - win.height as i32 - 100;
                let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
            }
        }
    }
    let _ = w.show();
    let _ = w.set_focus();
    let _ = app.emit_to("dropzone", "dz-shown", ());
}

fn toggle_dropzone(app: &AppHandle) {
    let Some(w) = app.get_webview_window("dropzone") else {return};
    if w.is_visible().unwrap_or(false) {
        hide_dz(app);
    } else {
        show_dropzone(app);
    }
}

fn paste_dropzone(app: &AppHandle) {
    show_dropzone(app);
    let _ = app.emit_to("dropzone", "dz-paste", ());
}

fn has_arg(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn handle_launch(app: &AppHandle, args: &[String]) {
    if has_arg(args, "--quit") {
        app.exit(0);
        return;
    }
    if has_arg(args, "--dz-paste") {
        paste_dropzone(app);
        return;
    }
    let p = paths_from_args(args);
    if p.is_empty() {
        show_main(app);
    } else {
        queue_paths(app, p);
    }
}

#[tauri::command]
fn set_hotkey(app: AppHandle, accel: String, state: State<'_, AppState>) -> Result<String, String> {
    let accel = accel.trim().to_string();
    let old = current_hotkey(&state.settings.lock().unwrap());
    if let Err(e) = register_hotkey(&app, &accel) {
        let _ = register_hotkey(&app, &old);
        return Err(e);
    }
    state.settings.lock().unwrap().dropzone_hotkey = Some(accel.clone());
    state.persist()?;
    Ok(accel)
}

fn apply_visibility(app: &AppHandle, mode: Visibility) -> Result<(), String> {
    let state = app.state::<AppState>();
    state.core.set_visibility(mode);
    state.settings.lock().unwrap().visibility = mode;
    state.persist()?;
    state.announce();
    sync_tray(app);
    let _ = app.emit("info-changed", ());
    Ok(())
}

fn sync_tray(app: &AppHandle) {
    let (Some(state), Some(items)) = (app.try_state::<AppState>(), app.try_state::<TrayItems>()) else {
        return;
    };
    let cur = state.core.visibility();
    for (mode, item) in &items.0 {
        let _ = item.set_checked(*mode == cur);
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let cur = app.state::<AppState>().core.visibility();

    let show = MenuItem::with_id(app, "show", "Открыть LocalDrop", true, None::<&str>)?;
    let dz = MenuItem::with_id(app, "dropzone", "Drop Zone", true, None::<&str>)?;
    let dzc = MenuItem::with_id(app, "dz_clip", "Отправить буфер обмена", true, None::<&str>)?;
    let mut items = Vec::new();
    for (mode, id, label) in [
        (Visibility::Everyone, "vis_everyone", "Все"),
        (Visibility::TrustedOnly, "vis_trusted", "Только доверенные"),
        (Visibility::Off, "vis_off", "Выключено"),
    ] {
        items.push((mode, CheckMenuItem::with_id(app, id, label, true, mode == cur, None::<&str>)?));
    }
    let refs: Vec<&dyn IsMenuItem<tauri::Wry>> = items.iter().map(|(_, i)| i as &dyn IsMenuItem<tauri::Wry>).collect();
    let submenu = Submenu::with_items(app, "Приём файлов", true, &refs)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &dz, &dzc, &submenu, &sep, &quit])?;

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("LocalDrop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "dropzone" => toggle_dropzone(app),
            "dz_clip" => paste_dropzone(app),
            "vis_everyone" => { let _ = apply_visibility(app, Visibility::Everyone); }
            "vis_trusted" => { let _ = apply_visibility(app, Visibility::TrustedOnly); }
            "vis_off" => { let _ = apply_visibility(app, Visibility::Off); }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, ..} = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(TrayItems(items));
    Ok(())
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn spawn_watchdog(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last = now_secs();
        let mut ips = ld_web::lan_ips();
        let mut tick = tokio::time::interval(Duration::from_secs(5));
        loop {
            tick.tick().await;
            let now = now_secs();
            let slept = now.saturating_sub(last) > 15;
            last = now;
            let cur = ld_web::lan_ips();
            let changed = cur != ips;
            ips = cur;
            if !(slept || changed) {
                continue;
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
            ips = ld_web::lan_ips();
            if let Some(s) = app.try_state::<AppState>() {
                if let Err(e) = s.discovery.restart() {
                    eprintln!("не удалось перезапустить обнаружение: {e:#}");
                }
                let _ = ld_transport::rebind(&s.server, s.port);
                let _ = ld_transport::rebind(&s.client, 0);
            }
        }
    });
}

#[derive(Default)]
struct ExternalPaths {
    list: Mutex<Vec<String>>,
    generation: AtomicU64,
}

fn paths_from_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--send" {
            if let Some(p) = it.next() {
                out.push(p.clone());
            }
        }
    }
    out
}

fn queue_paths(app: &AppHandle, paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }
    let st = app.state::<ExternalPaths>();
    st.list.lock().unwrap().extend(paths);
    let generation = st.generation.fetch_add(1, Ordering::Relaxed) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        if app.state::<ExternalPaths>().generation.load(Ordering::Relaxed) != generation {
            return;
        }
        show_main(&app);
        let _ = app.emit("external-files", ());
    });
}

#[tauri::command]
async fn file_preview(path: String, big: bool) -> Result<FilePreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = PathBuf::from(&path);
        let meta = std::fs::metadata(&p).map_err(|_| "Файл не найден".to_string())?;
        let ext = ld_core::ext_of(&p);
        let mut out = FilePreview { kind: "other", data: None, text: None, size: meta.len() };
        if ld_core::is_image_ext(&ext) && meta.len() <= ld_core::MAX_IMG_SRC {
            let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
            if let Some(d) = ld_core::thumb_data_url(&bytes, if big { 1400 } else { 160 }) {
                out.kind = "image";
                out.data = Some(d);
            }
        } else if ld_core::is_text_ext(&ext) {
            if let Some(t) = ld_core::text_head(&p, if big { 6000 } else { 300 }) {
                out.kind = "text";
                out.text = Some(t);
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_path(app: AppHandle, path: String) -> Result<(), String> {
    app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn take_external_files(app: AppHandle) -> Vec<String> {
    let st = app.state::<ExternalPaths>();
    let list: Vec<String> = st.list.lock().unwrap().drain(..).collect();
    list.into_iter().filter(|p| Path::new(p).exists()).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClipData {
    files: Vec<String>,
    text: Option<String>,
}

fn clean_path(s: &str) -> String {
    let Some(rest) = s.strip_prefix("file://") else { return s.to_string() };
    let b = rest.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                o.push(v);
                i += 3;
                continue;
            }
        }
        o.push(b[i]);
        i += 1;
    }
    let p = String::from_utf8_lossy(&o).into_owned();
    // file:///C:/x -> C:/x
    if p.len() > 2 && p.as_bytes()[0] == b'/' && p.as_bytes()[2] == b':' { p[1..].to_string() } else { p }
}

fn sweep(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if old.map_or(false, |d| d.as_secs() > 86_400) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[tauri::command]
fn read_clipboard(state: State<'_, AppState>) -> Result<ClipData, String> {
    let ctx = ClipboardContext::new().map_err(|e| e.to_string())?;
    let mut out = ClipData { files: Vec::new(), text: None };

    if ctx.has(ContentFormat::Files) {
        if let Ok(list) = ctx.get_files() {
            out.files = list.iter().map(|s| clean_path(s)).filter(|p| Path::new(p).exists()).collect();
        }
    }
    if out.files.is_empty() && ctx.has(ContentFormat::Image) {
        let img = ctx.get_image().map_err(|e| e.to_string())?;
        let dir = state.data_dir.join("clipboard");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        sweep(&dir);
        let path = dir.join(format!("Buffer-{}.png", now_secs()));
        img.save_to_path(&path.to_string_lossy()).map_err(|e| e.to_string())?;
        out.files.push(path.display().to_string());
    }
    if out.files.is_empty() && ctx.has(ContentFormat::Text) {
        out.text = ctx.get_text().ok();
    }
    Ok(out)
}

/// Empty row - fallback to default dir
#[tauri::command]
fn set_download_dir(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let path = path.trim().to_string();
    let dir = if path.is_empty() { default_downloads(&state.data_dir) } else { PathBuf::from(&path) };
    std::fs::create_dir_all(&dir).map_err(|e| format!("Unable to use folder: {e}"))?;
    state.core.set_download_dir(dir.clone());
    state.settings.lock().unwrap().download_dir = if path.is_empty() { None } else { Some(path) };
    state.persist()?;
    Ok(dir.display().to_string())
}

// Cancel
#[tauri::command]
fn cancel_transfer(id: u64, state: State<'_, AppState>) -> bool {
    state.core.cancel(id)
}

// HISTORY
fn record(history: &History, meta: &Mutex<HashMap<u64, TransferMeta>>, app: &AppHandle, e: &Event) {
    let mut m = meta.lock().unwrap();
    let mut entry: Option<NewRecord> = None;
    match e {
        Event::Incoming { id, sender, name, size, known_name, .. } => {
            m.insert(
                *id,
                TransferMeta {
                    direction: Direction::Receive,
                    name: name.clone(),
                    size: *size,
                    peer: known_name.clone().unwrap_or_else(|| sender.clone()),
                    text: None,
                    batch: None,
                },
            );
        }
        Event::Started { id, direction, name, size, peer_name } => {
            let (text, batch) = m.get(id).map(|t| (t.text.clone(), t.batch.clone())).unwrap_or((None, None));
            m.insert(
                *id,
                TransferMeta { direction: *direction, name: name.clone(), size: *size, peer: peer_name.clone(), text, batch },
            );
        }
        Event::TextReceived { id, text } => {
            if let Some(t) = m.get_mut(id) {
                t.text = Some(text.clone());
            }
        }
        Event::Finished { id, path } => {
            if let Some(t) = m.remove(id) {
                entry = Some(make_record(t, "done", path.clone(), None));
            }
        }
        Event::Rejected { id } => {
            if let Some(t) = m.remove(id) {
                entry = Some(make_record(t, "rejected", None, None));
            }
        }
        Event::Cancelled { id } => {
            if let Some(t) = m.remove(id) {
                entry = Some(make_record(t, "cancelled", None, None));
            }
        }
        Event::Failed { id, error } => {
            if let Some(t) = m.remove(id) {
                entry = Some(make_record(t, "failed", None, Some(error.clone())));
            }
        }
        _ => {}
    }
    drop(m);
    if let Some(r) = entry {
        if history.add(&r).is_ok() {
            let _ = app.emit("history-changed", ());
        }
    }
}

fn record_web(history: &History, app: &AppHandle, e: &ld_web::WebEvent) {
    let r = match e {
        ld_web::WebEvent::Downloaded { name, size, ip, .. } => NewRecord {
            direction: "send".into(),
            name: name.clone(),
            size: *size,
            peer: format!("Браузер ({ip})"),
            status: "done".into(),
            path: None,
            error: None,
            text: None,
            batch: None,
        },
        ld_web::WebEvent::Uploaded { name, size, ip, path, .. } => NewRecord {
            direction: "receive".into(),
            name: name.clone(),
            size: *size,
            peer: format!("Браузер ({ip})"),
            status: "done".into(),
            path: Some(path.clone()),
            error: None,
            text: None,
            batch: None,
        },
        _ => return,
    };
    if history.add(&r).is_ok() {
        let _ = app.emit("history-changed", ());
    }
}

fn make_record(t: TransferMeta, status: &str, path: Option<String>, error: Option<String>) -> NewRecord {
    let direction = match t.direction {
        Direction::Send => "send",
        Direction::Receive => "receive",
    };
    NewRecord {
        direction: direction.into(),
        name: t.name,
        size: t.size,
        peer: t.peer,
        status: status.into(),
        path,
        error,
        text: t.text,
        batch: t.batch
    }
}

#[tauri::command]
fn save_file(path: String, data: Vec<u8>) -> Result<(), String> {
    std::fs::write(&path, data).map_err(|e| format!("Не удалось сохранить: {e}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NetStatus {
    /// "noLan" | "noDiscovery" | null
    problem: Option<&'static str>,
}

#[tauri::command]
fn net_status(state: State<'_, AppState>) -> NetStatus {
    if ld_web::lan_ips().is_empty() {
        return NetStatus { problem: Some("noLan") };
    }
    let announcing = state.core.visibility() != Visibility::Off && state.settings.lock().unwrap().discoverable == Discoverable::Everyone;
    let age = now_secs().saturating_sub(ANNOUNCE_AT.load(Ordering::Relaxed));
    if announcing && !SELF_SEEN.load(Ordering::Relaxed) && age >= 12 {
        return NetStatus { problem: Some("noDiscovery") };
    }
    NetStatus { problem: None }
}

#[tauri::command]
fn restart_discovery(state: State<'_, AppState>) -> Result<(), String> {
    mark_announce();
    state.discovery.restart().map_err(|e| e.to_string())
}

#[tauri::command]
fn open_network_settings() {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork")
            .spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("control").arg("firewall.cpl").spawn();
    }
}

// INITIALIZE
fn default_downloads(dd: &Path) -> PathBuf {
    dirs::download_dir().unwrap_or_else(|| dd.join("downloads")).join("LocalDrop")
}

async fn init(app: AppHandle) -> anyhow::Result<AppState> {
    let profile = std::env::var("LOCALDROP_PROFILE").unwrap_or_else(|_| "app".into());
    let dd = dirs::data_dir()
        .context("unable to initialize data directory")?
        .join("localdrop")
        .join(profile);
    std::fs::create_dir_all(&dd)?;

    let settings = Settings::load(&dd.join("settings.json"));
    let name = settings
        .device_name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| {
            std::env::var("LOCALDROP_NAME")
                .ok()
                .or_else(|| hostname::get().ok().and_then(|h| h.into_string().ok()))
                .unwrap_or_else(|| "LocalDrop".into())
        });

    let id = Identity::load_or_create(&dd.join("identity"))?;
    let store = TrustStore::load(dd.join("trusted.json"))?;
    let core = Core::new(id.fingerprint, store);
    core.set_visibility(settings.visibility);
    let my_fp = fp_hex(&id.fingerprint);

    let server = ld_transport::server_endpoint(SocketAddr::from(([0, 0, 0, 0], 53317)), &id).or_else(|_| ld_transport::server_endpoint(SocketAddr::from(([0, 0, 0, 0], 0)), &id))?;
    let port = server.local_addr()?.port();
    let client = ld_transport::client_endpoint(&id)?;

    let server_handle = server.clone();

    let downloads = settings
        .download_dir
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| default_downloads(&dd));
    {
        let core = core.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = core.run_receiver(server, downloads).await {
                eprintln!("receiver stopped: {e:#}");
            }
        });
    }

    let history = Arc::new(History::open(&dd.join("history.db"))?);
    let meta: Arc<Mutex<HashMap<u64, TransferMeta>>> = Arc::default();

    {
        let mut rx = core.subscribe();
        let app = app.clone();
        let history = history.clone();
        let meta = meta.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(e) => {
                        if let Event::Incoming { .. } = &e {
                            show_main(&app);
                            if matches!(e, Event::Started { .. }) {
                                if let Some(s) = app.try_state::<AppState>() { s.refresh_trust(); } 
                            }
                        }
                        record(&history, &meta, &app, &e);
                        let _ = app.emit("core-event", &e);
                    }
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                }
            }
        });
    }

    let web = ld_web::Hub::new(name.clone());
    tauri::async_runtime::spawn(web.clone().run_reaper());
    {
        let mut rx = web.subscribe();
        let app = app.clone();
        let history = history.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(e) => {
                        record_web(&history, &app, &e);
                        let _ = app.emit("web-event", &e);
                    }
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                }
            }
        });
    }

    let known: Arc<Mutex<HashMap<String, Peer>>> = Arc::new(Mutex::new(load_peer_cache(&dd)));
    let health: Arc<Mutex<HashMap<String, u32>>> = Arc::default();
    let dbg: Arc<Mutex<VecDeque<String>>> = Arc::default();

    // searching devices
    let discovery = Discovery::new()?;
    discovery.set_identity(&my_fp);
    discovery.set_known(core.devices().into_iter().map(|d| (d.fingerprint, d.name)).collect());
    let mut rx = discovery.browse()?;
    let peers: Arc<Mutex<HashMap<String, Peer>>> = Arc::default();
    {
        let peers = peers.clone();
        let known = known.clone();
        let health = health.clone();
        let dbg = dbg.clone();
        let app = app.clone();
        let my_fp = my_fp.clone();
        let dd = dd.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(ev) = rx.recv().await {
                match ev {
                    DiscoveryEvent::Found(p) => {
                        if p.fp.as_deref() == Some(my_fp.as_str()) {
                            SELF_SEEN.store(true, Ordering::Relaxed);
                            continue; // this device
                        }
                        dlog(&dbg, format!("mDNS: found {} {:?} v{}", p.name, p.addrs, p.ver));
                        if let Some(fp) = &p.fp {
                            let dups: Vec<String> = peers
                                .lock()
                                .unwrap()
                                .values()
                                .filter(|x| x.id.starts_with("manual:") && x.fp.as_ref() == Some(fp))
                                .map(|x| x.id.clone())
                                .collect();
                            for id in dups {
                                peers.lock().unwrap().remove(&id);
                                let _ = app.emit("peer-lost", id);
                            }
                        }
                        health.lock().unwrap().remove(&peer_key(&p));
                        let changed = {
                            let mut k = known.lock().unwrap();
                            let key = peer_key(&p);
                            let ch = k.get(&key).map_or(true, |o| o.addrs != p.addrs || o.name != p.name || o.id != p.id);
                            k.insert(key, p.clone());
                            if k.len() > 64 {
                                if let Some(old) = k.iter().min_by_key(|(_, v)| v.seen).map(|(k, _)| k.clone()) {
                                    k.remove(&old);
                                }
                            }
                            ch
                        };
                        if changed {
                            save_peer_cache(&dd, &known.lock().unwrap());
                        }
                        let dto = PeerDto::from(&p);
                        peers.lock().unwrap().insert(p.id.clone(), p);
                        let _ = app.emit("peer-found", dto);
                    }
                    DiscoveryEvent::Lost(id) => {
                        dlog(&dbg, format!("mDNS: lost {id}"));
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            tokio::time::sleep(Duration::from_millis(800)).await;
                            let Some(s) = app.try_state::<AppState>() else { return };
                            let now = now_secs();
                            if now >= LAST_REBROWSE.load(Ordering::Relaxed) + 3 {
                                LAST_REBROWSE.store(now, Ordering::Relaxed);
                                let _ = s.discovery.rebrowse();
                            }
                            tokio::time::sleep(Duration::from_millis(2500)).await;
                            let cur = s.peers.lock().unwrap().get(&id).cloned();
                            if let Some(p) = cur {
                                settle(&app, p, true).await;
                            }
                        });
                    }
                    DiscoveryEvent::Reset => {
                        dlog(&dbg, "discovery restarted (keeping peers; revalidating)");
                        let _ = app.emit("discovery-reset", ());
                        if let Some(s) = app.try_state::<AppState>() {
                            let list: Vec<Peer> = s.known.lock().unwrap().values().cloned().collect();
                            for p in list {
                                let app = app.clone();
                                tauri::async_runtime::spawn(async move { settle(&app, p, false).await; });
                            }
                        }
                    }
                }
            }
        });
    }

    Ok(AppState {
        core,
        client,
        web,
        name: Mutex::new(name),
        fp_hex: my_fp,
        fp_short: fp_short(&id.fingerprint),
        port,
        data_dir: dd,
        peers,
        discovery,
        history,
        settings: Mutex::new(settings),
        meta,
        last_trusted: Mutex::new(Vec::new()),
        server: server_handle,
        known,
        health,
        dbg
    })
}

fn spawn_health(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut fails = 0u32;
        loop {
            tokio::time::sleep(Duration::from_secs(20)).await;
            let Some(s) = app.try_state::<AppState>() else { continue };
            if s.core.self_check(&s.client, s.port).await {
                fails = 0;
                continue;
            }
            fails += 1;
            if fails >= 2 {
                fails = 0;
                eprintln!("приём не отвечает: пересоздаём сокеты");
                let _ = ld_transport::rebind(&s.server, s.port);
                let _ = ld_transport::rebind(&s.client, 0);
                let _ = s.discovery.restart();
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(windows)]
    jumplist::install();

    let mut builder = tauri::Builder::default().manage(ExternalPaths::default());
    if std::env::var("LOCALDROP_PROFILE").is_err() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            handle_launch(app, &args);
        }));
    }
    
    builder
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let state = tauri::async_runtime::block_on(init(app.handle().clone()))?;
            app.manage(state);
            {
                let st = app.state::<AppState>();
                st.sync_known();
                st.announce();
            }
            spawn_watchdog(app.handle().clone());
            spawn_manual_refresh(app.handle().clone());
            spawn_peer_health(app.handle().clone());
            spawn_health(app.handle().clone());
            let args: Vec<String> = std::env::args().collect();
            queue_paths(app.handle(), paths_from_args(&args));
            match build_tray(app.handle()) {
                Ok(()) => TRAY_OK.store(true, Ordering::Relaxed),
                Err(e) => eprintln!("tray icon creation failed: {e}"),
            }
            let hk = current_hotkey(&app.state::<AppState>().settings.lock().unwrap());
            if let Err(e) = register_hotkey(app.handle(), &hk) {
                eprintln!("hotkey: {e}");
            }
            let minimized = has_arg(&args, "--minimized");
            if has_arg(&args, "--quit") {
                app.handle().exit(0);
            } else if has_arg(&args, "--dz-paste") {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(900)).await;
                    paste_dropzone(&handle);
                });
            } else if !(minimized && TRAY_OK.load(Ordering::Relaxed)) {
                show_main(app.handle());
            }
            #[cfg(target_os = "macos")]
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_decorations(true);
                let _ = w.set_title_bar_style(tauri::TitleBarStyle::Overlay);
                let _ = w.set_title("");
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Moved(pos) if window.label() == "dropzone" => {
                *DZ_POS.lock().unwrap() = Some((pos.x, pos.y));
            }
            WindowEvent::CloseRequested { api, .. } => {
                if window.label() == "dropzone" {
                    api.prevent_close();
                    hide_dz(window.app_handle());
                    return;
                }
                let quit = window
                    .app_handle()
                    .try_state::<AppState>()
                    .map(|s| s.settings.lock().unwrap().quit_on_close)
                    .unwrap_or(false);
                if TRAY_OK.load(Ordering::Relaxed) && !quit {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            my_info,
            list_peers,
            respond_incoming,
            send_files,
            send_text,
            list_devices,
            forget_device,
            set_device_trusted,
            rename_device,
            list_history,
            delete_history,
            clear_history,
            get_settings,
            set_device_name,
            set_visibility,
            set_download_dir,
            hide_dropzone,
            set_autostart,
            set_quit_on_close,
            set_hotkey,
            web_share,
            web_receive,
            web_sessions,
            web_close,
            qr_svg,
            read_clipboard,
            take_external_files,
            save_file,
            net_status,
            restart_discovery,
            open_network_settings,
            set_discoverable,
            cancel_transfer,
            add_manual_peer,
            list_manual_peers,
            remove_manual_peer,
            my_addresses,
            file_preview,
            open_path,
            discovery_log
        ])
        .build(tauri::generate_context!())
        .expect("LocalDrop startup error")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(s) = app.try_state::<AppState>() {
                    s.discovery.shutdown();
                }
            }
        });
}