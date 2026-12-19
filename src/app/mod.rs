//! The task app: state, messages and update logic.
//! Drawing lives in `view`, tray / hotkey plumbing in `platform`.

mod platform;
mod view;

use crate::store::{Doc, List, Store, Task, now};
use crate::win;
use global_hotkey::GlobalHotKeyManager;
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{Id, operation, scrollable, text_editor};
use iced::{Subscription, Task as Cmd, event, window};
use platform::{MENU_AGENT, MENU_AUTOSTART, MENU_LITE, MENU_OPEN, MENU_PHONE, MENU_QUIT, Tray};
use std::time::{Duration, Instant};

pub const TITLE: &str = "MyTasks";

const ADD_INPUT: &str = "add";
const ADD_DETAILS: &str = "add-details";
const TASKS: &str = "tasks";
/// How long a freshly added task stays highlighted.
const FLASH: Duration = Duration::from_millis(1400);
const LIST_INPUT: &str = "list-edit";
/// How long a finished task lingers (check fills, line strikes, row fades) before moving.
const COMPLETE: Duration = Duration::from_millis(700);
const FILL: Duration = Duration::from_millis(220);
const FADE_FROM: Duration = Duration::from_millis(430);
const TOAST_FOR: Duration = Duration::from_secs(6);
/// Typing in the editor is saved this long after the last keystroke.
const SAVE_DELAY: Duration = Duration::from_millis(600);
/// How long after hiding the window its memory is handed back to Windows.
const TRIM_AFTER: Duration = Duration::from_millis(1500);
/// Pixels the list travels per wheel notch.
const SCROLL_STEP: f32 = 80.0;
/// How quickly the list closes the distance to its target (per second; higher is snappier).
const SCROLL_SPEED: f32 = 16.0;
/// How far the cursor travels with the button held before a press becomes a drag.
const DRAG_SLOP: f32 = 6.0;
/// Dragging a task this close to the top or bottom of the list scrolls it.
const EDGE_ZONE: f32 = 44.0;
/// Fastest edge scrolling while dragging, in pixels per second.
const EDGE_SPEED: f32 = 900.0;

struct Expanded {
    id: u64,
    title: String,
    details: text_editor::Content,
    notes: text_editor::Content,
    /// Notes stay folded away until asked for, or when the task already has some.
    notes_open: bool,
}

/// A task picked up with the mouse to be moved to another position.
struct DragState {
    id: u64,
    /// Where the press happened; unknown until the cursor first moves.
    origin: Option<iced::Point>,
    at: iced::Point,
    /// False while it may still be a plain click.
    active: bool,
}

/// What the toast's "undo" button takes back.
enum Undo {
    Deleted(Task),
    Completed(u64),
    /// A whole list, where it sat among the lists, and the tasks that went with it.
    DeletedList(List, usize, Vec<Task>),
}

struct ListEdit {
    /// `None` while creating a new list.
    id: Option<String>,
    name: String,
}

struct Toast {
    text: String,
    undo: bool,
    error: bool,
}

pub struct App {
    store: Store,
    doc: Doc,
    add_text: String,
    add_details: String,
    /// The task that was just added, highlighted briefly so the eye finds it.
    flash: Option<(u64, Instant)>,
    expanded: Option<Expanded>,
    selected: Option<u64>,
    list_edit: Option<ListEdit>,
    completing: Vec<(u64, Instant)>,
    shown_progress: f32,
    /// Set while the "delete this list?" dialog is open.
    confirm_delete: bool,
    /// Smooth wheel scrolling: where the list is, where it is gliding to, and how far it can go.
    scroll_y: f32,
    scroll_target: f32,
    scroll_max: f32,
    /// Time of the last glide step; `None` while the list is at rest.
    scroll_at: Option<Instant>,
    /// Where the task list sits in the window, once it has reported in.
    list_bounds: Option<iced::Rectangle>,
    /// Position (among the open tasks) of the row under the cursor.
    hover: Option<usize>,
    drag: Option<DragState>,
    /// A drag just ended: the click that the release would otherwise cause is ignored.
    dropped: bool,
    toast: Option<Toast>,
    toast_gen: u64,
    dirty: bool,
    /// The tasks file as this app last read or wrote it. When the file on disk differs,
    /// another program (an AI agent) changed it and the app loads that.
    seen: Option<(std::time::SystemTime, u64)>,
    save_gen: u64,
    undo: Option<Undo>,
    help: bool,
    /// Whether the "connect an AI agent" panel is open.
    agent_panel: bool,
    /// The lists (by id) chosen for the agent there; none chosen means all of them.
    agent_lists: Vec<String>,
    /// The agent may only read.
    agent_read_only: bool,
    /// The running phone server, while phone access is on.
    phone: Option<crate::web::Phone>,
    /// Whether the "use from your phone" panel is open.
    phone_panel: bool,
    /// While phone access is on: Windows Firewall lets phones in. While off: our rule is still there.
    firewall: bool,
    window: Option<window::Id>,
    visible: bool,
    focused: bool,
    hotkey_label: &'static str,
    tray: Tray,
    // Kept alive for the life of the app; dropping it unregisters the hotkey.
    _hotkeys: Option<GlobalHotKeyManager>,
}

#[derive(Debug, Clone)]
pub enum Message {
    WindowReady(Option<window::Id>),
    AddChanged(String),
    AddDetailsChanged(String),
    /// Enter in the name field: move on to "what to do".
    AddNext,
    AddSubmit,
    ShowNotes,
    Toggle(u64),
    /// Marks (or unmarks) the task as the one being worked on right now.
    Working(u64),
    Open(u64),
    Close,
    EditTitle(String),
    EditDetails(text_editor::Action),
    EditNotes(text_editor::Action),
    Delete(u64),
    Undo,
    SelectList(String),
    StartListEdit(Option<String>),
    /// Opens the "delete this list?" dialog.
    AskDeleteList,
    CancelDeleteList,
    /// Confirmed: deletes the list on screen together with its tasks (undoable).
    DeleteList,
    ListEditChanged(String),
    CommitListEdit,
    ToggleShowDone,
    Key(Key, keyboard::Modifiers, bool),
    Focus(bool),
    Frame,
    /// The mouse wheel turned over the task list.
    Wheel(iced::mouse::ScrollDelta),
    /// One step of the scroll glide.
    ScrollFrame,
    /// The list reported its position (after a glide step, a scrollbar drag or a resize).
    Scrolled(scrollable::Viewport),
    /// The cursor entered / left the open task at this position.
    HoverRow(usize),
    LeaveRow(usize),
    PointerDown,
    PointerUp,
    PointerAt(iced::Point),
    /// The tasks file was written, possibly by another program.
    FileChanged,
    Hotkey,
    TrayClick,
    Menu(String),
    CloseRequested,
    Drag,
    Minimize,
    Hide,
    ResizeDir(window::Direction),
    Maximize,
    ToggleHelp,
    /// Opens or closes the "connect an AI agent" panel.
    AgentPanel,
    /// The agent gets every list.
    AgentAll,
    /// Adds a list (by id) to the agent's lists, or takes it out.
    AgentList(String),
    AgentReadOnly(bool),
    /// Copies the setup for the chosen lists.
    AgentCopy,
    /// Opens or closes the "use from your phone" panel.
    PhonePanel,
    /// Turns phone access on or off.
    PhoneSet(bool),
    PhoneCopy,
    /// Asks Windows (with its approval window) to let phones reach MyTasks.
    PhoneAllow,
    /// Replaces the code, locking out devices that have the old one.
    PhoneNewCode,
    /// Asks Windows to take that permission away again.
    PhoneForget,
    /// The firewall was asked; the panel shows where it stands now.
    PhoneFirewall,
    Noop,
    /// Sent a moment after hiding, once the window is really gone.
    TrimMemory,
    ToastTimeout(u64),
    SaveDue(u64),
    #[cfg(feature = "devshot")]
    DevShot(window::Screenshot),
}

/// Emits `msg` after `wait` without blocking the async executor.
/// Changes the Windows Firewall rule off the UI thread (Windows shows its approval window
/// meanwhile), then reports back.
fn ask_firewall(port: Option<u16>) -> Cmd<Message> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        crate::win::firewall_set(port);
        let _ = tx.send(());
    });
    Cmd::perform(rx, |_| Message::PhoneFirewall)
}

fn after(wait: Duration, msg: Message) -> Cmd<Message> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        let _ = tx.send(());
    });
    Cmd::perform(async move { let _ = rx.await; }, move |_| msg)
}
fn editor_text(c: &text_editor::Content) -> String {
    let mut s = c.text();
    if s.ends_with('\n') {
        s.pop();
    }
    s
}

impl App {
    pub fn new(start_hidden: bool) -> (Self, Cmd<Message>) {
        let store = Store::new(crate::data_dir());
        let doc = match store.load() {
            Ok(doc) => doc,
            Err(e) => {
                win::error_box(TITLE, &format!("Could not read {}:\n{e}\n\nThe file was not changed. Close any program that may be locking it and try again.", store.path().display()));
                std::process::exit(1);
            }
        };
        let hotkeys = GlobalHotKeyManager::new().ok();
        let hotkey_label = hotkeys.as_ref().and_then(platform::register_hotkey).unwrap_or("");
        let tray = platform::build_tray(hotkey_label, doc.ui.lite, doc.ui.phone);
        let seen = store.signature();
        let mut app = Self {
            seen,
            store,
            doc,
            add_text: String::new(),
            add_details: String::new(),
            flash: None,
            expanded: None,
            selected: None,
            list_edit: None,
            completing: Vec::new(),
            shown_progress: 0.0,
            confirm_delete: false,
            scroll_y: 0.0,
            scroll_target: 0.0,
            scroll_max: f32::INFINITY,
            scroll_at: None,
            list_bounds: None,
            hover: None,
            drag: None,
            dropped: false,
            toast: None,
            toast_gen: 0,
            dirty: false,
            save_gen: 0,
            undo: None,
            help: false,
            agent_panel: false,
            agent_lists: Vec::new(),
            agent_read_only: false,
            phone: None,
            phone_panel: false,
            firewall: false,
            window: None,
            visible: !start_hidden,
            focused: !start_hidden,
            hotkey_label,
            tray,
            _hotkeys: hotkeys,
        };
        app.shown_progress = app.target_progress();
        let boot = Cmd::batch([
            window::oldest().map(Message::WindowReady),
            operation::focus(Id::new(ADD_INPUT)),
            // Started in the tray (e.g. with Windows): give startup memory back once it settles.
            if start_hidden { after(Duration::from_secs(3), Message::TrimMemory) } else { Cmd::none() },
        ]);
        app.help = !app.doc.ui.seen_help;
        if app.doc.ui.phone {
            // Left on last time: serve again. A failure only leaves it off until asked for.
            app.phone = crate::web::start(crate::data_dir()).ok();
            app.tray.phone.set_checked(app.phone.is_some());
        }
        (app, boot)
    }

    fn save(&mut self) {
        self.dirty = false;
        if let Err(e) = self.store.save(&self.doc) {
            self.toast = Some(Toast { text: format!("Saving failed: {e}"), undo: false, error: true });
        }
        self.seen = self.store.signature();
    }

    /// Loads the tasks file again when another program (an AI agent) changed it, so the
    /// app shows the change and never saves over it. Returns whether it did.
    fn sync_external(&mut self) -> bool {
        let now = self.store.signature();
        if now == self.seen {
            return false;
        }
        // A file caught mid-write or unreadable is left for the next look.
        let Ok(mut doc) = self.store.peek() else { return false };
        self.seen = now;
        // Which list is on screen, and the app's own settings, stay as they are here.
        let ui = self.doc.ui.clone();
        doc.ui = ui;
        doc.normalize();
        self.doc = doc;
        let exists = |id: u64| self.doc.tasks.iter().any(|t| t.id == id);
        self.completing.retain(|(id, _)| exists(*id));
        self.selected = self.selected.filter(|id| exists(*id));
        self.drag = None;
        self.hover = None;
        match self.expanded.as_ref().map(|e| (e.id, e.notes_open)) {
            // Text being typed right now wins over what was on disk for that task.
            Some((id, _)) if exists(id) && self.dirty => {
                if let (Some(e), Some(t)) = (self.expanded.as_ref(), self.doc.tasks.iter_mut().find(|t| t.id == id)) {
                    t.title = e.title.clone();
                    t.details = editor_text(&e.details);
                    t.notes = editor_text(&e.notes);
                }
            }
            Some((id, notes_open)) if exists(id) => {
                self.open_editor(id);
                if let Some(e) = self.expanded.as_mut() {
                    e.notes_open |= notes_open;
                }
            }
            Some(_) => self.expanded = None,
            None => {}
        }
        true
    }

    fn target_progress(&self) -> f32 {
        let list = &self.doc.ui.current;
        let all: Vec<&Task> = self.doc.tasks.iter().filter(|t| &t.list == list).collect();
        if all.is_empty() {
            return 0.0;
        }
        let done = all
            .iter()
            .filter(|t| t.done || self.completing.iter().any(|(id, _)| *id == t.id))
            .count();
        done as f32 / all.len() as f32
    }

    fn animating(&self) -> bool {
        !self.completing.is_empty()
            || self.flash.is_some()
            || (self.shown_progress - self.target_progress()).abs() > 0.002
    }

    /// Task ids in on-screen order, for keyboard selection.
    fn visible_ids(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = self.doc.open_tasks().iter().map(|t| t.id).collect();
        if self.doc.ui.show_done {
            ids.extend(self.doc.done_tasks().iter().map(|t| t.id));
        }
        ids
    }

    /// Starts or stops the phone server and remembers the choice.
    fn set_phone(&mut self, on: bool) -> Cmd<Message> {
        // Stops the running server, if any, and frees its port.
        self.phone = None;
        let mut failed = None;
        if on {
            match crate::web::start(crate::data_dir()) {
                Ok(phone) => self.phone = Some(phone),
                Err(e) => failed = Some(e),
            }
        }
        self.doc.ui.phone = self.phone.is_some();
        self.tray.phone.set_checked(self.doc.ui.phone);
        self.save();
        self.check_firewall();
        if let Some(e) = failed {
            self.toast = Some(Toast { text: e, undo: false, error: true });
            return Cmd::none();
        }
        match &self.phone {
            // Turned on, but Windows would turn phones away: ask for the permission now.
            Some(phone) if !self.firewall => ask_firewall(Some(phone.port())),
            _ => Cmd::none(),
        }
    }

    fn open_agent_panel(&mut self) {
        // Lists deleted since the last time are no longer a choice.
        self.agent_lists.retain(|id| self.doc.lists.iter().any(|l| l.id == *id));
        self.agent_panel = true;
        self.phone_panel = false;
        self.help = false;
    }

    fn check_firewall(&mut self) {
        self.firewall = match &self.phone {
            Some(phone) => crate::win::firewall_allows(phone.port()),
            None => crate::win::firewall_rule_exists(),
        };
    }

    fn show_toast(&mut self, text: impl Into<String>, undo: bool) -> Cmd<Message> {
        self.toast = Some(Toast { text: text.into(), undo, error: false });
        self.toast_gen += 1;
        let generation = self.toast_gen;
        after(TOAST_FOR, Message::ToastTimeout(generation))
    }

    /// Writes pending edits now (used before hiding, closing an editor or quitting).
    fn flush(&mut self) {
        if self.dirty {
            self.dirty = false;
            self.save();
        }
    }

    /// Marks the document changed and saves shortly after typing pauses.
    fn save_soon(&mut self) -> Cmd<Message> {
        self.dirty = true;
        self.save_gen += 1;
        after(SAVE_DELAY, Message::SaveDue(self.save_gen))
    }

    /// Finishes every completion animation at once, so no check-off is lost.
    fn finish_completing(&mut self) {
        if self.completing.is_empty() {
            return;
        }
        for (id, _) in std::mem::take(&mut self.completing) {
            self.doc.finish(id);
            if self.selected == Some(id) {
                self.selected = None;
            }
        }
        self.dirty = false;
        self.save();
    }

    /// True while a task is being dragged (not merely pressed).
    fn dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.active)
    }

    /// The release that ends a drag also looks like a click to the row under it; this
    /// reports (and forgets) that case so the click can be ignored.
    fn drag_click(&mut self) -> bool {
        self.dragging() || std::mem::take(&mut self.dropped)
    }

    /// -1..1 while a dragged task is held near the top / bottom edge of the list.
    fn drag_edge(&self) -> f32 {
        let (Some(d), Some(b)) = (self.drag.as_ref().filter(|d| d.active), self.list_bounds) else { return 0.0 };
        if !self.scroll_max.is_finite() {
            return 0.0;
        }
        let up = (b.y + EDGE_ZONE - d.at.y) / EDGE_ZONE;
        let down = (d.at.y - (b.y + b.height - EDGE_ZONE)) / EDGE_ZONE;
        if up > 0.0 { -up.min(1.0) } else if down > 0.0 { down.min(1.0) } else { 0.0 }
    }

    /// Moves a task to `to` among the open tasks and saves.
    fn move_task(&mut self, id: u64, to: usize) {
        if self.doc.move_open(id, to) {
            self.flash = Some((id, Instant::now()));
            self.save();
        }
    }

    fn show(&mut self) -> Cmd<Message> {
        self.visible = true;
        let Some(id) = self.window else { return Cmd::none() };
        Cmd::batch([
            window::set_mode(id, window::Mode::Windowed),
            window::minimize(id, false),
            window::gain_focus(id),
            if self.expanded.is_none() && self.list_edit.is_none() {
                operation::focus(Id::new(ADD_INPUT))
            } else {
                Cmd::none()
            },
        ])
    }

    fn hide(&mut self) -> Cmd<Message> {
        self.finish_completing();
        self.flush();
        self.visible = false;
        self.focused = false;
        let hide = self.window.map_or(Cmd::none(), |id| window::set_mode(id, window::Mode::Hidden));
        Cmd::batch([hide, after(TRIM_AFTER, Message::TrimMemory)])
    }

    fn open_editor(&mut self, id: u64) {
        if let Some(t) = self.doc.tasks.iter().find(|t| t.id == id) {
            self.expanded = Some(Expanded {
                id,
                title: t.title.clone(),
                details: text_editor::Content::with_text(&t.details),
                notes: text_editor::Content::with_text(&t.notes),
                notes_open: !t.notes.trim().is_empty(),
            });
            self.selected = Some(id);
        }
    }

    fn toggle(&mut self, id: u64) {
        if self.completing.iter().any(|(c, _)| *c == id) {
            return;
        }
        let top = self.doc.top_order();
        let Some(t) = self.doc.task_mut(id) else { return };
        if t.done {
            t.done = false;
            t.done_at = None;
            t.order = top;
            self.save();
        } else {
            self.completing.push((id, Instant::now()));
            if self.expanded.as_ref().is_some_and(|e| e.id == id) {
                self.expanded = None;
            }
        }
    }

    fn toggle_working(&mut self, id: u64) {
        let on = self.doc.tasks.iter().any(|t| t.id == id && !t.working && !t.done);
        self.doc.set_working(id, on);
        self.save();
    }

    fn delete(&mut self, id: u64) -> Cmd<Message> {
        let Some(i) = self.doc.tasks.iter().position(|t| t.id == id) else { return Cmd::none() };
        let ids = self.visible_ids();
        let pos = ids.iter().position(|x| *x == id);
        let task = self.doc.tasks.remove(i);
        self.completing.retain(|(c, _)| *c != id);
        if self.expanded.as_ref().is_some_and(|e| e.id == id) {
            self.expanded = None;
        }
        if self.selected == Some(id) {
            // Keep keyboard flow: select the neighbour.
            self.selected = pos.and_then(|p| ids.get(p + 1).or_else(|| p.checked_sub(1).and_then(|q| ids.get(q)))).copied();
        }
        self.undo = Some(Undo::Deleted(task));
        self.save();
        self.show_toast("Task deleted", true)
    }

    fn delete_list(&mut self) -> Cmd<Message> {
        let id = self.doc.ui.current.clone();
        self.finish_completing();
        let Some((list, pos, gone)) = self.doc.remove_list(&id) else { return Cmd::none() };
        self.expanded = None;
        self.selected = None;
        self.list_edit = None;
        let text = match gone.len() {
            0 => format!("List \u{201c}{}\u{201d} deleted", list.name),
            1 => format!("List \u{201c}{}\u{201d} and its 1 task deleted", list.name),
            n => format!("List \u{201c}{}\u{201d} and its {n} tasks deleted", list.name),
        };
        self.undo = Some(Undo::DeletedList(list, pos, gone));
        self.save();
        self.show_toast(text, true)
    }

    fn commit_list_edit(&mut self) {
        let Some(edit) = self.list_edit.take() else { return };
        let name = edit.name.trim().to_string();
        match edit.id {
            None if !name.is_empty() => {
                let id = self.doc.next_list_id();
                self.doc.lists.push(List { id: id.clone(), name });
                self.doc.ui.current = id;
            }
            None => {}
            Some(id) => {
                let has_tasks = self.doc.tasks.iter().any(|t| t.list == id);
                if !name.is_empty() {
                    if let Some(l) = self.doc.lists.iter_mut().find(|l| l.id == id) {
                        l.name = name;
                    }
                } else if !has_tasks && self.doc.lists.len() > 1 {
                    self.doc.lists.retain(|l| l.id != id);
                    self.doc.normalize();
                }
            }
        }
        self.save();
    }

    pub fn update(&mut self, message: Message) -> Cmd<Message> {
        // Before anything is changed or saved, pick up what an AI agent wrote meanwhile.
        if self.sync_external() {
            let note = self.show_toast("Your tasks were updated from outside the app", false);
            return Cmd::batch([note, self.handle(message)]);
        }
        self.handle(message)
    }

    fn handle(&mut self, message: Message) -> Cmd<Message> {
        #[cfg(feature = "devshot")]
        if let Some(path) = std::env::var_os("MYTASKS_DRAG_LOG") {
            use std::io::Write;
            if matches!(message, Message::Working(_) | Message::HoverRow(_) | Message::LeaveRow(_) | Message::PointerDown | Message::PointerUp | Message::PointerAt(_) | Message::Open(_)) {
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(f, "{message:?} hover={:?} drag={}", self.hover, self.drag.as_ref().map_or("none", |d| if d.active { "active" } else { "armed" }));
                }
            }
        }
        match message {
            Message::WindowReady(id) => {
                self.window = id;
                #[cfg(feature = "devshot")]
                if let (Some(id), Ok(_)) = (id, std::env::var("MYTASKS_SHOT")) {
                    if let Some(open) = std::env::var("MYTASKS_OPEN").ok().and_then(|v| v.parse().ok()) {
                        self.open_editor(open);
                    }
                    if let Ok(typed) = std::env::var("MYTASKS_ADD") {
                        self.add_text = typed;
                    }
                    if let Ok(picked) = std::env::var("MYTASKS_AGENT") {
                        self.open_agent_panel();
                        self.agent_lists = picked.split(',').filter(|id| !id.is_empty()).map(str::to_string).collect();
                    }
                    if std::env::var_os("MYTASKS_PHONE").is_some() {
                        let _ = self.set_phone(true);
                        // Pictures show the panel as it is once Windows has allowed phones.
                        self.firewall = true;
                        self.phone_panel = true;
                        self.help = false;
                    }
                    if std::env::var_os("MYTASKS_CONFIRM").is_some() {
                        self.confirm_delete = true;
                    }
                    if let Some(sel) = std::env::var("MYTASKS_SELECT").ok().and_then(|v| v.parse().ok()) {
                        self.selected = Some(sel);
                    }
                    return after(Duration::from_millis(1500), Message::Focus(true))
                        .then(move |_| window::screenshot(id))
                        .map(Message::DevShot);
                }
            }
            #[cfg(feature = "devshot")]
            Message::DevShot(s) => {
                if let Ok(path) = std::env::var("MYTASKS_SHOT") {
                    if let Ok(f) = std::fs::File::create(path) {
                        let mut e = png::Encoder::new(f, s.size.width, s.size.height);
                        e.set_color(png::ColorType::Rgba);
                        e.set_depth(png::BitDepth::Eight);
                        if let Ok(mut w) = e.write_header() {
                            let _ = w.write_image_data(&s.rgba);
                        }
                    }
                }
                return iced::exit();
            }
            Message::AddChanged(s) => self.add_text = s,
            Message::AddDetailsChanged(s) => self.add_details = s,
            Message::AddNext => {
                if !self.add_text.trim().is_empty() {
                    return operation::focus(Id::new(ADD_DETAILS));
                } else if let Some(id) = self.selected {
                    self.open_editor(id);
                }
            }
            Message::AddSubmit => {
                let title = self.add_text.trim().to_string();
                if title.is_empty() {
                    return operation::focus(Id::new(ADD_INPUT));
                }
                let task = Task {
                    id: self.doc.next_task_id(),
                    list: self.doc.ui.current.clone(),
                    order: self.doc.top_order(),
                    title,
                    details: self.add_details.trim().to_string(),
                    created: now(),
                    ..Task::default()
                };
                self.flash = Some((task.id, Instant::now()));
                self.doc.tasks.push(task);
                self.add_text.clear();
                self.add_details.clear();
                self.selected = None;
                self.save();
                return Cmd::batch([
                    operation::focus(Id::new(ADD_INPUT)),
                    operation::snap_to(Id::new(TASKS), scrollable::RelativeOffset::START),
                ]);
            }
            Message::ShowNotes => {
                if let Some(e) = self.expanded.as_mut() {
                    e.notes_open = true;
                }
            }
            Message::Toggle(id) => {
                if !self.drag_click() {
                    self.toggle(id);
                }
            }
            Message::Working(id) => {
                if !self.drag_click() {
                    self.toggle_working(id);
                }
            }
            Message::Open(id) => {
                if self.drag_click() {
                    return Cmd::none();
                }
                if self.expanded.as_ref().is_some_and(|e| e.id == id) {
                    self.expanded = None;
                } else {
                    self.open_editor(id);
                }
            }
            Message::Close => {
                self.expanded = None;
                self.flush();
            }
            Message::SaveDue(generation) => {
                if generation == self.save_gen {
                    self.flush();
                }
            }
            Message::EditTitle(s) => {
                if let Some(e) = self.expanded.as_mut() {
                    e.title = s.clone();
                    let id = e.id;
                    if let Some(t) = self.doc.task_mut(id) {
                        t.title = s;
                    }
                    return self.save_soon();
                }
            }
            Message::EditDetails(action) | Message::EditNotes(action) if self.expanded.is_none() => drop(action),
            Message::EditDetails(action) => {
                if let Some(e) = self.expanded.as_mut() {
                    let edit = action.is_edit();
                    e.details.perform(action);
                    if edit {
                        let (id, v) = (e.id, editor_text(&e.details));
                        if let Some(t) = self.doc.task_mut(id) {
                            t.details = v;
                        }
                        return self.save_soon();
                    }
                }
            }
            Message::EditNotes(action) => {
                if let Some(e) = self.expanded.as_mut() {
                    let edit = action.is_edit();
                    e.notes.perform(action);
                    if edit {
                        let (id, v) = (e.id, editor_text(&e.notes));
                        if let Some(t) = self.doc.task_mut(id) {
                            t.notes = v;
                        }
                        return self.save_soon();
                    }
                }
            }
            Message::Delete(id) => return self.delete(id),
            Message::Undo => {
                match self.undo.take() {
                    Some(Undo::Deleted(mut t)) => {
                        if self.doc.tasks.iter().any(|x| x.id == t.id) {
                            t.id = self.doc.next_task_id();
                        }
                        if !self.doc.lists.iter().any(|l| l.id == t.list) {
                            t.list = self.doc.ui.current.clone();
                        }
                        self.selected = Some(t.id);
                        self.doc.ui.current = t.list.clone();
                        self.doc.tasks.push(t);
                        self.doc.normalize();
                    }
                    Some(Undo::DeletedList(list, pos, tasks)) => {
                        self.doc.restore_list(list, pos, tasks);
                        self.selected = None;
                    }
                    // The task keeps its old `order`, so it returns to where it was.
                    Some(Undo::Completed(id)) => {
                        if let Some(t) = self.doc.task_mut(id) {
                            t.done = false;
                            t.done_at = None;
                        }
                    }
                    None => return Cmd::none(),
                }
                self.toast = None;
                self.save();
            }
            Message::SelectList(id) => {
                self.doc.ui.current = id;
                self.expanded = None;
                self.selected = None;
                self.save();
                return operation::focus(Id::new(ADD_INPUT));
            }
            Message::AskDeleteList => self.confirm_delete = self.doc.lists.len() > 1,
            Message::CancelDeleteList => self.confirm_delete = false,
            Message::DeleteList => {
                if std::mem::take(&mut self.confirm_delete) {
                    return self.delete_list();
                }
            }
            Message::StartListEdit(id) => {
                let name = id
                    .as_ref()
                    .and_then(|id| self.doc.lists.iter().find(|l| &l.id == id))
                    .map(|l| l.name.clone())
                    .unwrap_or_default();
                self.list_edit = Some(ListEdit { id, name });
                return Cmd::batch([operation::focus(Id::new(LIST_INPUT)), operation::select_all(Id::new(LIST_INPUT))]);
            }
            Message::ListEditChanged(s) => {
                if let Some(e) = self.list_edit.as_mut() {
                    e.name = s;
                }
            }
            Message::CommitListEdit => {
                self.commit_list_edit();
                return operation::focus(Id::new(ADD_INPUT));
            }
            Message::ToggleShowDone => {
                self.doc.ui.show_done = !self.doc.ui.show_done;
                self.save();
            }
            Message::Key(key, mods, captured) => return self.on_key(key, mods, captured),
            Message::Focus(f) => {
                self.focused = f;
                if !f {
                    self.drag = None;
                }
            }
            Message::HoverRow(i) => self.hover = Some(i),
            Message::LeaveRow(i) => {
                // While dragging, the last row stays the target across the gaps between rows.
                if self.hover == Some(i) && !self.dragging() {
                    self.hover = None;
                }
            }
            Message::PointerDown => {
                self.dropped = false;
                self.drag = None;
                if self.help || self.confirm_delete {
                    return Cmd::none();
                }
                let id = self.hover.and_then(|i| self.doc.open_tasks().get(i).map(|t| t.id));
                if let Some(id) = id.filter(|id| !self.completing.iter().any(|(c, _)| c == id)) {
                    self.drag = Some(DragState { id, origin: None, at: iced::Point::ORIGIN, active: false });
                }
            }
            Message::PointerAt(p) => {
                if let Some(d) = self.drag.as_mut() {
                    let origin = *d.origin.get_or_insert(p);
                    d.at = p;
                    if !d.active && origin.distance(p) > DRAG_SLOP {
                        d.active = true;
                    }
                }
            }
            Message::PointerUp => {
                if let Some(d) = self.drag.take().filter(|d| d.active) {
                    self.dropped = true;
                    if let Some(to) = self.hover.filter(|i| *i < self.doc.open_tasks().len()) {
                        self.move_task(d.id, to);
                    }
                }
            }
            Message::Wheel(delta) => {
                let dy = match delta {
                    iced::mouse::ScrollDelta::Lines { y, .. } => -y * SCROLL_STEP,
                    iced::mouse::ScrollDelta::Pixels { y, .. } => -y,
                };
                self.scroll_target = (self.scroll_target + dy).clamp(0.0, self.scroll_max);
                if self.scroll_at.is_none() && (self.scroll_target - self.scroll_y).abs() > 0.5 {
                    self.scroll_at = Some(Instant::now());
                }
            }
            Message::ScrollFrame => {
                let edge = self.drag_edge();
                let now = Instant::now();
                let Some(last) = self.scroll_at.or((edge != 0.0).then_some(now)) else { return Cmd::none() };
                let dt = now.duration_since(last).as_secs_f32().min(0.05);
                if edge != 0.0 {
                    self.scroll_target = (self.scroll_target + edge * EDGE_SPEED * dt).clamp(0.0, self.scroll_max);
                }
                let gap = self.scroll_target - self.scroll_y;
                if gap.abs() < 0.5 && edge == 0.0 {
                    self.scroll_y = self.scroll_target;
                    self.scroll_at = None;
                } else {
                    self.scroll_y += gap * (1.0 - (-dt * SCROLL_SPEED).exp());
                    self.scroll_at = Some(now);
                }
                return operation::scroll_to(Id::new(TASKS), scrollable::AbsoluteOffset { x: 0.0, y: self.scroll_y });
            }
            Message::Scrolled(viewport) => {
                self.scroll_max = (viewport.content_bounds().height - viewport.bounds().height).max(0.0);
                self.list_bounds = Some(viewport.bounds());
                #[cfg(feature = "devshot")]
                if let Some(path) = std::env::var_os("MYTASKS_SCROLL_LOG") {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                        let _ = writeln!(f, "{:.1}", viewport.absolute_offset().y);
                    }
                }
                if self.scroll_at.is_none() {
                    // At rest: follow whatever moved the list (scrollbar drag, resize, new task).
                    self.scroll_y = viewport.absolute_offset().y;
                    self.scroll_target = self.scroll_y;
                } else {
                    self.scroll_target = self.scroll_target.min(self.scroll_max);
                    self.scroll_y = self.scroll_y.min(self.scroll_max);
                }
            }
            Message::Frame => {
                let now = Instant::now();
                let mut done_now = None;
                if self.flash.is_some_and(|(_, at)| at.elapsed() >= FLASH) {
                    self.flash = None;
                }
                let finished: Vec<u64> = self
                    .completing
                    .iter()
                    .filter(|(_, at)| now.duration_since(*at) >= COMPLETE)
                    .map(|(id, _)| *id)
                    .collect();
                if !finished.is_empty() {
                    self.completing.retain(|(id, _)| !finished.contains(id));
                    done_now = finished.last().copied();
                    for id in finished {
                        self.doc.finish(id);
                        if self.selected == Some(id) {
                            self.selected = None;
                        }
                    }
                    self.save();
                }
                let target = self.target_progress();
                self.shown_progress += (target - self.shown_progress) * 0.16;
                if (target - self.shown_progress).abs() <= 0.002 {
                    self.shown_progress = target;
                }
                if let Some(id) = done_now {
                    self.undo = Some(Undo::Completed(id));
                    return self.show_toast("Task marked as done", true);
                }
            }
            Message::Hotkey => {
                return if self.visible && self.focused { self.hide() } else { self.show() };
            }
            Message::TrayClick => {
                // A minimized window still counts as "visible", so the tray always brings it up.
                return self.show();
            }
            Message::Menu(id) => match id.as_str() {
                MENU_OPEN => return self.show(),
                MENU_AUTOSTART => {
                    let item = &self.tray.autostart;
                    let want = item.is_checked();
                    if !win::set_autostart(want) {
                        item.set_checked(!want);
                    }
                }
                MENU_LITE => {
                    self.doc.ui.lite = self.tray.lite.is_checked();
                    self.save();
                    return self.show_toast("Takes effect the next time the app starts", false);
                }
                MENU_PHONE => {
                    let on = self.tray.phone.is_checked();
                    let done = self.set_phone(on);
                    if !on {
                        return Cmd::batch([done, self.show_toast("Phone access is off", false)]);
                    }
                    // Turned on: show the code to scan.
                    self.phone_panel = self.phone.is_some();
                    self.help = false;
                    return Cmd::batch([done, self.show()]);
                }
                MENU_AGENT => {
                    self.open_agent_panel();
                    return self.show();
                }
                MENU_QUIT => {
                    self.finish_completing();
                    self.dirty = false;
                    self.save();
                    return iced::exit();
                }
                _ => {}
            },
            Message::CloseRequested | Message::Hide => return self.hide(),
            Message::Drag => return self.window.map_or(Cmd::none(), window::drag),
            Message::Minimize => return self.window.map_or(Cmd::none(), |id| window::minimize(id, true)),
            Message::ResizeDir(d) => return self.window.map_or(Cmd::none(), |id| window::drag_resize(id, d)),
            Message::Maximize => return self.window.map_or(Cmd::none(), window::toggle_maximize),
            Message::ToggleHelp => {
                self.help = !self.help;
                if !self.doc.ui.seen_help {
                    self.doc.ui.seen_help = true;
                    self.save();
                }
                if !self.help {
                    return operation::focus(Id::new(ADD_INPUT));
                }
            }
            Message::AgentPanel => {
                if self.agent_panel {
                    self.agent_panel = false;
                    return operation::focus(Id::new(ADD_INPUT));
                }
                self.open_agent_panel();
            }
            Message::AgentAll => self.agent_lists.clear(),
            Message::AgentList(id) => match self.agent_lists.iter().position(|l| *l == id) {
                Some(at) => {
                    self.agent_lists.remove(at);
                }
                None => self.agent_lists.push(id),
            },
            Message::AgentReadOnly(on) => self.agent_read_only = on,
            Message::AgentCopy => {
                // In the order the lists have in the app, whatever order they were ticked in.
                let names: Vec<String> = self.doc.lists.iter().filter(|l| self.agent_lists.contains(&l.id)).map(|l| l.name.clone()).collect();
                let text = crate::mcp::setup_guide(&names, self.agent_read_only);
                self.agent_panel = false;
                let what = match names.as_slice() {
                    [] => "all lists".to_string(),
                    [name] => format!("\"{name}\" only"),
                    names => format!("{} lists", names.len()),
                };
                return Cmd::batch([iced::clipboard::write(text), self.show_toast(format!("Copied the setup for {what}. Paste it to your AI agent"), false)]);
            }
            Message::PhoneAllow => {
                if let Some(phone) = &self.phone {
                    return ask_firewall(Some(phone.port()));
                }
            }
            Message::PhoneForget => return ask_firewall(None),
            Message::PhoneNewCode => {
                crate::web::code(&crate::data_dir(), true);
                let done = self.set_phone(true);
                return Cmd::batch([done, self.show_toast("New code made. Devices with the old code are locked out", false)]);
            }
            Message::PhoneFirewall => {
                self.check_firewall();
                if self.phone.is_some() && !self.firewall {
                    self.toast = Some(Toast { text: "Windows is still blocking phones. Choose Allow in Windows, then Yes.".into(), undo: false, error: true });
                }
            }
            Message::PhonePanel => {
                self.phone_panel = !self.phone_panel;
                if self.phone_panel {
                    self.check_firewall();
                }
                if !self.phone_panel {
                    return operation::focus(Id::new(ADD_INPUT));
                }
            }
            Message::PhoneSet(on) => return self.set_phone(on),
            Message::PhoneCopy => {
                if let Some(phone) = &self.phone {
                    let link = phone.url();
                    return Cmd::batch([iced::clipboard::write(link), self.show_toast("Copied the address", false)]);
                }
            }
            // Handled in `update`, before every message.
            Message::Noop | Message::FileChanged => {}
            Message::TrimMemory => {
                if !self.visible {
                    win::trim_memory();
                }
            }
            Message::ToastTimeout(generation) => {
                if generation == self.toast_gen && !self.toast.as_ref().is_some_and(|t| t.error) {
                    self.toast = None;
                }
            }
        }
        Cmd::none()
    }

    fn on_key(&mut self, key: Key, mods: keyboard::Modifiers, captured: bool) -> Cmd<Message> {
        let ctrl = mods.control();
        match key.as_ref() {
            Key::Named(Named::Escape) => {
                if self.drag.take().is_some_and(|d| d.active) {
                    self.dropped = true;
                    return Cmd::none();
                }
                if self.confirm_delete {
                    self.confirm_delete = false;
                    return Cmd::none();
                }
                if self.help {
                    return self.update(Message::ToggleHelp);
                }
                if self.phone_panel {
                    return self.update(Message::PhonePanel);
                }
                if self.agent_panel {
                    return self.update(Message::AgentPanel);
                }
                if self.list_edit.take().is_some() {
                    return operation::focus(Id::new(ADD_INPUT));
                }
                if self.expanded.take().is_some() {
                    return operation::focus(Id::new(ADD_INPUT));
                }
                if !self.add_text.is_empty() || !self.add_details.is_empty() {
                    self.add_text.clear();
                    self.add_details.clear();
                    return Cmd::none();
                }
                if self.selected.take().is_some() {
                    return Cmd::none();
                }
                return self.hide();
            }
            _ if self.confirm_delete || self.expanded.is_some() || self.list_edit.is_some() => return Cmd::none(),
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("z") => return self.update(Message::Undo),
            Key::Character(c) if ctrl && (c.eq_ignore_ascii_case("n") || c.eq_ignore_ascii_case("l")) => {
                self.selected = None;
                return operation::focus(Id::new(ADD_INPUT));
            }
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("d") => {
                if let Some(id) = self.selected {
                    self.toggle(id);
                }
            }
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("w") => {
                if let Some(id) = self.selected {
                    self.toggle_working(id);
                }
            }
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("e") => {
                if let Some(id) = self.selected {
                    self.open_editor(id);
                }
            }
            Key::Named(Named::Space) if !captured => {
                if let Some(id) = self.selected {
                    self.toggle(id);
                }
            }
            Key::Named(Named::Delete) if !captured || (self.add_text.is_empty() && self.add_details.is_empty()) => {
                if let Some(id) = self.selected {
                    return self.delete(id);
                }
            }
            Key::Named(Named::ArrowDown | Named::ArrowUp) => {
                let ids = self.visible_ids();
                if ids.is_empty() {
                    return Cmd::none();
                }
                let down = matches!(key.as_ref(), Key::Named(Named::ArrowDown));
                let pos = self.selected.and_then(|s| ids.iter().position(|x| *x == s));
                if mods.alt() {
                    // Alt+arrows carry the selected task along instead of moving the selection.
                    let open = self.doc.open_tasks().len();
                    if let (Some(id), Some(p)) = (self.selected, pos.filter(|p| *p < open)) {
                        self.move_task(id, if down { p + 1 } else { p.saturating_sub(1) });
                    }
                    return Cmd::none();
                }
                self.selected = match (pos, down) {
                    (None, true) => ids.first().copied(),
                    (None, false) => None,
                    (Some(p), true) => ids.get(p + 1).copied().or(Some(ids[p])),
                    (Some(0), false) => None,
                    (Some(p), false) => ids.get(p - 1).copied(),
                };
            }
            _ => {}
        }
        Cmd::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            event::listen_raw(platform::on_event),
            window::close_requests().map(|_| Message::CloseRequested),
            Subscription::run(platform::events),
        ];
        if self.animating() {
            subs.push(window::frames().map(|_| Message::Frame));
        }
        if self.scroll_at.is_some() || self.drag_edge() != 0.0 {
            subs.push(window::frames().map(|_| Message::ScrollFrame));
        }
        if self.drag.is_some() {
            subs.push(event::listen_with(platform::on_pointer_move));
        }
        Subscription::batch(subs)
    }
}
