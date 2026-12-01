use super::*;
use ratatui::widgets::Widget;

const BLUE: Color = Color::Rgb(92, 156, 245);
const ORANGE: Color = Color::Rgb(250, 178, 90);
const GREEN: Color = Color::Rgb(120, 200, 130);
const RED: Color = Color::Rgb(240, 100, 100);
const DIM: Color = Color::Rgb(115, 115, 115);
const TEXT: Color = Color::Rgb(235, 235, 235);
const PANEL: Color = Color::Rgb(30, 30, 30);
const TRACK: Color = Color::Rgb(60, 60, 60);

const TIPS: [&str; 4] = [
    "Перетащите файл в окно терминала, чтобы отправить его",
    "Tab отмечает устройства: можно отправить сразу нескольким",
    "Ctrl+↑ и Ctrl+↓ листают историю введённых строк",
    "/mode trusted принимает файлы только от доверенных устройств",
];

const PLACEHOLDERS: [&str; 4] = [
    "Перетащите файл в окно или введите путь…",
    "/add 192.168.1.20  добавить устройство по IP",
    "/text Привет!  отправить сообщение",
    "?  все команды",
];

const GLYPHS: &[(char, [&str; 5])] = &[
    ('L', ["█   ", "█   ", "█   ", "█   ", "████"]),
    ('O', ["████", "█  █", "█  █", "█  █", "████"]),
    ('C', ["████", "█   ", "█   ", "█   ", "████"]),
    ('A', ["████", "█  █", "████", "█  █", "█  █"]),
    ('D', ["███ ", "█  █", "█  █", "█  █", "███ "]),
    ('R', ["███ ", "█  █", "███ ", "█ █ ", "█  █"]),
    ('P', ["███ ", "█  █", "███ ", "█   ", "█   "]),
];

const DIGITS: [[&str; 5]; 10] = [
    ["███", "█ █", "█ █", "█ █", "███"],
    [" █ ", "██ ", " █ ", " █ ", "███"],
    ["███", "  █", "███", "█  ", "███"],
    ["███", "  █", "███", "  █", "███"],
    ["█ █", "█ █", "███", "  █", "  █"],
    ["███", "█  ", "███", "  █", "███"],
    ["███", "█  ", "███", "█ █", "███"],
    ["███", "  █", "  █", "  █", "  █"],
    ["███", "█ █", "███", "█ █", "███"],
    ["███", "█ █", "███", "  █", "███"],
];

fn fg(c: Color) -> Style {
    Style::default().fg(c)
}

fn bold(c: Color) -> Style {
    Style::default().fg(c).add_modifier(Modifier::BOLD)
}

fn lerp(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color::Rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn put<W: Widget>(f: &mut Frame, w: W, r: Rect) {
    let r = r.intersection(f.area());
    if r.width > 0 && r.height > 0 {
        f.render_widget(w, r);
    }
}

fn glyph(c: char) -> [&'static str; 5] {
    GLYPHS.iter().find(|(g, _)| *g == c).map(|(_, rows)| *rows).unwrap_or(["    "; 5])
}

fn logo(a: &App) -> Vec<Line<'static>> {
    let words: [(&str, (u8, u8, u8)); 2] = [("LOCAL", (118, 118, 118)), ("DROP", (242, 242, 242))];
    let mut rows: Vec<Vec<(char, (u8, u8, u8))>> = vec![Vec::new(); 5];
    for (w, base) in words {
        for ch in w.chars() {
            let g = glyph(ch);
            for (r, row) in rows.iter_mut().enumerate() {
                for c in g[r].chars() {
                    row.push((c, base));
                }
                row.push((' ', base));
            }
        }
        for row in rows.iter_mut() {
            row.push((' ', base));
        }
    }
    let ms = a.start.elapsed().as_millis() as usize;
    let reveal = ms / 14;
    let width = rows[0].len();
    let sweep = ((ms / 22) % (width + 50)) as isize - 20;
    rows.into_iter()
        .enumerate()
        .map(|(r, cells)| {
            let spans: Vec<Span<'static>> = cells
                .into_iter()
                .enumerate()
                .map(|(x, (ch, base))| {
                    if ch == ' ' || x > reveal {
                        return Span::raw(" ");
                    }
                    let d = (x as isize - sweep).abs() as f32;
                    let glow = (1.0 - d / 7.0).max(0.0);
                    let shade = if r >= 3 { 0.72 } else { 1.0 };
                    let b = (
                        (base.0 as f32 * shade) as u8,
                        (base.1 as f32 * shade) as u8,
                        (base.2 as f32 * shade) as u8,
                    );
                    Span::styled("█", fg(lerp(b, (150, 200, 255), glow)))
                })
                .collect();
            Line::from(spans)
        })
        .collect()
}

fn scan(frame: u64, n: usize) -> Vec<Span<'static>> {
    let period = 2 * (n - 1);
    let p = ((frame / 2) as usize) % period;
    let pos = if p < n { p } else { period - p };
    (0..n)
        .map(|i| {
            let d = (i as isize - pos as isize).abs() as f32;
            Span::styled("▪", fg(lerp((60, 60, 60), (92, 156, 245), 1.0 - d / 3.0)))
        })
        .collect()
}

fn smooth(frac: f64, width: usize, color: Color) -> Vec<Span<'static>> {
    let eighths = (frac.clamp(0.0, 1.0) * width as f64 * 8.0).round() as usize;
    let full = eighths / 8;
    let rem = eighths % 8;
    let part = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"][rem];
    let used = full + usize::from(rem > 0);
    vec![
        Span::styled(format!("{}{}", "█".repeat(full), part), fg(color)),
        Span::styled("░".repeat(width.saturating_sub(used)), fg(TRACK)),
    ]
}

fn big_code(code: &str, shown: usize) -> Vec<Line<'static>> {
    let chars: Vec<char> = code.chars().collect();
    (0..5)
        .map(|r| {
            let mut spans: Vec<Span<'static>> = Vec::new();
            for (i, ch) in chars.iter().enumerate() {
                match ch.to_digit(10) {
                    Some(d) => {
                        let s = if i < shown { DIGITS[d as usize][r].to_string() } else { "   ".to_string() };
                        spans.push(Span::styled(s, fg(BLUE)));
                        spans.push(Span::raw(" "));
                    }
                    None => spans.push(Span::raw("  ")),
                }
            }
            Line::from(spans)
        })
        .collect()
}

fn placeholder(a: &App) -> String {
    let ms = a.start.elapsed().as_millis() as usize;
    let s = PLACEHOLDERS[(ms / 5200) % PLACEHOLDERS.len()];
    let n = ((ms % 5200) / 35).min(s.chars().count());
    s.chars().take(n).collect()
}

fn panel(f: &mut Frame, r: Rect, bar: Color) {
    put(f, Block::default().style(Style::default().bg(PANEL)), r);
    let lines: Vec<Line> = (0..r.height).map(|_| Line::from(Span::styled("▌", fg(bar).bg(PANEL)))).collect();
    put(f, Paragraph::new(lines), Rect { width: 1, ..r });
}

fn inner(r: Rect) -> Rect {
    Rect { x: r.x + 3, y: r.y + 1, width: r.width.saturating_sub(5), height: r.height.saturating_sub(2) }
}

fn targets_label(a: &App) -> String {
    let t = a.targets();
    match t.len() {
        0 => "нет устройств".to_string(),
        1 => t[0].name.clone(),
        n => format!("{} и ещё {}", t[0].name, n - 1),
    }
}

fn msg_color(s: &str) -> Color {
    if s.starts_with('✕') || s.starts_with('⚠') {
        ORANGE
    } else if s.starts_with('✓') || s.starts_with('＋') {
        GREEN
    } else {
        DIM
    }
}

fn input_box(f: &mut Frame, r: Rect, a: &App) {
    panel(f, r, BLUE);
    let inn = inner(r);
    let width = inn.width as usize;
    let first = if a.input.is_empty() {
        Line::from(Span::styled(placeholder(a), fg(DIM)))
    } else {
        let n = a.input.chars().count();
        let tail: String = a.input.chars().skip(n.saturating_sub(width)).collect();
        Line::from(Span::styled(tail, fg(TEXT)))
    };
    let third = Line::from(vec![
        Span::styled("Отправить", bold(BLUE)),
        Span::styled(" · ", fg(DIM)),
        Span::styled(targets_label(a), bold(TEXT)),
        Span::styled("  LocalDrop", fg(DIM)),
    ]);
    put(f, Paragraph::new(vec![first, Line::from(""), third]).style(Style::default().bg(PANEL)), inn);
    let x = inn.x + (a.input.chars().count() as u16).min(inn.width);
    f.set_cursor_position((x, inn.y));
}

fn chips(a: &App, width: usize) -> Line<'static> {
    if a.peers.is_empty() {
        return Line::from(Span::styled("ищем устройства…  не находит? /add 192.168.1.20", fg(DIM)));
    }
    let items: Vec<(Vec<Span<'static>>, usize)> = a
        .peers
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let picked = a.picked.contains(&p.id);
            let cur = i == a.cursor;
            let trusted = p.fp.as_ref().map(|x| a.trusted.contains(x)).unwrap_or(false);
            let mut name = fg(if cur { TEXT } else { Color::Gray });
            if cur {
                name = name.add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
            }
            let mut spans = vec![
                Span::styled(if picked { "● " } else { "○ " }, fg(if picked { BLUE } else { DIM })),
                Span::styled(p.name.clone(), name),
            ];
            let mut w = 2 + p.name.chars().count();
            if trusted {
                spans.push(Span::styled(" ✓", fg(GREEN)));
                w += 2;
            }
            if p.id.starts_with("manual:") {
                spans.push(Span::styled(" ip", fg(DIM)));
                w += 3;
            }
            (spans, w + 3)
        })
        .collect();
    let mut start = a.cursor.min(items.len() - 1);
    let mut used = items[start].1;
    while start > 0 && used + items[start - 1].1 <= width {
        start -= 1;
        used += items[start].1;
    }
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut acc = 0;
    if start > 0 {
        spans.push(Span::styled("‹ ", fg(DIM)));
        acc += 2;
    }
    for (s, w) in items.into_iter().skip(start) {
        if acc + w > width {
            spans.push(Span::styled("…", fg(DIM)));
            break;
        }
        spans.extend(s);
        spans.push(Span::raw("   "));
        acc += w;
    }
    Line::from(spans)
}

fn hints_line(session: bool) -> Line<'static> {
    let mut v = vec![
        Span::styled("tab", bold(TEXT)),
        Span::styled(" отметить   ", fg(DIM)),
        Span::styled("?", bold(TEXT)),
        Span::styled(" команды", fg(DIM)),
    ];
    if session {
        v.insert(0, Span::styled("   ", fg(DIM)));
    }
    Line::from(v)
}

fn status(f: &mut Frame, area: Rect, a: &App, home: bool) {
    let r = Rect { x: area.x, y: area.y + area.height.saturating_sub(1), width: area.width, height: 1 };
    let active = a.trs.iter().filter(|t| matches!(t.st, St::Waiting | St::Active)).count();
    let left: Vec<Span<'static>> = if active > 0 {
        let mut s = vec![Span::raw("  ")];
        s.extend(scan(a.frame, 8));
        s.push(Span::raw("  "));
        s.push(Span::styled("esc", bold(TEXT)));
        s.push(Span::styled(" прервать", fg(DIM)));
        s
    } else {
        let addr = a.ips.first().map(|i| format!(":{}  {i}:{}", a.name, a.port)).unwrap_or_else(|| format!(":{}", a.name));
        vec![Span::styled(format!("  ~{addr}"), fg(DIM))]
    };
    let right = if home {
        format!("приём: {}  ·  v{}  ", mode_label(a.mode), env!("CARGO_PKG_VERSION"))
    } else if active > 0 {
        format!("{active} в работе  ·  приём: {}  ", mode_label(a.mode))
    } else {
        format!("приём: {}  ·  ? команды  ", mode_label(a.mode))
    };
    put(f, Paragraph::new(Line::from(left)), r);
    put(f, Paragraph::new(Span::styled(right, fg(DIM))).alignment(Alignment::Right), r);
}

fn home(f: &mut Frame, area: Rect, a: &App) {
    let bw = area.width.saturating_sub(8).clamp(24, 76);
    let total = 19u16;
    let top = area.y + area.height.saturating_sub(total + 2) / 2;
    let x0 = area.x + area.width.saturating_sub(bw) / 2;
    let full = |dy: u16, h: u16| Rect { x: area.x, y: top + dy, width: area.width, height: h };
    let boxed = |dy: u16, h: u16| Rect { x: x0, y: top + dy, width: bw.min(area.width), height: h };

    put(f, Paragraph::new(logo(a)).alignment(Alignment::Center), full(0, 5));
    put(
        f,
        Paragraph::new(Line::from(vec![
            Span::styled("/add", bold(ORANGE)),
            Span::styled(" чтобы добавить устройство по IP", fg(DIM)),
        ]))
        .alignment(Alignment::Center),
        full(6, 1),
    );
    put(f, Paragraph::new(chips(a, bw as usize)), boxed(8, 1));
    input_box(f, boxed(10, 5), a);
    put(f, Paragraph::new(hints_line(false)).alignment(Alignment::Right), boxed(15, 1));

    let notice = if a.log.len() > 2 {
        let s = a.log.last().cloned().unwrap_or_default();
        Line::from(Span::styled(s.clone(), fg(msg_color(&s))))
    } else {
        let tip = TIPS[(a.start.elapsed().as_secs() / 8) as usize % TIPS.len()];
        Line::from(vec![Span::styled("● ", fg(ORANGE)), Span::styled("Подсказка ", bold(ORANGE)), Span::styled(tip, fg(DIM))])
    };
    put(f, Paragraph::new(notice).alignment(Alignment::Center), full(17, 1));
}

fn feed(a: &App, w: usize) -> Vec<Line<'static>> {
    let mut out: Vec<Line<'static>> = Vec::new();
    let spin = ["◐", "◓", "◑", "◒"];
    for t in a.trs.iter().rev() {
        let (icon, col) = match t.st {
            St::Waiting => (if (a.frame / 5) % 2 == 0 { "○" } else { "◌" }, ORANGE),
            St::Active => (spin[((a.frame / 3) % 4) as usize], BLUE),
            St::Done => ("✓", GREEN),
            St::Rejected | St::Cancelled => ("⊘", ORANGE),
            St::Failed => ("✕", RED),
        };
        out.push(Line::from(vec![
            Span::styled(format!("{icon} "), fg(col)),
            Span::styled(if t.send { "Отправка" } else { "Приём" }, bold(col)),
            Span::styled(" · ", fg(DIM)),
            Span::styled(t.peer.clone(), fg(TEXT)),
        ]));
        let mut l2 = vec![Span::raw("  "), Span::styled(t.name.clone(), fg(TEXT))];
        if t.size > 0 {
            l2.push(Span::styled(format!("  {}", human(t.size)), fg(DIM)));
        }
        out.push(Line::from(l2));
        match (t.st, &t.code) {
            (St::Waiting, Some(c)) => out.push(Line::from(vec![
                Span::styled("  код ", fg(DIM)),
                Span::styled(c.clone(), bold(BLUE)),
                Span::styled("  сверьте с экраном получателя", fg(DIM)),
            ])),
            (St::Waiting, None) => {
                let dots = ".".repeat(((a.frame / 6) % 4) as usize);
                out.push(Line::from(Span::styled(format!("  ждём ответа{dots}"), fg(DIM))));
            }
            (St::Active, _) => {
                let frac = if t.size > 0 { t.done as f64 / t.size as f64 } else { 0.0 };
                let secs = t.t0.elapsed().as_secs_f64().max(0.001);
                let speed = t.done as f64 / secs;
                let eta = if speed > 1.0 && t.size > t.done { ((t.size - t.done) as f64 / speed) as u64 } else { 0 };
                let mut l = vec![Span::raw("  ")];
                l.extend(smooth(frac, 28usize.min(w.saturating_sub(34)).max(8), BLUE));
                l.push(Span::styled(format!("  {:>3}%", (frac * 100.0) as u64), bold(TEXT)));
                l.push(Span::styled(format!("  {}/с", human(speed as u64)), fg(DIM)));
                if eta > 0 {
                    l.push(Span::styled(format!("  осталось {eta} с"), fg(DIM)));
                }
                out.push(Line::from(l));
            }
            (St::Done, _) => out.push(Line::from(vec![
                Span::styled("  готово", fg(GREEN)),
                Span::styled(format!("  {}", t.note.clone().unwrap_or_default()), fg(DIM)),
            ])),
            _ => out.push(Line::from(Span::styled(
                format!("  {}", t.note.clone().unwrap_or_default()),
                fg(col),
            ))),
        }
        out.push(Line::from(""));
    }
    let n = a.log.len();
    for s in a.log.iter().skip(n.saturating_sub(3)) {
        out.push(Line::from(Span::styled(format!("  {s}"), fg(msg_color(s)))));
    }
    out
}

fn session(f: &mut Frame, area: Rect, a: &App) {
    let w = area.width.saturating_sub(6).min(110);
    let x0 = area.x + area.width.saturating_sub(w) / 2;
    let chips_y = area.y + area.height.saturating_sub(9);
    let feed_h = chips_y.saturating_sub(area.y + 2);

    let lines = feed(a, w as usize);
    let skip = lines.len().saturating_sub(feed_h as usize);
    let shown: Vec<Line<'static>> = lines.into_iter().skip(skip).collect();
    put(f, Paragraph::new(shown), Rect { x: x0, y: area.y + 1, width: w, height: feed_h });

    put(f, Paragraph::new(chips(a, w as usize)), Rect { x: x0, y: chips_y, width: w, height: 1 });
    input_box(f, Rect { x: x0, y: chips_y + 2, width: w, height: 5 }, a);
}

fn modal(f: &mut Frame, area: Rect, i: &Inc) {
    let r = centered(70u16.min(area.width), 16, area);
    put(f, Clear, r);
    panel(f, r, ORANGE);
    let now_left = i.until.saturating_duration_since(Instant::now()).as_millis() as u64;
    let elapsed = (i.total * 1000).saturating_sub(now_left);
    let shown = (elapsed.saturating_sub(250) / 110) as usize + 1;
    let left = (now_left + 999) / 1000;
    let frac = if i.total > 0 { now_left as f64 / (i.total * 1000) as f64 } else { 0.0 };
    let who = i.known.clone().unwrap_or_else(|| i.sender.clone());

    let mut lines: Vec<Line<'static>> = vec![
        Line::from(vec![
            Span::styled(format!("«{who}»"), bold(TEXT)),
            Span::styled(format!(" хочет отправить вам {}", if i.text { "текст" } else { "файл" }), fg(DIM)),
        ]),
        if i.text {
            Line::from(Span::styled(i.preview.clone().unwrap_or_default().chars().take(90).collect::<String>(), fg(TEXT)))
        } else {
            Line::from(vec![Span::styled(i.name.clone(), fg(TEXT)), Span::styled(format!("  {}", human(i.size)), fg(DIM))])
        },
        if i.known.is_none() {
            Line::from(Span::styled("Новое устройство", bold(ORANGE)))
        } else {
            Line::from("")
        },
        Line::from(""),
    ];
    lines.extend(big_code(&i.code, shown));
    lines.push(Line::from(Span::styled(format!("сверьте с экраном отправителя · отпечаток {}", i.fp), fg(DIM))));
    let mut bar = vec![Span::styled(format!("автоотклонение {left:>2} с  "), fg(if left < 10 { RED } else { DIM }))];
    bar.extend(smooth(frac, 18, if left < 10 { RED } else { ORANGE }));
    lines.push(Line::from(bar));
    lines.push(Line::from(vec![
        Span::styled("y", bold(GREEN)),
        Span::styled(" принять   ", fg(DIM)),
        Span::styled("t", bold(BLUE)),
        Span::styled(" принять и доверять   ", fg(DIM)),
        Span::styled("n", bold(RED)),
        Span::styled(" отклонить", fg(DIM)),
    ]));
    put(f, Paragraph::new(lines).alignment(Alignment::Center).style(Style::default().bg(PANEL)), inner(r));
}

fn help(f: &mut Frame, area: Rect) {
    let r = centered(78u16.min(area.width), 21, area);
    put(f, Clear, r);
    panel(f, r, BLUE);
    let rows: [(&str, &str); 15] = [
        ("путь или перетащить файл", "отправить на отмеченные устройства"),
        ("Tab / Ctrl+A", "отметить устройство / всех"),
        ("← → ↑ ↓", "курсор по устройствам"),
        ("/add ip[:порт] [имя]", "добавить устройство по адресу"),
        ("/text сообщение", "отправить текст"),
        ("/trust  /untrust", "доверять устройству под курсором"),
        ("/mode all|trusted|off", "от кого принимать"),
        ("/cancel  Ctrl+X  Esc", "отменить отправки"),
        ("/yes", "отправить, несмотря на предупреждение"),
        ("/clear", "убрать завершённые передачи"),
        ("/ip", "адреса этого устройства"),
        ("/style oc|classic", "переключить оформление"),
        ("Ctrl+↑ ↓  Ctrl+P N", "история введённых строк"),
        ("y / t / n", "принять / доверять / отклонить"),
        ("/quit  Ctrl+C", "выход"),
    ];
    let mut lines = vec![Line::from(Span::styled("Команды", bold(BLUE))), Line::from("")];
    for (k, v) in rows {
        lines.push(Line::from(vec![Span::styled(format!("{k:<26}"), bold(TEXT)), Span::styled(v, fg(DIM))]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled("любая клавиша закрывает", fg(DIM))));
    put(f, Paragraph::new(lines).style(Style::default().bg(PANEL)), inner(r));
}

pub(super) fn ui(f: &mut Frame, a: &App) {
    let area = f.area();
    let is_home = a.trs.is_empty() && a.incoming.is_empty();
    if is_home {
        home(f, area, a);
    } else {
        session(f, area, a);
    }
    status(f, area, a, is_home);
    if let Some(i) = a.incoming.front() {
        modal(f, area, i);
    }
    if a.help {
        help(f, area);
    }
}