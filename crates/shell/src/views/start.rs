//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Grouping;
use smooth_core::folders::{self, Folder};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// Pinned by itself or inside a folder.
pub fn is_pinned(st: &State, id: &str) -> bool {
    let pins = pinned(st);
    pins.iter().any(|p| p == id) || st.cfg.bar.start_folders.iter().any(|f| pins.contains(&f.key()) && f.apps.iter().any(|a| a == id))
}
/// What a tile stands for, and the apps in it if it is a folder.
pub struct Entry {
    pub key: String,
    pub name: String,
    pub apps: Vec<String>,
}
const GROUP: &str = "group:";

fn mine(f: &Folder) -> Entry {
    Entry { key: f.key(), name: f.name.clone(), apps: f.apps.clone() }
}
fn single(st: &State, id: &str) -> Entry {
    Entry { key: id.into(), name: st.app_name(id), apps: vec![] }
}
/// The pins, folders among them.
fn pins(st: &State) -> Vec<Entry> {
    pinned(st).iter().filter_map(|k| if folders::is_folder(k) { folders::find(&st.cfg.bar.start_folders, k).map(mine) } else { Some(single(st, k)) }).collect()
}
/// All apps as they are listed: by themselves, or in folders.
fn all(st: &State) -> Vec<Entry> {
    let apps = listed(st);
    let own = |a: &smooth_platform::apps::App| Entry { key: a.id.clone(), name: a.name.clone(), apps: vec![] };
    let mut out: Vec<Entry> = match st.cfg.search.grouping {
        Grouping::Off => return apps.iter().map(own).collect(),
        Grouping::Manual => {
            let taken = &st.cfg.bar.app_folders;
            let there = |f: &Folder| Entry { apps: f.apps.iter().filter(|id| apps.iter().any(|a| a.id == **id)).cloned().collect(), ..mine(f) };
            let loose = apps.iter().filter(|a| !folders::contains(taken, &a.id)).map(own);
            loose.chain(taken.iter().map(there).filter(|e| !e.apps.is_empty())).collect()
        }
        Grouping::Automatic => {
            let mut groups: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
            for a in apps.iter().filter(|a| !a.group.is_empty()) {
                groups.entry(&a.group).or_default().push(a.id.clone());
            }
            // One app alone needs no folder.
            groups.retain(|_, v| v.len() > 1);
            let loose = apps.iter().filter(|a| !groups.contains_key(a.group.as_str())).map(own);
            loose.chain(groups.iter().map(|(name, ids)| Entry { key: format!("{GROUP}{name}"), name: name.to_string(), apps: ids.clone() })).collect()
        }
    };
    out.sort_by_cached_key(|e| e.name.to_lowercase());
    out
}
/// The folder that is open, if it is still there.
fn opened(st: &State) -> Option<Entry> {
    let key = st.start_folder.as_deref()?;
    if folders::is_folder(key) {
        let (pins, apps) = (&st.cfg.bar.start_folders, &st.cfg.bar.app_folders);
        folders::find(pins, key).or_else(|| folders::find(apps, key)).map(mine)
    } else {
        all(st).into_iter().find(|e| e.key == key)
    }
}
/// What is dragged by: `pin:` among the pins, `app:` among all apps, then the key.
fn dragged<'a>(st: &'a State, list: &str, key: &str) -> Option<&'a Option<Landed>> {
    st.start_drag.as_ref().filter(|d| d.0.split_once(':') == Some((list, key))).map(|d| &d.1)
}
fn landing<'a>(st: &'a State, list: &str, key: &str) -> Option<&'a Landed> {
    let (from, to) = st.start_drag.as_ref()?;
    to.as_ref().filter(|to| from.split_once(':').is_some_and(|f| f.0 == list) && to.target == key)
}

/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let pins = pins(st).len().div_ceil(COLS).clamp(1, 3) as f32;
    let recent = if st.cfg.search.recent { st.recent.len().min(6).div_ceil(2) as f32 } else { 0.0 };
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = if listed(st).is_empty() { 0.0 } else { 34.0 + 2.4 * TILE };
    let list = 30.0 + pins * TILE + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps;
    (640.0, (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let list = if let Some(f) = opened(st) {
        HEAD + f.apps.len().div_ceil(COLS) as f32 * TILE
    } else {
        let all = all(st).len();
        30.0 + pins(st).len().div_ceil(COLS).max(1) as f32 * TILE
            + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 }
            + if all == 0 { 0.0 } else { 34.0 + all.div_ceil(COLS) as f32 * TILE }
    };
    ui.out.body = Some((a, list));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

/// One app or folder. `list` is where it can be dragged about, empty if it stays put.
fn tile(ui: &mut Ui, r: Rect, e: &Entry, list: &str) {
    let (st, c) = (ui.st, ui.c);
    let q = r.inset(4.0, 3.0);
    let folder = !e.apps.is_empty();
    let id = &e.key;
    let held = !list.is_empty() && dragged(st, list, id).is_some();
    if let Some(to) = (!list.is_empty()).then(|| landing(st, list, id)).flatten() {
        if to.into {
            ui.p.fill(q, 16.0, c.accent.alpha(0.3));
        } else {
            // The side on which it will come to lie.
            let order = pinned(st);
            let inside = opened(st).map(|f| f.apps);
            let order = inside.as_ref().unwrap_or(&order);
            let at = |k: &str| order.iter().position(|x| x == k);
            let from = st.start_drag.as_ref().and_then(|d| d.0.split_once(':')).map_or("", |d| d.1);
            let x = if at(from) < at(id) { q.right() - 1.0 } else { q.x - 2.0 };
            ui.p.fill(rect(x, q.y + 10.0, 3.0, q.h - 20.0), 1.5, c.accent);
        }
    }
    let act = if folder { Act::Folder(id.clone()) } else { Act::Launch(id.clone()) };
    let s = ui.spot(q, &e.name, 16.0, act);
    s.alt = match () {
        _ if !folder => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
        _ if folders::is_folder(id) => Act::Open(What::Menu(Menu::Folder(id.clone()))),
        _ => Act::None,
    };
    s.drag = (!list.is_empty()).then(|| format!("{list}:{id}"));
    let pic = rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0);
    if held {
        ui.p.fill(pic, 12.0, c.track);
    } else if folder {
        // The first four are its cover.
        ui.p.fill(pic.inset(-4.0, -4.0), 12.0, c.track);
        for (i, app) in e.apps.iter().take(4).enumerate() {
            let key = st.cfg.bar.icons.get(app).map_or(app.as_str(), |s| s.as_str());
            ui.picture(&IconRef::App(key.into()), rect(pic.x + (i % 2) as f32 * 21.0, pic.y + (i / 2) as f32 * 21.0, 19.0, 19.0));
        }
    } else {
        let key = st.cfg.bar.icons.get(id).map_or(id.as_str(), |s| s.as_str());
        ui.picture(&IconRef::App(key.into()), pic);
    }
    ui.center(&e.name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, c.text);
}

/// The line above the apps of an open folder.
const HEAD: f32 = 46.0;

fn folder_body(ui: &mut Ui, mut a: Rect, f: Entry) {
    let (st, c) = (ui.st, ui.c);
    let mine = folders::is_folder(&f.key);
    let list = if folders::find(&st.cfg.bar.start_folders, &f.key).is_some() {
        "pin"
    } else if mine {
        "app"
    } else {
        ""
    };
    let mut head = a.cut_top(HEAD).inset(2.0, 5.0);
    let back = head.cut_left(36.0);
    // Dropping an app on the arrow takes it out.
    if landing(st, list, "").is_some() {
        ui.p.fill(back, 18.0, c.accent.alpha(0.3));
    }
    ui.icon_button(back, g::BACK, tr("Back"), Act::FolderClose).drag = mine.then(|| format!("{list}:"));
    head.cut_left(8.0);
    if mine {
        ui.field(head.cut_left(260.0), Field::Folder, tr("Folder name"), None, 13.0);
    } else {
        ui.text(&f.name, head, 14.0, 600, c.text);
    }
    for row in f.apps.chunks(COLS) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, &single(st, id), list);
        }
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    if let Some(f) = opened(st) {
        return folder_body(ui, a, f);
    }
    ui.text(tr("Pinned"), a.cut_top(30.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    let pins = pins(st);
    if pins.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(COLS) {
        for (e, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, e, "pin");
        }
    }
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    let all = all(st);
    if !all.is_empty() {
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    let list = if st.cfg.search.grouping == Grouping::Manual { "app" } else { "" };
    for row in all.chunks(COLS) {
        for (e, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, e, list);
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}
