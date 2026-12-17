//! Task data model and persistence: tasks.json in the app data folder,
//! written atomically (temp file + rename), with a once-per-launch backup.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub id: u64,
    pub list: String,
    pub order: i64,
    pub done: bool,
    pub title: String,
    pub details: String,
    pub notes: String,
    pub created: i64,
    pub done_at: Option<i64>,
    /// "I'm working on this right now". Any number of open tasks can carry it.
    pub working: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Ui {
    pub current: String,
    #[serde(rename = "showDone")]
    pub show_done: bool,
    /// The "how it works" panel opens by itself until it has been seen once.
    #[serde(rename = "seenHelp", default)]
    pub seen_help: bool,
    /// Low-memory mode: draw on the CPU and skip glows (slower, about 100 MB less RAM).
    #[serde(rename = "lightMode", default)]
    pub lite: bool,
    /// Phone access: the app serves a page on the home network (off until turned on).
    #[serde(rename = "phoneAccess", default)]
    pub phone: bool,
}

impl Default for Ui {
    fn default() -> Self {
        Self { current: String::new(), show_done: true, seen_help: false, lite: false, phone: false }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Doc {
    pub lists: Vec<List>,
    pub tasks: Vec<Task>,
    pub ui: Ui,
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

impl Doc {
    /// Repairs references so the UI never sees a task without a list.
    pub fn normalize(&mut self) {
        if self.lists.is_empty() {
            self.lists.push(List { id: "l1".into(), name: "My tasks".into() });
        }
        let first = self.lists[0].id.clone();
        for t in &mut self.tasks {
            if !self.lists.iter().any(|l| l.id == t.list) {
                t.list = first.clone();
            }
        }
        if !self.lists.iter().any(|l| l.id == self.ui.current) {
            self.ui.current = first;
        }
    }

    /// Removes a list and its tasks, returning them (with the list's position) so the
    /// removal can be undone. The last remaining list is never removed.
    pub fn remove_list(&mut self, id: &str) -> Option<(List, usize, Vec<Task>)> {
        let pos = self.lists.iter().position(|l| l.id == id)?;
        if self.lists.len() < 2 {
            return None;
        }
        let list = self.lists.remove(pos);
        let (gone, kept): (Vec<Task>, Vec<Task>) = std::mem::take(&mut self.tasks).into_iter().partition(|t| t.list == id);
        self.tasks = kept;
        self.ui.current = self.lists[pos.min(self.lists.len() - 1)].id.clone();
        Some((list, pos, gone))
    }

    /// Puts back what `remove_list` returned and shows that list. Ids that were reused in
    /// the meantime are replaced, so nothing existing is overwritten.
    pub fn restore_list(&mut self, mut list: List, pos: usize, tasks: Vec<Task>) {
        let old_id = list.id.clone();
        if self.lists.iter().any(|l| l.id == list.id) {
            list.id = self.next_list_id();
        }
        for mut t in tasks {
            if self.tasks.iter().any(|x| x.id == t.id) {
                t.id = self.next_task_id();
            }
            if t.list == old_id {
                t.list = list.id.clone();
            }
            self.tasks.push(t);
        }
        self.ui.current = list.id.clone();
        self.lists.insert(pos.min(self.lists.len()), list);
    }

    pub fn next_task_id(&self) -> u64 {
        self.tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1
    }

    pub fn next_list_id(&self) -> String {
        let n = self
            .lists
            .iter()
            .filter_map(|l| l.id.strip_prefix('l')?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        format!("l{}", n + 1)
    }

    pub fn task_mut(&mut self, id: u64) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }

    /// Open tasks of the current list, in manual order.
    pub fn open_tasks(&self) -> Vec<&Task> {
        let mut v: Vec<&Task> =
            self.tasks.iter().filter(|t| t.list == self.ui.current && !t.done).collect();
        v.sort_by_key(|t| (t.order, t.id));
        v
    }

    /// Finished tasks of the current list, most recent first.
    pub fn done_tasks(&self) -> Vec<&Task> {
        let mut v: Vec<&Task> =
            self.tasks.iter().filter(|t| t.list == self.ui.current && t.done).collect();
        v.sort_by_key(|t| std::cmp::Reverse((t.done_at.unwrap_or(0), t.id)));
        v
    }

    /// Sets or clears the "working on it right now" mark of one task. Other tasks keep
    /// theirs; a finished task cannot carry it.
    pub fn set_working(&mut self, id: u64, on: bool) {
        if let Some(t) = self.task_mut(id) {
            t.working = on && !t.done;
        }
    }

    /// Marks a task done; a finished task is no longer being worked on.
    pub fn finish(&mut self, id: u64) {
        if let Some(t) = self.task_mut(id) {
            t.done = true;
            t.done_at = Some(now());
            t.working = false;
        }
    }

    /// Moves an open task of the current list so it ends up at position `to` among the
    /// open tasks (0 is the top). Returns whether anything changed.
    pub fn move_open(&mut self, id: u64, to: usize) -> bool {
        let mut ids: Vec<u64> = self.open_tasks().iter().map(|t| t.id).collect();
        let Some(from) = ids.iter().position(|x| *x == id) else { return false };
        let to = to.min(ids.len() - 1);
        if from == to {
            return false;
        }
        let moved = ids.remove(from);
        ids.insert(to, moved);
        for (i, id) in ids.into_iter().enumerate() {
            if let Some(t) = self.task_mut(id) {
                t.order = i as i64;
            }
        }
        true
    }

    /// Order value that puts a task above (`top`) or below every open task of `list`.
    pub fn edge_order(&self, list: &str, top: bool) -> i64 {
        let orders = self.tasks.iter().filter(|t| t.list == list && !t.done).map(|t| t.order);
        if top { orders.min().map_or(0, |o| o - 1) } else { orders.max().map_or(0, |o| o + 1) }
    }

    /// Order value that puts a task at the top of the current open list.
    pub fn top_order(&self) -> i64 {
        self.open_tasks().first().map_or(0, |t| t.order - 1)
    }
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { path: dir.join("tasks.json") }
    }

    /// Loads the document. A missing file starts empty. A file that fails to parse is
    /// copied to tasks.json.bad and the app starts empty. A file that exists but can't be
    /// read is an error, so the caller never overwrites data it could not see.
    pub fn load(&self) -> io::Result<Doc> {
        let mut doc = match std::fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice::<Doc>(&bytes) {
                Ok(doc) => {
                    if !doc.tasks.is_empty() {
                        let _ = std::fs::copy(&self.path, self.path.with_extension("json.bak"));
                    }
                    doc
                }
                Err(_) => {
                    let _ = std::fs::copy(&self.path, self.path.with_extension("json.bad"));
                    Doc::default()
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Doc::default(),
            Err(e) => return Err(e),
        };
        doc.normalize();
        Ok(doc)
    }

    /// Reads the document without touching anything on disk (no backup, no repair copy).
    /// Used by the read-only agent connection.
    pub fn peek(&self) -> io::Result<Doc> {
        let mut doc = match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice::<Doc>(&bytes).map_err(io::Error::other)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Doc::default(),
            Err(e) => return Err(e),
        };
        doc.normalize();
        Ok(doc)
    }

    /// Reads only the low-memory flag, without the side effects of `load`.
    /// Needed before the window exists, to pick the renderer.
    pub fn lite_mode(&self) -> bool {
        std::fs::read(&self.path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Doc>(&b).ok())
            .is_some_and(|d| d.ui.lite)
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Identifies the file's current contents cheaply (time written and size), so a change
    /// made by another program, such as an AI agent, can be noticed.
    pub fn signature(&self) -> Option<(SystemTime, u64)> {
        let meta = std::fs::metadata(&self.path).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }

    /// Copies the file aside once, before an agent's first change, so that change can be
    /// taken back by hand.
    pub fn backup_for_agent(&self) {
        if self.path.exists() {
            let _ = std::fs::copy(&self.path, self.path.with_extension("json.before-agent.bak"));
        }
    }

    pub fn save(&self, doc: &Doc) -> io::Result<()> {
        let json = serde_json::to_string_pretty(doc).map_err(io::Error::other)?;
        // The app and an agent connection may save at the same moment: one temp file each.
        let tmp = self.path.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: u64, list: &str, order: i64, done_at: Option<i64>) -> Task {
        Task { id, list: list.into(), order, done: done_at.is_some(), done_at, ..Task::default() }
    }

    fn doc() -> Doc {
        let mut d = Doc {
            lists: vec![List { id: "l1".into(), name: "a".into() }, List { id: "l2".into(), name: "b".into() }],
            tasks: vec![task(1, "l1", 5, None), task(2, "l1", 1, None), task(3, "l1", 0, Some(10)), task(4, "l1", 0, Some(20)), task(5, "l2", 0, None)],
            ui: Ui::default(),
        };
        d.normalize();
        d
    }

    #[test]
    fn normalize_repairs_missing_list_and_current() {
        let mut d = Doc { tasks: vec![task(1, "gone", 0, None)], ..Doc::default() };
        d.normalize();
        assert_eq!(d.lists.len(), 1);
        assert_eq!(d.tasks[0].list, d.lists[0].id);
        assert_eq!(d.ui.current, d.lists[0].id);
    }

    #[test]
    fn open_tasks_follow_manual_order_and_done_sink_newest_first() {
        let d = doc();
        assert_eq!(d.open_tasks().iter().map(|t| t.id).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(d.done_tasks().iter().map(|t| t.id).collect::<Vec<_>>(), [4, 3]);
    }

    #[test]
    fn new_task_goes_on_top_and_gets_a_fresh_id() {
        let d = doc();
        assert_eq!(d.next_task_id(), 6);
        assert!(d.top_order() < d.open_tasks()[0].order);
        assert_eq!(d.next_list_id(), "l3");
    }

    #[test]
    fn save_then_load_round_trips_and_missing_file_is_empty() {
        let dir = std::env::temp_dir().join(format!("mytasks-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::new(dir.clone());
        assert!(store.load().unwrap().tasks.is_empty());
        let mut d = doc();
        d.tasks[0].title = "שלום 24".into();
        store.save(&d).unwrap();
        let back = store.load().unwrap();
        assert_eq!(back.tasks.len(), 5);
        assert_eq!(back.tasks[0].title, "שלום 24");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_file_is_kept_aside_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("mytasks-test-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tasks.json"), "{ not json").unwrap();
        let store = Store::new(dir.clone());
        assert!(store.load().unwrap().tasks.is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("tasks.json.bad")).unwrap(), "{ not json");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn moving_a_task_reorders_only_the_open_tasks_of_the_list() {
        let mut d = doc();
        d.tasks.push(task(6, "l1", 9, None));
        let open = |d: &Doc| d.open_tasks().iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(open(&d), [2, 1, 6]);
        assert!(d.move_open(6, 0));
        assert_eq!(open(&d), [6, 2, 1]);
        assert!(d.move_open(6, 1));
        assert_eq!(open(&d), [2, 6, 1]);
        assert!(d.move_open(2, 99));
        assert_eq!(open(&d), [6, 1, 2]);
        assert!(!d.move_open(6, 0));
        assert!(!d.move_open(3, 0), "done tasks are not reordered");
        assert!(!d.move_open(5, 0), "tasks of other lists are not touched");
        assert_eq!(d.done_tasks().iter().map(|t| t.id).collect::<Vec<_>>(), [4, 3]);
        assert!(d.top_order() < d.open_tasks()[0].order);
    }

    #[test]
    fn several_tasks_can_be_worked_on_and_finishing_one_clears_its_mark() {
        let mut d = doc();
        let marked = |d: &Doc| d.tasks.iter().filter(|t| t.working).map(|t| t.id).collect::<Vec<_>>();
        d.set_working(1, true);
        d.set_working(2, true);
        assert_eq!(marked(&d), [1, 2]);
        d.set_working(3, true);
        assert_eq!(marked(&d), [1, 2], "a done task cannot be marked");
        d.set_working(1, false);
        assert_eq!(marked(&d), [2], "clearing one mark leaves the others");
        d.set_working(5, true);
        d.finish(5);
        assert_eq!(marked(&d), [2]);
        assert!(d.tasks.iter().find(|t| t.id == 5).unwrap().done);
        let old: Task = serde_json::from_str(r#"{"id":1,"title":"x"}"#).unwrap();
        assert!(!old.working, "files written by older versions still load");
    }

    fn two_lists() -> Doc {
        let task = |id, list: &str| Task { id, list: list.into(), title: format!("t{id}"), ..Task::default() };
        let mut d = Doc {
            lists: vec![List { id: "l1".into(), name: "Work".into() }, List { id: "l2".into(), name: "Home".into() }],
            tasks: vec![task(1, "l1"), task(2, "l2"), task(3, "l2"), task(4, "l1")],
            ..Doc::default()
        };
        d.ui.current = "l2".into();
        d
    }

    #[test]
    fn removing_a_list_takes_its_tasks_and_undo_brings_everything_back() {
        let mut d = two_lists();
        let (list, pos, gone) = d.remove_list("l2").expect("removed");
        assert_eq!(d.lists.len(), 1);
        assert_eq!(d.ui.current, "l1");
        assert_eq!(d.tasks.iter().map(|t| t.id).collect::<Vec<_>>(), [1, 4]);
        assert_eq!(gone.iter().map(|t| t.id).collect::<Vec<_>>(), [2, 3]);

        d.restore_list(list, pos, gone);
        assert_eq!(d.lists.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Work", "Home"]);
        assert_eq!(d.ui.current, "l2");
        assert_eq!(d.tasks.iter().filter(|t| t.list == "l2").count(), 2);
        assert_eq!(d.tasks.len(), 4);
    }

    #[test]
    fn the_last_list_cannot_be_removed() {
        let mut d = two_lists();
        assert!(d.remove_list("l1").is_some());
        assert!(d.remove_list("l2").is_none());
        assert_eq!(d.lists.len(), 1);
    }

    #[test]
    fn restoring_never_overwrites_ids_reused_in_the_meantime() {
        let mut d = two_lists();
        let (list, pos, gone) = d.remove_list("l2").expect("removed");
        d.lists.push(List { id: "l2".into(), name: "New".into() });
        d.tasks.push(Task { id: 2, list: "l2".into(), title: "new".into(), ..Task::default() });
        d.restore_list(list, pos, gone);
        let mut ids: Vec<u64> = d.tasks.iter().map(|t| t.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 5);
        assert_eq!(d.lists.len(), 3);
        assert_eq!(d.tasks.iter().filter(|t| t.title == "new" && t.list == "l2").count(), 1);
        let home = d.lists.iter().find(|l| l.name == "Home").expect("restored");
        assert_eq!(d.tasks.iter().filter(|t| t.list == home.id).count(), 2);
    }
}
