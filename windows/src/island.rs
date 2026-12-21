// Atoll's island, without Windows: which task is shown, the springs and easings, the card, and the drawing.
// The same rules as island.js on Linux, so that both islands behave alike. win.rs puts it on screen.
use crate::canvas::{rgba, Canvas};
use crate::font::{self, Weight};
use crate::js::Components;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tiny_skia::{Pixmap, Transform};

pub const CARD: f32 = 384.0; // card width
const KEEP_FINISHED: f64 = 900.0; // seconds a finished task stays in the right-click menu
const SHOW_DONE: f64 = 9.0; // seconds a finished task stays in the pill
const STALE: f64 = 300.0; // no update for this long: other tasks go first
pub const BASE: f32 = 28.0; // height of the resting pill
pub const MARGIN: f32 = 14.0; // room around the island for its shadow and shake
const PT: f32 = 4.0 / 3.0; // pixels per point

pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn duration(s: f64) -> String {
    if s < 60.0 {
        "less than a minute".into()
    } else if s < 3600.0 {
        format!("{} min", (s / 60.0).round())
    } else {
        format!("{} h {} min", (s / 3600.0).floor(), (s % 3600.0 / 60.0).round())
    }
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

pub fn write_json(p: &Path, v: &Value) {
    let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
    if std::fs::write(&tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, p);
    }
}

// ---- easing ----
fn clamp(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
fn out_back(x: f32) -> f32 {
    let x = clamp(x);
    1.0 + 2.70158 * (x - 1.0).powi(3) + 1.70158 * (x - 1.0).powi(2)
}
fn out_quad(x: f32) -> f32 {
    let x = clamp(x);
    1.0 - (1.0 - x) * (1.0 - x)
}
fn in_quad(x: f32) -> f32 {
    clamp(x).powi(2)
}

/// A damped spring; it keeps its speed when the target changes, so interrupted moves stay fluid.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub speed: f32,
}

impl Spring {
    pub fn new(v: f32) -> Self {
        Spring { value: v, target: v, speed: 0.0 }
    }
    pub fn step(&mut self, dt: f32, stiffness: f32) -> bool {
        let damping = if self.target < self.value { 34.0 } else { 25.0 } * (stiffness / 330.0).sqrt();
        let mut left = dt.min(0.05);
        while left > 0.0 {
            let d = left.min(0.004);
            self.speed += (-stiffness * (self.value - self.target) - damping * self.speed) * d;
            self.value += self.speed * d;
            left -= 0.004;
        }
        if self.speed.abs() < 2.0 && (self.value - self.target).abs() < 0.3 {
            self.value = self.target;
            self.speed = 0.0;
        }
        self.value != self.target
    }
    pub fn jump(&mut self) {
        self.value = self.target;
        self.speed = 0.0;
    }
}

#[derive(Clone, Debug)]
pub struct Task {
    pub raw: Value,
    pub id: String,
    pub title: String,
    pub detail: String,
    pub state: String,
    pub percent: Option<f64>,
    pub eta: Option<f64>,
    pub started: f64,
    pub updated: f64,
    pub show: Option<String>,
    pub nonce: Option<String>,
    pub source: Option<String>,
    pub session: Option<String>,
    pub host: Option<String>,
}

impl Task {
    fn from(raw: Value) -> Option<Task> {
        let s = |k: &str| raw.get(k).and_then(Value::as_str).map(String::from);
        let f = |k: &str| raw.get(k).and_then(Value::as_f64);
        Some(Task {
            id: s("id")?,
            title: s("title").unwrap_or_default(),
            detail: s("detail").unwrap_or_default(),
            state: s("state").unwrap_or_else(|| "running".into()),
            percent: f("percent"),
            eta: f("eta_seconds"),
            started: f("started").unwrap_or(0.0),
            updated: f("updated").unwrap_or(0.0),
            show: s("show"),
            nonce: s("nonce"),
            source: s("source"),
            session: s("session"),
            host: s("host"),
            raw,
        })
    }
    fn live(&self) -> bool {
        self.state == "running" || self.state == "action"
    }
    fn claude(&self) -> bool {
        self.source.as_deref() == Some("claude")
    }
    fn steps(&self) -> Option<(i64, i64)> {
        let s = self.raw.get("steps")?;
        Some((s.get("done")?.as_i64()?, s.get("total")?.as_i64()?))
    }
    fn key(&self) -> String {
        format!("{}@{}", self.id, self.updated)
    }
    fn buttons(&self) -> Vec<(String, String)> {
        self.raw
            .get("buttons")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|b| Some((b.get("key")?.as_str()?.to_string(), b.get("label")?.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// A component drawn somewhere on the island. It keeps its own clock and smoothed progress.
#[derive(Clone, Debug)]
struct Area {
    id: u64,
    name: String,
    t: f32,
    p: Option<f32>,
    task: Option<String>, // a task of its own (in the card); else the island's
    seconds: f32, // overlays end after this long
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Open {
    No,
    Hover,
    Ask,
}

#[derive(Clone, Debug)]
enum Item {
    Text { lines: Vec<String>, size: f32, weight: Weight, color: u32, times_of: Option<String> },
    Canvas { area: usize, height: f32 },
    Buttons { list: Vec<(String, Option<String>, String)> }, // label, key (None: Hide), task id
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub rect: (f32, f32, f32, f32),
    pub key: Option<String>,
    pub task: String,
}

/// What the window should do after an event.
#[derive(Debug, PartialEq)]
pub enum Action {
    OpenClaude(Option<String>),
}

pub struct MenuEntry {
    pub label: String,
    pub id: u32, // 0: a heading, not clickable
    pub checked: bool,
    pub separator: bool,
}

pub struct Island {
    pub dir: PathBuf,
    pub ext: PathBuf,
    pub settings_path: PathBuf,
    pub settings: Value,
    pub comps: Components,
    pub version: String,
    tasks: Vec<Task>,
    pub task: Option<Task>,
    closed: HashSet<String>,
    seen: HashSet<String>,
    known: HashMap<String, String>,
    pinned: Option<String>,
    pinned_at: f64,
    started: bool,
    pub w: Spring,
    pub h: Spring,
    row_w: f32,
    row_h: f32,
    energy: f32,
    pub hover: bool,
    pub pressed: bool,
    pub open: Open,
    card_alpha: f32,
    card_goal: f32,
    card_delay: f32,
    card_key: String,
    items: Vec<Item>,
    areas: Vec<Area>, // 0: icon, 1: slot (may be empty name), then card canvases
    overlays: Vec<Area>,
    next_id: u64,
    // the title rolls upwards when it changes
    title_shown: String,
    title_wanted: String,
    title_phase: Option<f32>,
    slot_born: f32,
    shake: Option<f32>,
    deadlines: HashMap<&'static str, f64>, // on `clock`
    clock: f64, // seconds of animation so far
    twinkle: bool,
    breath: f32,
    picture: Option<(String, Pixmap, bool)>, // path, picture, symbolic
    pub hits: Vec<Hit>,
    hover_button: Option<usize>,
    pub animations: bool,
    pub status_extra: Value,
    menu_ids: HashMap<u32, MenuChoice>,
}

#[derive(Clone)]
enum MenuChoice {
    Pin(Option<String>),
    ClearFinished,
    Icon(String),
    ChoosePicture,
    Home,
    OpenClaude,
    Quit,
}

#[derive(Debug, PartialEq)]
pub enum MenuResult {
    None,
    ChoosePicture,
    Home,
    OpenClaude,
    Quit,
}

impl Island {
    pub fn new(dir: PathBuf, ext: PathBuf, settings_path: PathBuf) -> Island {
        let _ = std::fs::create_dir_all(&dir);
        let (comps, err) = match Components::load(&ext) {
            Ok(c) => (c, None),
            Err(e) => (Components::empty(), Some(e)),
        };
        let mut island = Island {
            dir,
            ext,
            settings_path,
            settings: json!({}),
            comps,
            version: format!("{}", now()),
            tasks: vec![],
            task: None,
            closed: HashSet::new(),
            seen: HashSet::new(),
            known: HashMap::new(),
            pinned: None,
            pinned_at: 0.0,
            started: false,
            w: Spring::new(20.0),
            h: Spring::new(BASE),
            row_w: 20.0,
            row_h: BASE,
            energy: 0.0,
            hover: false,
            pressed: false,
            open: Open::No,
            card_alpha: 0.0,
            card_goal: 0.0,
            card_delay: 0.0,
            card_key: String::new(),
            items: vec![],
            areas: vec![],
            overlays: vec![],
            next_id: 1,
            title_shown: String::new(),
            title_wanted: String::new(),
            title_phase: None,
            slot_born: 0.0,
            shake: None,
            deadlines: HashMap::new(),
            clock: 0.0,
            twinkle: false,
            breath: 0.0,
            picture: None,
            hits: vec![],
            hover_button: None,
            animations: true,
            status_extra: json!({}),
            menu_ids: HashMap::new(),
        };
        island.read_settings();
        let icon = island.icon_name();
        let a = island.area(&icon);
        island.areas.push(a);
        let s = island.area("");
        island.areas.push(s);
        if let Some(e) = err {
            island.comps.errors.insert("lib".into(), e);
        }
        island.apply_icon();
        island.refresh();
        island.report(json!({}));
        island
    }

    fn area(&mut self, name: &str) -> Area {
        self.next_id += 1;
        Area { id: self.next_id, name: name.into(), t: 0.0, p: None, task: None, seconds: 0.0 }
    }

    // ---- settings and the icon ----
    pub fn read_settings(&mut self) {
        self.settings = read_json(&self.settings_path).filter(Value::is_object).unwrap_or_else(|| json!({}));
    }

    pub fn save_settings(&self) {
        if let Some(d) = self.settings_path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        write_json(&self.settings_path, &self.settings);
    }

    fn icon_name(&self) -> String {
        let want = self.settings.get("icon").and_then(Value::as_str).unwrap_or("atoll");
        if self.comps.meta.get(want).map(|m| m.kind() == "icon").unwrap_or(false) {
            want.into()
        } else {
            "atoll".into()
        }
    }

    fn picture_file(&self) -> Option<String> {
        let f = self.settings.get("icon_file")?.as_str()?;
        Path::new(f).is_file().then(|| f.to_string())
    }

    pub fn apply_icon(&mut self) {
        let file = if self.settings.get("icon").and_then(Value::as_str) == Some("file") { self.picture_file() } else { None };
        self.picture = file.and_then(|f| {
            let symbolic = f.to_lowercase().ends_with("-symbolic.svg");
            load_picture(Path::new(&f), 40).map(|p| (f, p, symbolic))
        });
        let name = self.icon_name();
        if self.areas[0].name != name {
            self.comps.forget(self.areas[0].id);
            self.areas[0] = self.area(&name);
        }
    }

    fn set_icon(&mut self, name: &str) {
        self.settings["icon"] = json!(name);
        self.save_settings();
        self.apply_icon();
        self.retarget();
    }

    // ---- which task is shown ----
    fn read(&self) -> Vec<Task> {
        let n = now();
        let mut tasks: Vec<Task> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| {
                let name = f.file_name().to_string_lossy().into_owned();
                if !name.ends_with(".json") || name.starts_with('.') {
                    return None;
                }
                Task::from(read_json(&f.path())?)
            })
            .filter(|t| t.live() || n - t.updated < KEEP_FINISHED)
            .collect();
        // A task reported by a script says more than "that conversation is busy", so it replaces it.
        let covered: HashSet<Option<String>> =
            tasks.iter().filter(|t| !t.claude() && t.state == "running" && n - t.updated < STALE).map(|t| t.session.clone()).collect();
        tasks.retain(|t| !t.claude() || t.state == "action" || !covered.contains(&t.session));
        tasks.sort_by(|a, b| b.started.partial_cmp(&a.started).unwrap_or(std::cmp::Ordering::Equal));
        tasks
    }

    fn rank(&self, t: &Task) -> f64 {
        let age = now() - t.updated;
        if t.state == "action" {
            return if t.nonce.is_some() { 0.0 } else { 1.0 };
        }
        if Some(&t.id) == self.pinned.as_ref() && (t.state == "running" || now() - self.pinned_at < SHOW_DONE) {
            return 2.0;
        }
        if t.state == "running" {
            return if t.claude() { 5.0 } else if age > STALE { 6.0 } else { 4.0 };
        }
        if age < SHOW_DONE && !self.seen.contains(&t.key()) {
            if t.state == "failed" { 2.5 } else { 3.0 }
        } else {
            9.0
        }
    }

    pub fn refresh(&mut self) {
        self.tasks = self.read();
        let pin_ok = self.tasks.iter().find(|t| Some(&t.id) == self.pinned.as_ref()).map(|p| p.state == "running" || now() - self.pinned_at <= SHOW_DONE);
        if pin_ok != Some(true) {
            self.pinned = None;
        }
        let mut ranked: Vec<(f64, Task)> = self.tasks.iter().map(|t| (self.rank(t), t.clone())).collect();
        ranked.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let task = ranked.into_iter().next().filter(|(r, _)| *r < 9.0).map(|(_, t)| t);
        let mut play = None;
        for t in &self.tasks {
            let before = self.known.insert(t.id.clone(), t.state.clone());
            if self.started && Some(&t.id) == task.as_ref().map(|x| &x.id) && Some(&t.state) != before.as_ref() {
                play = Some(match t.state.as_str() {
                    "done" => "confetti",
                    "running" => "sweep",
                    _ => "shake",
                });
            }
        }
        let ids: HashSet<String> = self.tasks.iter().map(|t| t.id.clone()).collect();
        self.known.retain(|k, _| ids.contains(k));
        self.started = true;
        match play {
            Some("shake") => self.shake = Some(0.0),
            Some(name) => {
                self.play(name);
            }
            None => {}
        }
        self.show(task);
    }

    fn shorts(t: &Task) -> String {
        match t.state.as_str() {
            "done" => "Done".into(),
            "failed" => "Stopped".into(),
            "action" => "Your turn".into(),
            _ => {
                if let Some(p) = t.percent {
                    format!("{}%", p.floor())
                } else if let Some((d, n)) = t.steps() {
                    format!("{d}/{n}")
                } else {
                    String::new()
                }
            }
        }
    }

    fn visual(&self, t: &Task) -> String {
        if let Some(s) = &t.show {
            if self.comps.meta.get(s).map(|m| m.kind() == "visual").unwrap_or(false) {
                return s.clone();
            }
        }
        if t.percent.is_some() {
            "bar".into()
        } else if t.steps().is_some() {
            "steps".into()
        } else {
            "wave".into()
        }
    }

    fn show(&mut self, t: Option<Task>) {
        let switched = t.as_ref().map(|x| &x.id) != self.task.as_ref().map(|x| &x.id);
        self.task = t.clone();
        if let Some(t) = &t {
            if self.title_wanted != t.title {
                let first = self.title_shown.is_empty() || switched;
                self.title_wanted = t.title.clone();
                if first || !self.animations {
                    self.title_shown = t.title.clone();
                    self.title_phase = None;
                } else if self.title_phase.is_none() {
                    self.title_phase = Some(0.0);
                }
            }
            let visual = if t.state == "running" { self.visual(t) } else { String::new() };
            if visual != self.areas[1].name || switched {
                self.comps.forget(self.areas[1].id);
                self.areas[1] = self.area(&visual);
                self.slot_born = 0.0;
            }
        } else {
            self.title_shown.clear();
            self.title_wanted.clear();
            self.title_phase = None;
            if !self.areas[1].name.is_empty() {
                self.areas[1] = self.area("");
            }
        }
        let asks = t.as_ref().map(|t| t.state == "action" && t.nonce.as_ref().map(|n| !self.closed.contains(n)).unwrap_or(false)).unwrap_or(false);
        if asks {
            self.set_open(Open::Ask);
        } else if self.open == Open::Ask || self.card_tasks().is_empty() {
            self.set_open(Open::No);
        }
        if self.open != Open::No {
            self.fill_card();
        }
        self.retarget();
        let idle = t.is_none();
        if idle && !self.deadlines.contains_key("twinkle") {
            self.deadlines.insert("twinkle", self.clock + 14.0);
        } else if !idle {
            self.deadlines.remove("twinkle");
        }
    }

    fn unseen(&self) -> Option<bool> {
        if self.task.is_some() {
            return None;
        }
        let finished: Vec<&Task> =
            self.tasks.iter().filter(|x| (x.state == "done" || x.state == "failed") && !x.claude() && !self.seen.contains(&x.key())).collect();
        if finished.is_empty() {
            None
        } else {
            Some(finished.iter().any(|x| x.state == "failed"))
        }
    }

    fn others(&self) -> Vec<&Task> {
        match &self.task {
            Some(t) => self.tasks.iter().filter(|x| x.id != t.id && x.live()).collect(),
            None => vec![],
        }
    }

    // ---- sizes ----
    fn title_style() -> (f32, Weight) {
        (10.0 * PT, Weight::Semibold)
    }

    /// The row's parts and their natural widths: icon, title, slot, short, more, unseen.
    fn row_parts(&self) -> Vec<(&'static str, f32)> {
        let mut parts = vec![("icon", 20.0)];
        let (size, w) = Self::title_style();
        if let Some(t) = &self.task {
            parts.push(("title", font::width(&self.title_shown, size, w).min(250.0)));
            if !self.areas[1].name.is_empty() && !(self.open != Open::No && self.drawn_below()) {
                parts.push(("slot", self.comps.meta.get(&self.areas[1].name).and_then(|m| m.width).unwrap_or(64.0)));
            }
            let short = Self::shorts(t);
            if !short.is_empty() {
                parts.push(("short", font::width(&short, size, w)));
            }
            let n = self.others().len();
            if n > 0 {
                parts.push(("more", font::width(&format!("+{n}"), 8.0 * PT, Weight::Bold) + 12.0));
            }
        } else if self.unseen().is_some() {
            parts.push(("unseen", 7.0));
        }
        parts
    }

    fn drawn_below(&self) -> bool {
        self.comps.meta.get(&self.areas[1].name).and_then(|m| m.card).is_some()
    }

    pub fn retarget(&mut self) {
        self.row_h = BASE.min(28.0);
        let parts = self.row_parts();
        let natural: f32 = parts.iter().map(|p| p.1).sum::<f32>() + 8.0 * (parts.len() as f32 - 1.0);
        let has = self.task.is_some() || self.unseen().is_some();
        let pill = if has { natural.ceil() + 24.0 } else { 46.0 };
        self.row_w = if self.open != Open::No { CARD - 36.0 } else if has { pill - 24.0 } else { 20.0 };
        let lift = if self.pressed { -4.0 } else if self.hover { 1.0 } else { 0.0 };
        if self.open != Open::No {
            self.w.target = CARD;
            self.h.target = self.row_h + 8.0 + self.card_height();
        } else {
            self.w.target = pill + if lift > 0.0 { 14.0 } else { lift };
            self.h.target = BASE + if lift > 0.0 { 4.0 } else { lift / 2.0 };
        }
        if !self.animations {
            self.w.jump();
            self.h.jump();
        }
    }

    // ---- the card ----
    fn card_tasks(&self) -> Vec<Task> {
        match &self.task {
            Some(t) => vec![t.clone()],
            None => self.tasks.iter().filter(|t| (t.state == "done" || t.state == "failed") && !t.claude()).take(3).cloned().collect(),
        }
    }

    fn set_open(&mut self, open: Open) {
        if self.open == open {
            return;
        }
        self.open = open;
        if open != Open::No {
            self.card_key.clear();
            self.fill_card();
            self.card_goal = 1.0;
            self.card_delay = 0.07;
        } else {
            self.card_goal = 0.0;
            self.card_delay = 0.0;
        }
        self.retarget();
    }

    fn times(&self, t: &Task) -> String {
        let n = now();
        if t.state != "running" {
            if t.state == "action" {
                return String::new();
            }
            let ago = if n - t.updated < 60.0 { "just now".into() } else { format!("{} ago", duration(n - t.updated)) };
            return format!("{} {ago}", if t.state == "done" { "Finished" } else { "Stopped" });
        }
        let mut parts = vec![format!("Running for {}", duration(n - t.started))];
        if let Some(e) = t.eta.filter(|e| *e > 0.0) {
            parts.push(format!("about {} left", duration((e - (n - t.updated)).max(0.0))));
        }
        if !t.claude() && n - t.updated > STALE {
            parts.push(format!("no news for {}, it may have stopped", duration(n - t.updated)));
        }
        parts.join(", ")
    }

    fn text_item(&self, text: &str, style: &str) -> Item {
        let (size, weight, color) = match style {
            "line" => (10.0 * PT, Weight::Regular, 0xe2dfd5),
            "dim" => (9.5 * PT, Weight::Regular, 0xb5b1a5),
            "now" => (9.5 * PT, Weight::Semibold, 0xfaf9f5),
            "head" => (10.0 * PT, Weight::Semibold, 0xfaf9f5),
            _ => (9.5 * PT, Weight::Regular, 0xb5b1a5),
        };
        Item::Text { lines: font::wrap(text, size, weight, CARD - 36.0), size, weight, color, times_of: None }
    }

    fn fill_card(&mut self) {
        let list = self.card_tasks();
        let others: Vec<String> = self.others().iter().map(|t| t.title.clone()).collect();
        let key = json!([list.iter().map(|t| json!([t.id, t.title, t.detail, t.state, t.show, t.raw.get("steps"), t.nonce, t.raw.get("buttons"), t.percent.is_none()])).collect::<Vec<_>>(), others]).to_string();
        if key != self.card_key {
            self.card_key = key;
            for a in self.areas.drain(2..) {
                self.comps.forget(a.id);
            }
            self.items.clear();
            for t in &list {
                self.card_for(t);
            }
            if !others.is_empty() {
                let it = self.text_item(&format!("Also running: {}. Right-click to switch.", others.join(", ")), "dim");
                self.items.push(it);
            }
        }
        for i in 0..self.items.len() {
            if let Item::Text { times_of: Some(id), .. } = &self.items[i] {
                let text = list.iter().find(|t| &t.id == id).map(|t| self.times(t)).unwrap_or_default();
                let size = 9.5 * PT;
                if let Item::Text { lines, .. } = &mut self.items[i] {
                    *lines = if text.is_empty() { vec![] } else { font::wrap(&text, size, Weight::Regular, CARD - 36.0) };
                }
            }
        }
    }

    fn card_for(&mut self, t: &Task) {
        if self.task.is_none() || t.title.chars().count() > 24 {
            let it = self.text_item(&t.title, "head");
            self.items.push(it);
        }
        if t.state == "running" {
            let visual = self.visual(t);
            if let Some(tall) = self.comps.meta.get(&visual).and_then(|m| m.card) {
                let mut a = self.area(&visual);
                a.task = Some(t.id.clone());
                self.areas.push(a);
                self.items.push(Item::Canvas { area: self.areas.len() - 1, height: tall });
            }
        }
        for line in t.detail.split('\n').filter(|l| !l.is_empty()).take(12) {
            let it = self.text_item(line, "line");
            self.items.push(it);
        }
        let items: Vec<(String, String)> = t
            .raw
            .get("steps")
            .and_then(|s| s.get("items"))
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|s| (s["state"].as_str().unwrap_or("todo").to_string(), s["text"].as_str().unwrap_or("").to_string())).collect())
            .unwrap_or_default();
        if !items.is_empty() {
            let first = items.iter().position(|s| s.0 != "done").map(|i| i as i64).unwrap_or(-1);
            let at = (first - 2).min(items.len() as i64 - 6).max(0) as usize;
            for (state, text) in items.iter().skip(at).take(6) {
                let mark = match state.as_str() {
                    "done" => "✓",
                    "now" => "✱",
                    _ => "○",
                };
                let it = self.text_item(&format!("{mark}  {text}"), if state == "now" { "now" } else { "step" });
                self.items.push(it);
            }
        }
        self.items.push(Item::Text { lines: vec![], size: 9.5 * PT, weight: Weight::Regular, color: 0xb5b1a5, times_of: Some(t.id.clone()) });
        if t.state == "action" && t.nonce.is_some() {
            let mut list: Vec<(String, Option<String>, String)> = t.buttons().into_iter().map(|(k, l)| (l, Some(k), t.id.clone())).collect();
            list.push(("Hide".into(), None, t.id.clone()));
            self.items.push(Item::Buttons { list });
        }
    }

    fn item_height(&self, it: &Item) -> f32 {
        match it {
            Item::Text { lines, size, weight, .. } => lines.len() as f32 * font::line_metrics(*size, *weight).0,
            Item::Canvas { height, .. } => *height,
            Item::Buttons { .. } => 6.0 + 14.0 + font::line_metrics(10.0 * PT, Weight::Semibold).0,
        }
    }

    fn card_height(&self) -> f32 {
        let shown: Vec<f32> = self.items.iter().map(|i| self.item_height(i)).filter(|h| *h > 0.0).collect();
        4.0 + shown.iter().sum::<f32>() + 7.0 * (shown.len() as f32 - 1.0).max(0.0) + 16.0
    }

    // ---- the clock ----
    /// Whether frames are needed now; else the window can wait for events.
    pub fn moving(&self) -> bool {
        let busy = self.task.as_ref().map(|t| t.live()).unwrap_or(false);
        busy || self.energy > 0.0 || self.hover || self.w.value != self.w.target || self.h.value != self.h.target
            || !self.overlays.is_empty() || self.title_phase.is_some() || self.shake.is_some() || self.card_alpha != self.card_goal
            || self.slot_born < 0.4 || self.twinkle
    }

    /// Advances everything by dt seconds. Returns true when the island must be drawn again.
    pub fn tick(&mut self, dt: f32) -> bool {
        self.clock += dt as f64;
        let n = self.clock;
        let due: Vec<&'static str> = self.deadlines.iter().filter(|(_, at)| **at <= n).map(|(k, _)| *k).collect();
        for d in due {
            self.deadlines.remove(d);
            self.deadline(d);
        }
        let mut changed = self.w.step(dt, 330.0) | self.h.step(dt, 330.0);
        let busy = self.task.as_ref().map(|t| t.live()).unwrap_or(false);
        let goal = if busy { 1.0 } else if self.hover || self.twinkle { 0.8 } else { 0.0 };
        self.energy += (goal - self.energy) * (1.0 - (-dt * 6.0).exp());
        if (goal - self.energy).abs() < 0.01 {
            self.energy = goal;
        }
        self.breath = (self.breath + dt * 3.0) % std::f32::consts::TAU;
        for a in self.areas.iter_mut().chain(self.overlays.iter_mut()) {
            a.t += dt;
        }
        let parts: Vec<Option<f32>> = self.areas.iter().map(|a| self.part(a)).collect();
        for (a, part) in self.areas.iter_mut().zip(parts) {
            a.p = part.map(|g| {
                let p = a.p.unwrap_or(0.0);
                p + (g - p) * (1.0 - (-dt * 7.0).exp())
            });
        }
        let ended: Vec<u64> = self.overlays.iter().filter(|o| o.t > o.seconds).map(|o| o.id).collect();
        self.overlays.retain(|o| o.t <= o.seconds);
        for id in ended {
            self.comps.forget(id);
        }
        self.slot_born += dt;
        if let Some(p) = self.title_phase.map(|p| p + dt) {
            self.title_phase = Some(p);
            if p >= 0.11 && self.title_shown != self.title_wanted {
                self.title_shown = self.title_wanted.clone();
                self.retarget();
            }
            if p >= 0.33 {
                self.title_phase = None;
            }
        }
        if let Some(s) = self.shake.as_mut() {
            *s += dt;
            if *s > 0.42 {
                self.shake = None;
            }
        }
        if self.card_delay > 0.0 {
            self.card_delay -= dt;
        } else if self.card_alpha != self.card_goal {
            let speed = if self.card_goal > self.card_alpha { dt / 0.26 } else { dt / 0.11 };
            self.card_alpha = if self.card_goal > self.card_alpha { (self.card_alpha + speed).min(1.0) } else { (self.card_alpha - speed).max(0.0) };
            if self.card_alpha == 0.0 && self.open == Open::No {
                self.items.clear();
                self.card_key.clear();
                for a in self.areas.drain(2..) {
                    self.comps.forget(a.id);
                }
            }
        }
        changed |= self.moving();
        changed
    }

    fn part(&self, a: &Area) -> Option<f32> {
        let t = match &a.task {
            Some(id) => self.tasks.iter().find(|t| &t.id == id),
            None => self.task.as_ref(),
        }?;
        if t.state != "running" {
            Some(1.0)
        } else {
            t.percent.map(|p| p as f32 / 100.0)
        }
    }

    fn deadline(&mut self, name: &str) {
        match name {
            "twinkle" => {
                self.twinkle = true;
                self.deadlines.insert("twinkle-end", self.clock + 1.3);
                self.deadlines.insert("twinkle", self.clock + 14.0);
            }
            "twinkle-end" => self.twinkle = false,
            "peek" => {
                if self.card_tasks().is_empty() {
                    return;
                }
                let ask = self.task.as_ref().map(|t| t.nonce.is_some() && t.state == "action").unwrap_or(false);
                if let Some(n) = self.task.as_ref().and_then(|t| t.nonce.clone()) {
                    self.closed.remove(&n);
                }
                self.set_open(if ask { Open::Ask } else { Open::Hover });
                for t in self.card_tasks() {
                    self.seen.insert(t.key());
                }
            }
            "unpeek" => {
                self.set_open(Open::No);
                self.refresh();
            }
            _ => {}
        }
    }

    pub fn play(&mut self, name: &str) -> bool {
        let Some(m) = self.comps.meta.get(name) else { return false };
        if m.kind() != "overlay" || !self.animations {
            return false;
        }
        let secs = m.seconds.unwrap_or(1.0);
        let mut a = self.area(name);
        a.seconds = secs;
        self.overlays.push(a);
        true
    }

    // ---- pointer, in island coordinates (logical pixels, 0,0 at the island's top left) ----
    pub fn inside(&self, x: f32, y: f32) -> bool {
        x >= 0.0 && y >= 0.0 && x <= self.w.value && y <= self.h.value
    }

    pub fn pointer(&mut self, x: f32, y: f32) {
        let inside = self.inside(x, y);
        if inside != self.hover {
            self.hover = inside;
            self.hovered();
        }
        let b = self.hits.iter().position(|h| x >= h.rect.0 && y >= h.rect.1 && x <= h.rect.0 + h.rect.2 && y <= h.rect.1 + h.rect.3);
        self.hover_button = if self.card_alpha > 0.5 { b } else { None };
    }

    pub fn leave(&mut self) {
        self.hover_button = None;
        if self.hover {
            self.hover = false;
            self.hovered();
        }
    }

    fn hovered(&mut self) {
        self.deadlines.remove("peek");
        self.deadlines.remove("unpeek");
        if self.hover {
            self.deadlines.insert("peek", self.clock + 0.55);
        } else {
            self.pressed = false;
            if self.open == Open::Hover {
                self.deadlines.insert("unpeek", self.clock + 0.22);
            }
        }
        self.retarget();
    }

    /// A drag began: the card that hover opened folds away, so the island is small while it moves.
    pub fn drag_started(&mut self) {
        self.pressed = false;
        self.deadlines.remove("peek");
        if self.open == Open::Hover {
            self.set_open(Open::No);
        }
        self.retarget();
    }

    pub fn press(&mut self) {
        self.pressed = true;
        self.retarget();
    }

    /// A left click that was not a drag. A button in the card answers; elsewhere it opens Claude.
    pub fn click(&mut self, x: f32, y: f32) -> Option<Action> {
        self.pressed = false;
        self.retarget();
        if self.card_alpha > 0.5 {
            if let Some(h) = self.hits.iter().find(|h| x >= h.rect.0 && y >= h.rect.1 && x <= h.rect.0 + h.rect.2 && y <= h.rect.1 + h.rect.3).cloned() {
                let t = self.tasks.iter().find(|t| t.id == h.task).cloned();
                if let (Some(t), Some(key)) = (&t, &h.key) {
                    write_json(&self.dir.join(format!("{}.answer", t.id)), &json!({"nonce": t.nonce, "key": key}));
                }
                if let Some(n) = t.and_then(|t| t.nonce) {
                    self.closed.insert(n);
                }
                self.refresh();
                return None;
            }
        }
        let t = self.task.clone();
        if let Some(t) = &t {
            if t.state != "running" {
                self.seen.insert(t.key());
            }
        }
        if self.open == Open::Hover {
            self.set_open(Open::No);
        }
        Some(Action::OpenClaude(t.and_then(|t| t.host)))
    }

    pub fn release(&mut self) {
        self.pressed = false;
        self.retarget();
    }

    fn pin(&mut self, id: Option<String>) {
        self.pinned = id;
        self.pinned_at = now();
        self.refresh();
    }

    // ---- the right-click menu ----
    pub fn menu(&mut self) -> Vec<MenuEntry> {
        self.deadlines.remove("peek");
        if self.open == Open::Hover {
            self.set_open(Open::No);
        }
        self.menu_ids.clear();
        let mut out = vec![];
        let mut next = 1u32;
        let mut add = |out: &mut Vec<MenuEntry>, ids: &mut HashMap<u32, MenuChoice>, label: String, checked: bool, choice: Option<MenuChoice>| {
            let id = match choice {
                Some(c) => {
                    ids.insert(next, c);
                    next += 1;
                    next - 1
                }
                None => 0,
            };
            out.push(MenuEntry { label, id, checked, separator: false });
        };
        let sep = |out: &mut Vec<MenuEntry>| out.push(MenuEntry { label: String::new(), id: 0, checked: false, separator: true });
        let picture = self.picture_file().is_some();
        let ids = &mut self.menu_ids;
        let live: Vec<&Task> = self.tasks.iter().filter(|t| t.live()).collect();
        let old: Vec<&Task> = self.tasks.iter().filter(|t| !t.live() && !t.claude()).collect();
        add(&mut out, ids, if live.is_empty() { "Claude is not working on anything".into() } else { "Show on the island".into() }, false, None);
        for t in &live {
            let s = Self::shorts(t);
            let label = if s.is_empty() { t.title.clone() } else { format!("{}  ·  {s}", t.title) };
            add(&mut out, ids, label, Some(&t.id) == self.pinned.as_ref(), Some(MenuChoice::Pin(Some(t.id.clone()))));
        }
        if !live.is_empty() {
            add(&mut out, ids, "Choose for me".into(), self.pinned.is_none(), Some(MenuChoice::Pin(None)));
        }
        if !old.is_empty() {
            sep(&mut out);
            add(&mut out, ids, "Finished".into(), false, None);
            for t in old.iter().take(5) {
                add(&mut out, ids, format!("{}  ·  {}", t.title, Self::shorts(t)), Some(&t.id) == self.pinned.as_ref(), Some(MenuChoice::Pin(Some(t.id.clone()))));
            }
            add(&mut out, ids, "Clear finished".into(), false, Some(MenuChoice::ClearFinished));
        }
        sep(&mut out);
        add(&mut out, ids, "Icon".into(), false, None);
        let icon = self.settings.get("icon").and_then(Value::as_str).unwrap_or("atoll").to_string();
        for (name, m) in &self.comps.meta {
            if m.kind() == "icon" {
                let mut label = name.clone();
                label[..1].make_ascii_uppercase();
                add(&mut out, ids, label, icon == *name, Some(MenuChoice::Icon(name.clone())));
            }
        }
        if picture {
            add(&mut out, ids, "Your picture".into(), icon == "file", Some(MenuChoice::Icon("file".into())));
        }
        add(&mut out, ids, "Choose a picture…".into(), false, Some(MenuChoice::ChoosePicture));
        sep(&mut out);
        let home = self.settings.get("position").map(Value::is_null).unwrap_or(true);
        if !home {
            add(&mut out, ids, "Back to the top center".into(), false, Some(MenuChoice::Home));
        }
        add(&mut out, ids, "Open Claude".into(), false, Some(MenuChoice::OpenClaude));
        add(&mut out, ids, "Quit Atoll".into(), false, Some(MenuChoice::Quit));
        out
    }

    pub fn menu_choose(&mut self, id: u32) -> MenuResult {
        let Some(c) = self.menu_ids.get(&id).cloned() else { return MenuResult::None };
        match c {
            MenuChoice::Pin(id) => self.pin(id),
            MenuChoice::ClearFinished => {
                for t in self.tasks.iter().filter(|t| !t.live() && !t.claude()) {
                    let _ = std::fs::remove_file(self.dir.join(format!("{}.json", t.id)));
                }
                self.refresh();
            }
            MenuChoice::Icon(name) => self.set_icon(&name),
            MenuChoice::ChoosePicture => return MenuResult::ChoosePicture,
            MenuChoice::Home => return MenuResult::Home,
            MenuChoice::OpenClaude => return MenuResult::OpenClaude,
            MenuChoice::Quit => return MenuResult::Quit,
        }
        MenuResult::None
    }

    pub fn menu_closed(&mut self) {
        self.hover = false;
        self.hovered();
    }

    // ---- commands from atoll.py, and the status it reads back ----
    pub fn command(&mut self) -> bool {
        let Some(c) = read_json(&self.dir.join(".command")) else { return false };
        let nonce = c.get("nonce").cloned().unwrap_or(Value::Null);
        if self.status_extra.get("seen_nonce") == Some(&nonce) {
            return false;
        }
        self.status_extra = json!({"seen_nonce": nonce});
        let name = c.get("name").and_then(Value::as_str).map(String::from);
        match c.get("cmd").and_then(Value::as_str).unwrap_or("") {
            "reload" => {
                match Components::load(&self.ext) {
                    Ok(comps) => {
                        for a in &self.areas {
                            self.comps.forget(a.id);
                        }
                        self.comps = comps;
                        self.version = format!("{}", now());
                        let icon = self.icon_name();
                        self.areas[0] = self.area(&icon);
                        self.areas[1] = self.area("");
                        self.overlays.clear();
                        self.card_key.clear();
                        self.task = None;
                        self.refresh();
                        self.report(json!({"nonce": nonce}));
                    }
                    Err(e) => self.write_status(json!({"ok": false, "error": e, "nonce": nonce})),
                }
            }
            "play" => {
                let played = name.as_deref().map(|n| self.play(n)).unwrap_or(false);
                self.report(json!({"played": if played { json!(name) } else { Value::Null }, "nonce": nonce}));
            }
            "pin" => self.pin(name),
            "icon" => {
                self.read_settings();
                self.apply_icon();
                self.retarget();
                let icon = if self.picture.is_some() { "file".to_string() } else { self.areas[0].name.clone() };
                self.report(json!({"icon": icon, "nonce": nonce}));
            }
            "quit" => return true,
            _ => {}
        }
        false
    }

    pub fn report(&self, extra: Value) {
        let comps: Vec<Value> = self.comps.meta.iter().map(|(n, m)| json!({"name": n, "kind": m.kind(), "about": m.about})).collect();
        let mut s = json!({"ok": true, "components": comps, "errors": self.comps.errors});
        if let (Some(o), Some(e)) = (s.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                o.insert(k.clone(), v.clone());
            }
        }
        self.write_status(s);
    }

    fn write_status(&self, mut s: Value) {
        s["loaded"] = json!(self.version);
        s["pid"] = json!(std::process::id());
        s["island"] = json!("windows");
        write_json(&self.dir.join(".island-status"), &s);
    }

    pub fn accessible_name(&self) -> String {
        match &self.task {
            Some(t) => {
                let s = Self::shorts(t);
                format!("Claude: {}, {}", t.title, if s.is_empty() { "working".into() } else { s })
            }
            None => "Claude".into(),
        }
    }

    // ---- drawing ----
    fn color_of(&self, state: &str) -> u32 {
        self.comps.color(match state {
            "done" => "green",
            "failed" => "red",
            "action" => "amber",
            _ => "clay",
        })
    }

    fn info(&self, a: &Area, w: f32, h: f32) -> (Value, String) {
        let task = match &a.task {
            Some(id) => self.tasks.iter().find(|t| &t.id == id),
            None => self.task.as_ref(),
        };
        let state = task.map(|t| t.state.as_str()).unwrap_or("idle");
        let icon = self.comps.meta.get(&a.name).map(|m| m.kind() == "icon").unwrap_or(false);
        let color = if icon && state != "action" && state != "failed" { self.color_of("running") } else { self.color_of(state) };
        let p = self.part(a).map(|_| a.p.unwrap_or(0.0));
        let info = json!({
            "w": w, "h": h, "t": a.t, "now": now(), "p": p,
            "task": task.map(|t| t.raw.clone()).unwrap_or(json!({})),
            "data": task.and_then(|t| t.raw.get("data").cloned()).filter(Value::is_object).unwrap_or(json!({})),
            "state": state, "energy": self.energy,
        });
        (info, format!("#{color:06x}"))
    }

    fn draw_area(&mut self, i: Option<usize>, overlay: Option<usize>, cv: &mut Canvas, w: f32, h: f32) {
        let a = match (i, overlay) {
            (Some(i), _) => self.areas[i].clone(),
            (_, Some(o)) => self.overlays[o].clone(),
            _ => return,
        };
        if a.name.is_empty() {
            return;
        }
        let (info, color) = self.info(&a, w, h);
        cv.save();
        let r = self.comps.draw(&a.name, a.id, &info, &color, cv);
        cv.new_path();
        cv.restore();
        if r.is_err() {
            if !self.comps.meta.contains_key(&a.name) && overlay.is_none() {
                // Switched off: the normal bar stands in, as on Linux.
                let fallback = if self.comps.meta.get("bar").is_some() { "bar" } else { "" };
                if let Some(i) = i {
                    if self.comps.meta.get(&self.areas[i].name).is_none() && self.areas[i].name != fallback {
                        self.areas[i].name = if i == 0 { "atoll".into() } else { fallback.into() };
                    }
                }
            }
            self.report(json!({}));
        }
    }

    /// Draws the island at `scale` device pixels per logical pixel. The picture includes MARGIN on every side.
    pub fn render(&mut self, scale: f32) -> Pixmap {
        let s = scale;
        let w = 2.0 * (self.w.value * s / 2.0).round() / s;
        let h = (self.h.value * s).round() / s;
        let pw = ((w + 2.0 * MARGIN) * s).ceil() as u32;
        let ph = ((h + 2.0 * MARGIN) * s).ceil() as u32;
        let mut pix = Pixmap::new(pw.max(1), ph.max(1)).unwrap();
        let shake = self.shake.map(|u| shake_at(u / 0.42)).unwrap_or(0.0);
        let base = Transform::from_scale(s, s).pre_translate(MARGIN + shake, MARGIN);
        let radius = (h / 2.0).min(24.0);
        let state = self.task.as_ref().map(|t| t.state.clone()).unwrap_or_default();
        {
            let mut cv = Canvas::new(&mut pix, base);
            // a soft shadow, so that the island stands out on light windows too
            for i in (1..=6).rev() {
                let e = i as f32 * 1.4;
                cv.pill(-e, -e + 2.5, w + 2.0 * e, h + 2.0 * e, radius + e);
                cv.set_color(rgba(0, 0.07 * (1.0 - i as f32 / 7.0)));
                cv.fill();
            }
            cv.pill(0.0, 0.0, w, h, radius);
            cv.set_color(rgba(0x262421, 1.0));
            cv.fill();
            let (border, alpha) = match state.as_str() {
                "action" => (0xeab64e, 0.85),
                "failed" => (0xe5695b, 0.8),
                "done" => (0x8fbf7f, 0.7),
                _ => (0xfaf9f5, 0.13),
            };
            cv.pill(0.5, 0.5, w - 1.0, h - 1.0, radius - 0.5);
            cv.set_line_width(1.0);
            cv.set_color(rgba(border, alpha));
            cv.stroke();
            cv.pill(0.0, 0.0, w, h, radius);
            cv.clip();
            self.draw_row(&mut cv, w, h);
            if self.card_alpha > 0.0 && !self.items.is_empty() {
                self.draw_card(&mut cv, w);
            } else {
                self.hits.clear();
            }
            for o in 0..self.overlays.len() {
                self.draw_area(None, Some(o), &mut cv, w, h);
            }
        }
        pix
    }

    fn draw_row(&mut self, cv: &mut Canvas, w: f32, h: f32) {
        let rw = self.row_w;
        let rh = self.row_h;
        let x0 = ((w - rw) / 2.0).min(20.0).max(12.0);
        let y0 = ((h - rh) / 2.0).min(6.0).max(0.0) - 1.0;
        let parts = self.row_parts();
        let natural: f32 = parts.iter().map(|p| p.1).sum::<f32>() + 8.0 * (parts.len() as f32 - 1.0);
        let extra = (rw - natural).max(0.0);
        let (size, weight) = Self::title_style();
        let (lh, _) = font::line_metrics(size, weight);
        let mid = y0 + rh / 2.0;
        let mut x = x0;
        let task = self.task.clone();
        for (name, width) in parts {
            match name {
                "icon" => {
                    let picture = self.picture.as_ref().map(|(_, p, sym)| (p.clone(), *sym));
                    if let Some((p, symbolic)) = picture {
                        let k = 1.0 + 0.07 * self.energy * self.breath.sin();
                        let side = 20.0 * k;
                        let tint = if matches!(state_of(&task), "action" | "failed") { self.color_of(state_of(&task)) } else { self.comps.color("clay") };
                        draw_picture(cv, &p, x + 10.0 - side / 2.0, mid - side / 2.0, side, symbolic.then_some(tint));
                    } else {
                        cv.save();
                        cv.translate(x, mid - 10.0);
                        self.draw_area(Some(0), None, cv, 20.0, 20.0);
                        cv.restore();
                    }
                    x += width + 8.0;
                }
                "title" => {
                    let width = (width + extra).min(if self.open != Open::No { 1e9 } else { width + extra });
                    let text = font::ellipsize(&self.title_shown, size, weight, width);
                    let (alpha, dy) = match self.title_phase {
                        Some(p) if p < 0.11 => (1.0 - out_quad(p / 0.11), -7.0 * in_quad(p / 0.11)),
                        Some(p) => {
                            let u = (p - 0.11) / 0.22;
                            (clamp(u * 1.6), 8.0 * (1.0 - out_back(u)))
                        }
                        None => (1.0, 0.0),
                    };
                    cv.label(&text, x, mid - lh / 2.0 + dy + 0.5, size, weight, rgba(0xfaf9f5, alpha));
                    x += width + 8.0;
                }
                "slot" => {
                    let u = self.slot_born / 0.32;
                    let k = 0.6 + 0.4 * out_back(u);
                    let sh = 26.0f32.min(BASE - 2.0);
                    cv.save();
                    cv.translate(x + width / 2.0, mid);
                    cv.scale(k, k);
                    cv.translate(-width / 2.0, -sh / 2.0);
                    self.draw_area(Some(1), None, cv, width, sh);
                    cv.restore();
                    x += width + 8.0;
                }
                "short" => {
                    let t = task.as_ref().map(Self::shorts).unwrap_or_default();
                    cv.label(&t, x, mid - lh / 2.0 + 0.5, size, weight, rgba(0xe9e6dc, 1.0));
                    x += width + 8.0;
                }
                "more" => {
                    let n = self.others().len();
                    let bs = 8.0 * PT;
                    let (blh, _) = font::line_metrics(bs, Weight::Bold);
                    let bh = blh + 2.0;
                    cv.pill(x, mid - bh / 2.0, width, bh, 8.0);
                    cv.set_color(rgba(0x45413a, 1.0));
                    cv.fill();
                    cv.label(&format!("+{n}"), x + 6.0, mid - blh / 2.0, bs, Weight::Bold, rgba(0xd6d2c6, 1.0));
                    x += width + 8.0;
                }
                "unseen" => {
                    let failed = self.unseen() == Some(true);
                    cv.pill(x, mid - 3.5, 7.0, 7.0, 3.5);
                    cv.set_color(rgba(if failed { 0xe5695b } else { 0x8fbf7f }, 1.0));
                    cv.fill();
                    x += width + 8.0;
                }
                _ => {}
            }
        }
    }

    fn draw_card(&mut self, cv: &mut Canvas, w: f32) {
        let alpha = self.card_alpha;
        let x0 = (w - CARD) / 2.0 + 18.0;
        let mut y = self.row_h + 8.0 + 4.0;
        let inner = CARD - 36.0;
        self.hits.clear();
        let items = self.items.clone();
        for it in &items {
            let ih = self.item_height(it);
            if ih <= 0.0 {
                continue;
            }
            match it {
                Item::Text { lines, size, weight, color, .. } => {
                    let (lh, _) = font::line_metrics(*size, *weight);
                    for (i, l) in lines.iter().enumerate() {
                        cv.label(l, x0, y + i as f32 * lh, *size, *weight, rgba(*color, alpha));
                    }
                }
                Item::Canvas { area, height } => {
                    cv.save();
                    cv.translate(x0, y);
                    self.draw_area(Some(*area), None, cv, inner, *height);
                    cv.restore();
                }
                Item::Buttons { list } => {
                    let n = list.len() as f32;
                    let bw = (inner - 9.0 * (n - 1.0)) / n;
                    let bh = ih - 6.0;
                    let (size, weight) = (10.0 * PT, Weight::Semibold);
                    let (lh, _) = font::line_metrics(size, weight);
                    for (i, (label, key, task)) in list.iter().enumerate() {
                        let bx = x0 + i as f32 * (bw + 9.0);
                        let by = y + 6.0;
                        let main = i == 0 && key.is_some();
                        let hot = self.hover_button == Some(self.hits.len());
                        let bg = match (main, hot) {
                            (true, false) => 0xd97757,
                            (true, true) => 0xf0a988,
                            (false, false) => 0x45413a,
                            (false, true) => 0x5a554c,
                        };
                        cv.pill(bx, by, bw, bh, 14.0);
                        cv.set_color(rgba(bg, alpha));
                        cv.fill();
                        let text = font::ellipsize(label, size, weight, bw - 20.0);
                        let tw = font::width(&text, size, weight);
                        cv.label(&text, bx + (bw - tw) / 2.0, by + (bh - lh) / 2.0, size, weight, rgba(if main { 0x1f1e1d } else { 0xfaf9f5 }, alpha));
                        self.hits.push(Hit { rect: (bx, by, bw, bh), key: key.clone(), task: task.clone() });
                    }
                }
            }
            y += ih + 7.0;
        }
    }
}

fn state_of(t: &Option<Task>) -> &str {
    t.as_ref().map(|t| t.state.as_str()).unwrap_or("idle")
}

fn shake_at(u: f32) -> f32 {
    let keys = [(0.0, 0.0), (0.2, -7.0), (0.4, 6.0), (0.6, -4.0), (0.8, 2.0), (1.0, 0.0)];
    for w in keys.windows(2) {
        let ((a, va), (b, vb)) = (w[0], w[1]);
        if u <= b {
            return va + (vb - va) * ((u - a) / (b - a)).clamp(0.0, 1.0);
        }
    }
    0.0
}

/// Reads a PNG, JPEG or SVG into a square picture `side` pixels wide.
pub fn load_picture(path: &Path, side: u32) -> Option<Pixmap> {
    let bytes = std::fs::read(path).ok()?;
    let lower = path.to_string_lossy().to_lowercase();
    if lower.ends_with(".svg") {
        let tree = resvg::usvg::Tree::from_data(&bytes, &resvg::usvg::Options::default()).ok()?;
        let size = tree.size();
        let k = side as f32 / size.width().max(size.height());
        let mut pix = Pixmap::new(side, side)?;
        let dx = (side as f32 - size.width() * k) / 2.0;
        let dy = (side as f32 - size.height() * k) / 2.0;
        resvg::render(&tree, Transform::from_row(k, 0.0, 0.0, k, dx, dy), &mut pix.as_mut());
        return Some(pix);
    }
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (iw, ih) = img.dimensions();
    let k = side as f32 / iw.max(ih) as f32;
    let (nw, nh) = (((iw as f32 * k).round() as u32).max(1), ((ih as f32 * k).round() as u32).max(1));
    let small = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Lanczos3);
    let mut pix = Pixmap::new(side, side)?;
    let (ox, oy) = ((side - nw) / 2, (side - nh) / 2);
    for (x, y, p) in small.enumerate_pixels() {
        let c = tiny_skia::ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
        let i = ((y + oy) * side + x + ox) as usize;
        pix.pixels_mut()[i] = c;
    }
    Some(pix)
}

fn draw_picture(cv: &mut Canvas, p: &Pixmap, x: f32, y: f32, side: f32, tint: Option<u32>) {
    let mut src = p.clone();
    if let Some(c) = tint {
        let (r, g, b) = ((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32);
        for px in src.pixels_mut() {
            let a = px.alpha() as f32 / 255.0;
            *px = tiny_skia::PremultipliedColorU8::from_rgba((r * a) as u8, (g * a) as u8, (b * a) as u8, px.alpha()).unwrap();
        }
    }
    let t = cv.transform();
    let k = side / p.width() as f32;
    let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
    cv.pix.draw_pixmap(0, 0, src.as_ref(), &paint, t.pre_translate(x, y).pre_scale(k, k), None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_settles() {
        let mut s = Spring::new(0.0);
        s.target = 100.0;
        let mut n = 0;
        while s.step(1.0 / 60.0, 330.0) {
            n += 1;
            assert!(n < 600);
        }
        assert_eq!(s.value, 100.0);
    }

    #[test]
    fn shake_starts_and_ends_still() {
        assert_eq!(shake_at(0.0), 0.0);
        assert_eq!(shake_at(1.0), 0.0);
        assert_eq!(shake_at(0.2), -7.0);
    }
}
