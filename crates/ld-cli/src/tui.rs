//! Консольный интерфейс LocalDrop (ratatui + crossterm).
//! Запуск: `localdrop-cli` или `localdrop-cli tui`.

use anyhow::Result;
use crossterm::event::{
    DisableBracketedPaste, EnableBracketedPaste, Event as TermEvent, EventStream, KeyCode, KeyEvent,
    KeyEventKind, KeyModifiers,
};
use futures_util::StreamExt;
use ld_core::{Core, Decision, Direction, Event, Kind, Payload, SendOutcome, Visibility, PROTOCOL_VERSION};
use ld_crypto::{fp_hex, fp_short, Identity, TrustStore};
use ld_discovery::{Discovery, DiscoveryEvent, Peer};
use ratatui::{
    layout::{Alignment, Constraint, Direction as Dir, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
    DefaultTerminal, Frame,
};
use std::{
    collections::{HashSet, VecDeque},
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{
    broadcast::error::RecvError,
    mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender},
};

mod oc;

#[derive(Clone, Copy, PartialEq)]
enum Skin {
    Classic,
    Oc,
}

const DEFAULT_PORT: u16 = 53317;
const ACC: Color = Color::Rgb(10, 132, 255);
const CYAN: Color = Color::Rgb(90, 200, 250);
const MUTED: Color = Color::DarkGray;

#[derive(Clone, Copy, PartialEq)]
enum St {
    Waiting,
    Active,
    Done,
    Rejected,
    Failed,
    Cancelled,
}

struct Tr {
    id: u64,
    send: bool,
    name: String,
    peer: String,
    size: u64,
    done: u64,
    st: St,
    code: Option<String>,
    note: Option<String>,
    t0: Instant,
}

struct Inc {
    id: u64,
    sender: String,
    known: Option<String>,
    name: String,
    size: u64,
    text: bool,
    preview: Option<String>,
    code: String,
    fp: String,
    until: Instant,
    total: u64,
}

#[derive(Clone)]
enum Content {
    Files(Vec<PathBuf>),
    Text(String),
}

enum Msg {
    Log(String),
    Added(Peer, bool),
    Gone(String),
    Conflict(u64, Peer, Content),
}

struct App {
    core: Arc<Core>,
    client: quinn::Endpoint,
    discovery: Discovery,
    tx: UnboundedSender<Msg>,
    name: String,
    fp: String,
    port: u16,
    ips: Vec<String>,
    dd: PathBuf,
    peers: Vec<Peer>,
    trusted: HashSet<String>,
    cursor: usize,
    picked: HashSet<String>,
    trs: Vec<Tr>,
    incoming: VecDeque<Inc>,
    log: Vec<String>,
    input: String,
    mode: Visibility,
    conflict: Option<(Peer, Content)>,
    help: bool,
    quit: bool,
    hist: Vec<String>,
    hist_pos: Option<usize>,
    draft: String,
    skin: Skin,
    frame: u64,
    start: Instant,
}

// Additional
fn human(n: u64) -> String {
    let mut v = n as f64;
    for u in ["Б", "КБ", "МБ", "ГБ"] {
        if v < 1024.0 {
            return format!("{v:.1} {u}");
        }
        v /= 1024.0;
    }
    format!("{v:.1} ТБ")
}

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

fn parse_paths(s: &str) -> Vec<PathBuf> {
    let s = s.trim();
    let strip = |t: &str| t.trim_matches(|c: char| c == '"' || c == '\'').to_string();
    for cand in [strip(s), strip(s).replace("\\ ", " ")] {
        let p = PathBuf::from(cand);
        if p.exists() {
            return vec![p];
        }
    }
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut q: Option<char> = None;
    for ch in s.chars() {
        match (q, ch) {
            (None, '"') | (None, '\'') => q = Some(ch),
            (Some(c), x) if x == c => {
                q = None;
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            (None, ' ') => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            (_, x) => cur.push(x),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.into_iter().map(PathBuf::from).filter(|p| p.exists()).collect()
}

fn mode_label(m: Visibility) -> &'static str {
    match m {
        Visibility::Everyone => "все",
        Visibility::TrustedOnly => "только доверенные",
        Visibility::Off => "выключен",
    }
}

fn centered(w: u16, h: u16, r: Rect) -> Rect {
    let w = w.min(r.width);
    let h = h.min(r.height);
    Rect { x: r.x + (r.width - w) / 2, y: r.y + (r.height - h) / 2, width: w, height: h }
}

fn block(title: &str, color: Color) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(color))
        .title(Span::styled(format!(" {title} "), Style::default().fg(color).add_modifier(Modifier::BOLD)))
}

// State
impl App {
    fn say(&mut self, s: impl Into<String>) {
        self.log.push(s.into());
        if self.log.len() > 80 {
            self.log.remove(0);
        }
    }

    fn upsert_peer(&mut self, p: Peer) {
        match self.peers.iter().position(|x| x.id == p.id) {
            Some(i) => self.peers[i] = p,
            None => self.peers.push(p),
        }
        self.peers.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        self.cursor = self.cursor.min(self.peers.len().saturating_sub(1));
    }

    fn remove_peer(&mut self, id: &str) {
        self.peers.retain(|p| p.id != id);
        self.picked.remove(id);
        self.cursor = self.cursor.min(self.peers.len().saturating_sub(1));
    }

    fn targets(&self) -> Vec<Peer> {
        let sel: Vec<Peer> = self.peers.iter().filter(|p| self.picked.contains(&p.id)).cloned().collect();
        if !sel.is_empty() {
            return sel;
        }
        self.peers.get(self.cursor).cloned().into_iter().collect()
    }

    fn manual_file(&self) -> PathBuf {
        self.dd.join("manual.txt")
    }

    fn save_manual(&self, p: &Peer, label: &str) {
        let Some(a) = p.addrs.first() else { return };
        let path = self.manual_file();
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let key = a.to_string();
        let mut lines: Vec<String> = old
            .lines()
            .filter(|l| l.split('\t').next() != Some(key.as_str()))
            .map(str::to_string)
            .collect();
        lines.push(format!("{key}\t{label}"));
        let _ = std::fs::write(path, lines.join("\n"));
    }

    fn on_core(&mut self, e: Event) {
        match e {
            Event::Incoming { id, sender, kind, name, size, preview, fp_short, code, known_name, timeout_secs, .. } => {
                self.incoming.push_back(Inc {
                    id,
                    sender,
                    known: known_name,
                    name,
                    size,
                    text: kind == Kind::Text,
                    preview,
                    code,
                    fp: fp_short,
                    until: Instant::now() + Duration::from_secs(timeout_secs),
                    total: timeout_secs,
                });
            }
            Event::PeerCode { id, code, trusted, .. } => {
                if let Some(t) = self.trs.iter_mut().find(|t| t.id == id) {
                    t.code = if trusted { None } else { Some(code) };
                }
            }
            Event::Started { id, direction, name, size, peer_name } => {
                let send = matches!(direction, Direction::Send);
                self.incoming.retain(|i| i.id != id);
                let st = if send { St::Waiting } else { St::Active };
                if let Some(t) = self.trs.iter_mut().find(|t| t.id == id) {
                    t.name = name;
                    t.size = size;
                    t.peer = peer_name;
                    t.send = send;
                } else {
                    self.trs.insert(
                        0,
                        Tr { id, send, name, peer: peer_name, size, done: 0, st, code: None, note: None, t0: Instant::now() },
                    );
                }
            }
            Event::Progress { id, done, total } => {
                if let Some(t) = self.trs.iter_mut().find(|t| t.id == id) {
                    t.done = done;
                    t.size = total;
                    t.st = St::Active;
                    t.code = None;
                }
            }
            Event::TextReceived { text, .. } => {
                let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
                let short: String = flat.chars().take(160).collect();
                self.say(format!("✉ Получен текст: {short}"));
            }
            Event::Finished { id, path } => {
                if let Some(t) = self.trs.iter_mut().find(|t| t.id == id) {
                    t.st = St::Done;
                    t.code = None;
                    t.done = t.size;
                    t.note = path.clone();
                }
                if let Some(p) = path {
                    self.say(format!("✓ Сохранено: {p}"));
                }
            }
            Event::Rejected { id } => self.finish(id, St::Rejected, "отклонено"),
            Event::Cancelled { id } => self.finish(id, St::Cancelled, "отменено"),
            Event::Failed { id, error } => self.finish(id, St::Failed, &error),
        }
    }

    fn finish(&mut self, id: u64, st: St, note: &str) {
        self.incoming.retain(|i| i.id != id);
        if let Some(t) = self.trs.iter_mut().find(|t| t.id == id) {
            t.st = st;
            t.code = None;
            t.note = Some(note.to_string());
        }
    }

    fn on_disc(&mut self, e: DiscoveryEvent) {
        match e {
            DiscoveryEvent::Found(p) => {
                if p.fp.as_deref() == Some(self.fp.as_str()) {
                    return;
                }
                if let Some(fp) = &p.fp {
                    let dups: Vec<String> = self
                        .peers
                        .iter()
                        .filter(|x| x.id.starts_with("manual:") && x.fp.as_ref() == Some(fp))
                        .map(|x| x.id.clone())
                        .collect();
                    for id in dups {
                        self.remove_peer(&id);
                    }
                }
                self.upsert_peer(p);
            }
            DiscoveryEvent::Lost(id) => self.remove_peer(&id),
            DiscoveryEvent::Reset => {
                let gone: Vec<String> =
                    self.peers.iter().filter(|p| !p.id.starts_with("manual:")).map(|p| p.id.clone()).collect();
                for id in gone {
                    self.remove_peer(&id);
                }
            }
        }
    }

    fn on_msg(&mut self, m: Msg) {
        match m {
            Msg::Log(s) => self.say(s),
            Msg::Added(p, save) => {
                let dup = self.peers.iter().any(|x| !x.id.starts_with("manual:") && x.fp.is_some() && x.fp == p.fp);
                if save {
                    self.save_manual(&p, &p.name.clone());
                    self.say(format!("＋ Добавлено: {} ({})", p.name, p.addrs.first().map(|a| a.to_string()).unwrap_or_default()));
                }
                if !dup {
                    self.upsert_peer(p);
                }
            }
            Msg::Gone(id) => self.remove_peer(&id),
            Msg::Conflict(id, p, c) => {
                self.finish(id, St::Failed, "возможная подмена устройства");
                self.say(format!(
                    "⚠ Имя «{}» раньше имело другой отпечаток (переустановка или подмена). /yes: отправить всё равно.",
                    p.name
                ));
                self.conflict = Some((p, c));
            }
        }
    }

    fn on_tick(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        if self.frame % 4 == 0 {
            self.trusted = self.core.devices().into_iter().filter(|d| d.trusted).map(|d| d.fingerprint).collect();
        }
    }

    // Input
    fn on_term(&mut self, e: TermEvent) {
        match e {
            TermEvent::Key(k) if k.kind != KeyEventKind::Release => self.on_key(k),
            TermEvent::Paste(s) => self.input.push_str(&s.replace(['\r', '\n'], " ")),
            _ => {}
        }
    }

    fn on_key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let alt = k.modifiers.contains(KeyModifiers::ALT);
        if ctrl && k.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if let Some(inc) = self.incoming.front() {
            let id = inc.id;
            let d = match k.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => Some(Decision::AcceptOnce),
                KeyCode::Char('t') | KeyCode::Char('T') => Some(Decision::AcceptAndTrust),
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => Some(Decision::Reject),
                _ => None,
            };
            if let Some(d) = d {
                self.incoming.pop_front();
                if !self.core.respond(id, d) {
                    self.say("Запрос уже неактуален");
                }
            }
            return;
        }
        if self.help {
            self.help = false;
            return;
        }
        match k.code {
            KeyCode::Up if ctrl || alt => self.hist_prev(),
            KeyCode::Down if ctrl || alt => self.hist_next(),
            KeyCode::Char('p') if ctrl => self.hist_prev(),
            KeyCode::Char('n') if ctrl => self.hist_next(),
            KeyCode::Up => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Down => {
                if self.cursor + 1 < self.peers.len() {
                    self.cursor += 1;
                }
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => {
                if self.cursor + 1 < self.peers.len() {
                    self.cursor += 1;
                }
            }
            KeyCode::Tab => {
                if let Some(p) = self.peers.get(self.cursor) {
                    let id = p.id.clone();
                    if !self.picked.remove(&id) {
                        self.picked.insert(id);
                    }
                    if self.cursor + 1 < self.peers.len() {
                        self.cursor += 1;
                    }
                }
            }
            KeyCode::Char('a') if ctrl => {
                if self.picked.len() == self.peers.len() {
                    self.picked.clear();
                } else {
                    self.picked = self.peers.iter().map(|p| p.id.clone()).collect();
                }
            }
            KeyCode::Char('x') if ctrl => self.cancel_all(),
            KeyCode::Enter => self.submit(),
            KeyCode::Backspace => {
                self.input.pop();
                self.hist_pos = None;
            }
            KeyCode::Esc => {
                let active = self.trs.iter().any(|t| t.send && matches!(t.st, St::Waiting | St::Active));
                if self.skin == Skin::Oc && self.input.is_empty() && active {
                    self.cancel_all();
                } else {
                    self.input.clear();
                }
                self.hist_pos = None;
            }
            KeyCode::Char('?') if self.input.is_empty() => self.help = true,
            KeyCode::Char(c) if !ctrl => {self.input.push(c); self.hist_pos = None;},
            _ => {}
        }
    }

    fn submit(&mut self) {
        let line = std::mem::take(&mut self.input);
        let line = line.trim().to_string();
        if line.is_empty() {
            return;
        }
        self.push_history(&line);
        match line.strip_prefix('/') {
            Some(cmd) => self.command(cmd),
            None => self.send_paths(&line),
        }
    }

    fn push_history(&mut self, line: &str) {
        if self.hist.last().map(String::as_str) != Some(line) {
            self.hist.push(line.to_string());
            if self.hist.len() > 200 {
                self.hist.remove(0);
            }
            let saved: Vec<&str> =
                self.hist.iter().map(String::as_str).filter(|l| !l.starts_with("/text")).collect();
            let _ = std::fs::write(self.dd.join("history.txt"), saved.join("\n"));
        }
        self.hist_pos = None;
        self.draft.clear();
    }

    fn hist_prev(&mut self) {
        if self.hist.is_empty() {
            return;
        }
        let pos = match self.hist_pos {
            None => {
                self.draft = self.input.clone();
                self.hist.len() - 1
            }
            Some(0) => 0,
            Some(p) => p - 1,
        };
        self.hist_pos = Some(pos);
        self.input = self.hist[pos].clone();
    }

    fn hist_next(&mut self) {
        match self.hist_pos {
            None => {}
            Some(p) if p + 1 < self.hist.len() => {
                self.hist_pos = Some(p + 1);
                self.input = self.hist[p + 1].clone();
            }
            Some(_) => {
                self.hist_pos = None;
                self.input = std::mem::take(&mut self.draft);
            }
        }
    }

    fn command(&mut self, cmd: &str) {
        let (name, rest) = cmd.split_once(' ').map(|(a, b)| (a, b.trim())).unwrap_or((cmd, ""));
        match name {
            "help" | "h" | "?" => self.help = true,
            "quit" | "q" | "exit" => self.quit = true,
            "add" => {
                let (a, label) = rest.split_once(' ').map(|(a, b)| (a, b.trim())).unwrap_or((rest, ""));
                self.add_ip(a, label);
            }
            "text" => {
                if rest.is_empty() {
                    self.say("Использование: /text сообщение");
                } else {
                    self.send_to_targets(Content::Text(rest.to_string()));
                }
            }
            "trust" | "untrust" => {
                let on = name == "trust";
                let fp = self.peers.get(self.cursor).and_then(|p| p.fp.clone());
                match fp {
                    None => self.say("Нет устройства под курсором"),
                    Some(fp) => match self.core.set_trusted(&fp, on) {
                        Ok(true) => self.say(if on { "✓ Устройство теперь доверенное" } else { "Доверие снято" }),
                        Ok(false) => self.say("Устройство ещё неизвестно: сначала передайте ему файл"),
                        Err(e) => self.say(format!("✕ {e:#}")),
                    },
                }
            }
            "mode" => {
                let m = match rest {
                    "all" | "everyone" => Some(Visibility::Everyone),
                    "trusted" => Some(Visibility::TrustedOnly),
                    "off" => Some(Visibility::Off),
                    _ => None,
                };
                match m {
                    None => self.say("Использование: /mode all | trusted | off"),
                    Some(m) => {
                        self.core.set_visibility(m);
                        self.mode = m;
                        if m == Visibility::Off {
                            self.discovery.unannounce();
                        } else if let Err(e) = self.discovery.announce(&self.name, self.port, &self.fp) {
                            self.say(format!("✕ анонс: {e:#}"));
                        }
                        self.say(format!("Приём: {}", mode_label(m)));
                    }
                }
            }
            "cancel" => self.cancel_all(),
            "clear" => self.trs.retain(|t| matches!(t.st, St::Waiting | St::Active)),
            "ip" => {
                let s = if self.ips.is_empty() {
                    "Нет подключения к локальной сети".to_string()
                } else {
                    self.ips.iter().map(|i| format!("{i}:{}", self.port)).collect::<Vec<_>>().join("  ")
                };
                self.say(format!("Адреса: {s}"));
            }
            "yes" => match self.conflict.take() {
                Some((p, c)) => self.spawn_send(p, c, true),
                None => self.say("Нечего подтверждать"),
            },
            "style" => match rest {
                "oc" | "opencode" => self.skin = Skin::Oc,
                "classic" => self.skin = Skin::Classic,
                _ => self.say("Использование: /style oc | classic"),
            }
            _ => self.say(format!("Неизвестная команда /{name}. Список: /help")),
        }
    }

    fn cancel_all(&mut self) {
        let ids: Vec<u64> =
            self.trs.iter().filter(|t| t.send && matches!(t.st, St::Waiting | St::Active)).map(|t| t.id).collect();
        if ids.is_empty() {
            self.say("Нет активных отправок");
        }
        for id in ids {
            self.core.cancel(id);
        }
    }

    fn send_paths(&mut self, s: &str) {
        let paths = parse_paths(s);
        if paths.is_empty() {
            self.say("Путь не найден. Перетащите файл в окно или введите путь. Команды: /help");
            return;
        }
        self.send_to_targets(Content::Files(paths));
    }

    fn send_to_targets(&mut self, c: Content) {
        let targets = self.targets();
        if targets.is_empty() {
            self.say("Нет устройств. Подождите или добавьте адрес: /add 192.168.1.20");
            return;
        }
        for p in targets {
            self.spawn_send(p, c.clone(), false);
        }
        self.picked.clear();
    }

    fn spawn_send(&mut self, p: Peer, c: Content, allow: bool) {
        let id = self.core.next_id();
        let title = match &c {
            Content::Text(_) => "Текст".to_string(),
            Content::Files(v) if v.len() == 1 => {
                v[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            }
            Content::Files(v) => format!("{} объектов", v.len()),
        };
        self.trs.insert(
            0,
            Tr {
                id,
                send: true,
                name: title,
                peer: p.name.clone(),
                size: 0,
                done: 0,
                st: St::Waiting,
                code: None,
                note: None,
                t0: Instant::now(),
            },
        );
        let core = self.core.clone();
        let client = self.client.clone();
        let me = self.name.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let payload = match &c {
                Content::Files(v) => Payload::Paths(v.clone()),
                Content::Text(t) => Payload::Text(t.clone()),
            };
            let r = core.send(&client, &p.addrs, payload, &me, Some(&p.name), allow, id).await;
            if let Ok(SendOutcome::NameConflict) = r {
                let _ = tx.send(Msg::Conflict(id, p, c));
            }
        });
    }

    fn add_ip(&mut self, addr: &str, label: &str) {
        let sa = match parse_addr(addr) {
            Ok(a) => a,
            Err(e) => {
                self.say(format!("✕ {e}"));
                return;
            }
        };
        self.say(format!("Проверяем {sa}…"));
        probe_task(self.core.clone(), self.client.clone(), self.tx.clone(), self.fp.clone(), sa, label.to_string(), true);
    }
}

fn probe_task(
    core: Arc<Core>,
    client: quinn::Endpoint,
    tx: UnboundedSender<Msg>,
    my_fp: String,
    sa: SocketAddr,
    label: String,
    verbose: bool,
) {
    tokio::spawn(async move {
        let id = format!("manual:{sa}");
        match core.probe(&client, sa).await {
            Ok(r) => {
                if r.fp_hex == my_fp {
                    if verbose {
                        let _ = tx.send(Msg::Log("✕ Это адрес вашего собственного устройства".into()));
                    }
                    return;
                }
                let name = if !label.is_empty() {
                    label
                } else {
                    r.known_name.unwrap_or_else(|| sa.ip().to_string())
                };
                let p = Peer {
                    id,
                    name,
                    addrs: vec![sa],
                    fp: Some(r.fp_hex),
                    ver: PROTOCOL_VERSION,
                    seen: Instant::now(),
                };
                let _ = tx.send(Msg::Added(p, verbose));
            }
            Err(e) => {
                if verbose {
                    let _ = tx.send(Msg::Log(format!("✕ {e:#}")));
                } else {
                    let _ = tx.send(Msg::Gone(id));
                }
            }
        }
    });
}

// Display
fn ui(f: &mut Frame, a: &App) {
    if a.skin == Skin::Oc {
        return oc::ui(f, a);
    }
    let area = f.area();
    let rows = Layout::default()
        .direction(Dir::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(6),
            Constraint::Length(6),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(area);
    header(f, rows[0], a);
    let cols = Layout::default()
        .direction(Dir::Horizontal)
        .constraints([Constraint::Percentage(36), Constraint::Percentage(64)])
        .split(rows[1]);
    devices(f, cols[0], a);
    transfers(f, cols[1], a);
    logbox(f, rows[2], a);
    input(f, rows[3], a);
    hints(f, rows[4]);
    if let Some(i) = a.incoming.front() {
        modal(f, area, i);
    }
    if a.help {
        help(f, area);
    }
}

fn header(f: &mut Frame, r: Rect, a: &App) {
    let addr = a.ips.first().map(|i| format!("{i}:{}", a.port)).unwrap_or_else(|| "нет сети".into());
    let line = Line::from(vec![
        Span::styled(" ◉ LocalDrop ", Style::default().fg(Color::White).bg(ACC).add_modifier(Modifier::BOLD)),
        Span::raw(format!("  {}  ", a.name)),
        Span::styled(addr, Style::default().fg(CYAN)),
        Span::styled(format!("  отпечаток {}  ", fp_short(&hex_to_fp(&a.fp))), Style::default().fg(MUTED)),
        Span::styled(format!("приём: {}", mode_label(a.mode)), Style::default().fg(Color::Yellow)),
    ]);
    f.render_widget(Paragraph::new(line), r);
}

fn hex_to_fp(hex: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        if let Some(s) = hex.get(i * 2..i * 2 + 2) {
            *b = u8::from_str_radix(s, 16).unwrap_or(0);
        }
    }
    out
}

fn devices(f: &mut Frame, r: Rect, a: &App) {
    let blk = block(&format!("Устройства ({})", a.peers.len()), ACC);
    let inner_h = r.height.saturating_sub(2) as usize;
    let mut lines: Vec<Line> = Vec::new();
    if a.peers.is_empty() {
        lines.push(Line::from(Span::styled("Ищем устройства…", Style::default().fg(MUTED))));
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled("Не находит? Добавьте адрес:", Style::default().fg(MUTED))));
        lines.push(Line::from(Span::styled("/add 192.168.1.20", Style::default().fg(CYAN))));
    }
    let start = a.cursor.saturating_sub(inner_h.saturating_sub(1));
    for (i, p) in a.peers.iter().enumerate().skip(start).take(inner_h) {
        let cur = i == a.cursor;
        let picked = a.picked.contains(&p.id);
        let trusted = p.fp.as_ref().map(|x| a.trusted.contains(x)).unwrap_or(false);
        let bg = if cur { Style::default().bg(Color::Rgb(30, 45, 80)) } else { Style::default() };
        let mut spans = vec![
            Span::styled(if cur { "▸ " } else { "  " }, bg.fg(ACC)),
            Span::styled(if picked { "[x] " } else { "[ ] " }, bg.fg(if picked { ACC } else { MUTED })),
            Span::styled(p.name.clone(), bg.add_modifier(if picked { Modifier::BOLD } else { Modifier::empty() })),
        ];
        if trusted {
            spans.push(Span::styled(" ✓", bg.fg(Color::Green)));
        }
        if p.id.starts_with("manual:") {
            spans.push(Span::styled(" ip", bg.fg(MUTED)));
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(lines).block(blk), r);
}

fn bar(frac: f64, width: usize) -> String {
    let full = ((frac.clamp(0.0, 1.0)) * width as f64).round() as usize;
    format!("{}{}", "█".repeat(full), "░".repeat(width.saturating_sub(full)))
}

fn transfers(f: &mut Frame, r: Rect, a: &App) {
    let blk = block(&format!("Передачи ({})", a.trs.len()), CYAN);
    let inner_w = r.width.saturating_sub(4) as usize;
    let slots = (r.height.saturating_sub(2) as usize) / 3;
    let mut lines: Vec<Line> = Vec::new();
    if a.trs.is_empty() {
        lines.push(Line::from(Span::styled("Перетащите файл в окно терминала или введите путь", Style::default().fg(MUTED))));
    }
    for t in a.trs.iter().take(slots.max(1)) {
        let arrow = if t.send { "↑" } else { "↓" };
        let (label, color) = match t.st {
            St::Waiting => ("ожидание".to_string(), Color::Yellow),
            St::Active => {
                let pct = if t.size > 0 { t.done * 100 / t.size } else { 0 };
                let secs = t.t0.elapsed().as_secs_f64().max(0.001);
                (format!("{pct}%  {}/с", human((t.done as f64 / secs) as u64)), ACC)
            }
            St::Done => ("готово".to_string(), Color::Green),
            St::Rejected => ("отклонено".to_string(), Color::Yellow),
            St::Cancelled => ("отменено".to_string(), Color::Yellow),
            St::Failed => ("ошибка".to_string(), Color::Red),
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{arrow} "), Style::default().fg(CYAN)),
            Span::styled(t.name.clone(), Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(format!("  {}  ", if t.send { "→" } else { "←" }), Style::default().fg(MUTED)),
            Span::raw(t.peer.clone()),
            Span::styled(format!("  {label}"), Style::default().fg(color)),
        ]));
        let second = match (&t.code, t.st) {
            (Some(c), St::Waiting) => Line::from(vec![
                Span::styled("  код ", Style::default().fg(MUTED)),
                Span::styled(c.clone(), Style::default().fg(ACC).add_modifier(Modifier::BOLD)),
                Span::styled("  сверьте с экраном получателя", Style::default().fg(MUTED)),
            ]),
            (_, St::Active) => {
                let frac = if t.size > 0 { t.done as f64 / t.size as f64 } else { 0.0 };
                Line::from(Span::styled(format!("  {}", bar(frac, inner_w.min(40))), Style::default().fg(ACC)))
            }
            _ => Line::from(Span::styled(
                format!("  {}", t.note.clone().unwrap_or_default()),
                Style::default().fg(MUTED),
            )),
        };
        lines.push(second);
        lines.push(Line::from(""));
    }
    f.render_widget(Paragraph::new(lines).block(blk), r);
}

fn logbox(f: &mut Frame, r: Rect, a: &App) {
    let h = r.height.saturating_sub(2) as usize;
    let skip = a.log.len().saturating_sub(h);
    let lines: Vec<Line> = a
        .log
        .iter()
        .skip(skip)
        .map(|s| {
            let color = if s.starts_with('✕') || s.starts_with('⚠') {
                Color::Yellow
            } else if s.starts_with('✓') || s.starts_with('＋') {
                Color::Green
            } else {
                Color::Gray
            };
            Line::from(Span::styled(s.clone(), Style::default().fg(color)))
        })
        .collect();
    f.render_widget(Paragraph::new(lines).block(block("Журнал", MUTED)).wrap(Wrap { trim: true }), r);
}

fn input(f: &mut Frame, r: Rect, a: &App) {
    let blk = block("Путь к файлу или команда", ACC);
    let line = Line::from(vec![Span::styled("› ", Style::default().fg(ACC).add_modifier(Modifier::BOLD)), Span::raw(a.input.clone())]);
    f.render_widget(Paragraph::new(line).block(blk), r);
    let x = r.x + 1 + 2 + a.input.chars().count() as u16;
    f.set_cursor_position((x.min(r.x + r.width.saturating_sub(2)), r.y + 1));
}

fn hints(f: &mut Frame, r: Rect) {
    let t = " Tab отметить · ↑↓ устройства · Ctrl+↑↓ история · Ctrl+A все · Ctrl+X отмена · ? помощь · Ctrl+C выход";
    f.render_widget(Paragraph::new(Span::styled(t, Style::default().fg(MUTED))), r);
}

fn modal(f: &mut Frame, area: Rect, i: &Inc) {
    let r = centered(60, 15, area);
    f.render_widget(Clear, r);
    let left = i.until.saturating_duration_since(Instant::now()).as_secs();
    let frac = if i.total > 0 { left as f64 / i.total as f64 } else { 0.0 };
    let who = i.known.clone().unwrap_or_else(|| i.sender.clone());
    let mut lines = vec![
        Line::from(Span::styled(
            format!("«{who}» хочет отправить вам {}", if i.text { "текст" } else { "файл" }),
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];
    if i.text {
        lines.push(Line::from(i.preview.clone().unwrap_or_default().chars().take(120).collect::<String>()));
    } else {
        lines.push(Line::from(format!("{}  ({})", i.name, human(i.size))));
    }
    if i.known.is_none() {
        lines.push(Line::from(Span::styled("Новое устройство", Style::default().fg(Color::Yellow))));
    } else {
        lines.push(Line::from(""));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("КОД  {}", i.code),
        Style::default().fg(ACC).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!("Сверьте с экраном отправителя · отпечаток {}", i.fp),
        Style::default().fg(MUTED),
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("Автоотклонение через {left} с  {}", bar(frac, 16)),
        Style::default().fg(if left < 10 { Color::Red } else { Color::Gray }),
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("[Y] ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
        Span::raw("Принять   "),
        Span::styled("[T] ", Style::default().fg(ACC).add_modifier(Modifier::BOLD)),
        Span::raw("Принять и доверять   "),
        Span::styled("[N] ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
        Span::raw("Отклонить"),
    ]));
    f.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center).wrap(Wrap { trim: true }).block(block("Входящая передача", ACC)),
        r,
    );
}

fn help(f: &mut Frame, area: Rect) {
    let r = centered(85, 23, area);
    f.render_widget(Clear, r);
    let rows: [(&str, &str); 15] = [
        ("путь или перетащить файл", "отправить на отмеченные устройства (или под курсором)"),
        ("Tab / Ctrl+A", "отметить устройство / всех"),
        ("↑ ↓", "курсор по устройствам"),
        ("Ctrl+↑ ↓  или  Ctrl+P N", "история введённых строк"),
        ("/add ip[:порт] [имя]", "добавить устройство по адресу"),
        ("/text сообщение", "отправить текст"),
        ("/trust  /untrust", "доверять устройству под курсором"),
        ("/mode all|trusted|off", "от кого принимать"),
        ("/cancel  (Ctrl+X)", "отменить отправки"),
        ("/yes", "отправить, несмотря на предупреждение о подмене"),
        ("/clear", "убрать завершённые передачи"),
        ("/ip", "адреса этого устройства"),
        ("Y / T / N", "принять / принять и доверять / отклонить"),
        ("/help  или  ?", "эта подсказка"),
        ("/quit  или  Ctrl+C", "выход"),
    ];
    let mut lines: Vec<Line> = rows
        .iter()
        .map(|(k, v)| {
            Line::from(vec![
                Span::styled(format!("{k:<28}"), Style::default().fg(CYAN).add_modifier(Modifier::BOLD)),
                Span::raw(v.to_string()),
            ])
        })
        .collect();
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled("Любая клавиша закрывает подсказку", Style::default().fg(MUTED))));
    f.render_widget(Paragraph::new(lines).block(block("Помощь", ACC)), r);
}

// Launch
pub async fn run(name: String, dir: PathBuf, port: u16, dd: PathBuf, oc: bool) -> Result<()> {
    let id = Identity::load_or_create(&dd.join("identity"))?;
    let store = TrustStore::load(dd.join("trusted.json"))?;
    let core = Core::new(id.fingerprint, store);

    let server = ld_transport::server_endpoint(SocketAddr::from(([0, 0, 0, 0], port)), &id)
        .or_else(|_| ld_transport::server_endpoint(SocketAddr::from(([0, 0, 0, 0], 0)), &id))?;
    let real_port = server.local_addr()?.port();
    let client = ld_transport::client_endpoint(&id)?;

    let fp = fp_hex(&id.fingerprint);
    let discovery = Discovery::new()?;
    discovery.announce(&name, real_port, &fp)?;
    let mut disc_rx = discovery.browse()?;
    let mut core_rx = core.subscribe();
    {
        let core = core.clone();
        let dir = dir.clone();
        tokio::spawn(async move {
            let _ = core.run_receiver(server, dir).await;
        });
    }

    let hist: Vec<String> = std::fs::read_to_string(dd.join("history.txt"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();

    let (tx, mut rx) = unbounded_channel::<Msg>();
    let mut app = App {
        core: core.clone(),
        client: client.clone(),
        discovery,
        tx: tx.clone(),
        name,
        fp: fp.clone(),
        port: real_port,
        ips: ld_web::lan_ips(),
        dd: dd.clone(),
        peers: Vec::new(),
        trusted: HashSet::new(),
        cursor: 0,
        picked: HashSet::new(),
        trs: Vec::new(),
        incoming: VecDeque::new(),
        log: vec![format!("Принятые файлы: {}", dir.display()), "Введите /help, чтобы увидеть команды".into()],
        input: String::new(),
        mode: Visibility::Everyone,
        conflict: None,
        help: false,
        quit: false,
        hist,
        hist_pos: None,
        draft: String::new(),
        skin: if oc { Skin::Oc } else { Skin::Classic },
        frame: 0,
        start: Instant::now(),
    };

    let saved: Vec<(SocketAddr, String)> = std::fs::read_to_string(dd.join("manual.txt"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (a, n) = l.split_once('\t').unwrap_or((l, ""));
            a.parse::<SocketAddr>().ok().map(|a| (a, n.to_string()))
        })
        .collect();
    if !saved.is_empty() {
        let (core, client, tx, fp) = (core.clone(), client.clone(), tx.clone(), fp.clone());
        tokio::spawn(async move {
            loop {
                for (sa, label) in &saved {
                    probe_task(core.clone(), client.clone(), tx.clone(), fp.clone(), *sa, label.clone(), false);
                }
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
        });
    }

    let mut terminal = ratatui::init();
    let _ = crossterm::execute!(std::io::stdout(), EnableBracketedPaste);
    let res = event_loop(&mut terminal, &mut app, &mut core_rx, &mut disc_rx, &mut rx).await;
    let _ = crossterm::execute!(std::io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    app.discovery.shutdown();
    res
}

async fn event_loop(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    core_rx: &mut tokio::sync::broadcast::Receiver<Event>,
    disc_rx: &mut UnboundedReceiver<DiscoveryEvent>,
    msg_rx: &mut UnboundedReceiver<Msg>,
) -> Result<()> {
    let mut keys = EventStream::new();
    let mut tick = tokio::time::interval(Duration::from_millis(70));
    loop {
        terminal.draw(|f| ui(f, app))?;
        tokio::select! {
            ev = keys.next() => match ev {
                Some(Ok(e)) => app.on_term(e),
                Some(Err(_)) | None => break,
            },
            ev = core_rx.recv() => match ev {
                Ok(e) => app.on_core(e),
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            },
            ev = disc_rx.recv() => {
                if let Some(e) = ev { app.on_disc(e); }
            },
            m = msg_rx.recv() => {
                if let Some(m) = m { app.on_msg(m); }
            },
            _ = tick.tick() => app.on_tick(),
        }
        if app.quit {
            break;
        }
    }
    Ok(())
}
