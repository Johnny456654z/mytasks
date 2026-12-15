//! Connection for AI agents: `MyTasks.exe --mcp` speaks the Model Context Protocol over
//! stdin / stdout (one JSON-RPC message per line). An agent can read the lists and change
//! them; with `--read-only` it can only read. tasks.json is read fresh for every call, and
//! the running app notices what was changed.

use crate::store::{Doc, List, Store, Task, now};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "MyTasks is the user's personal to-do app. Use get_tasks to read their lists \
(open tasks come in the user's own priority order, top first), get_current_task for the tasks they marked \
as being worked on right now (there can be several), and search_tasks to find tasks by text. Every task has a \"number\": its \
place in the user's order, so the top open task is 1, the next is 2, and so on; finished tasks come after the \
open ones. Show tasks to the user with these numbers (#1, #2, #3) and pass them to the other tools. Numbers \
shift when tasks are added, finished, moved or deleted; every change returns the current numbers. You can \
also add, edit, complete, reorder and delete tasks: change only what the user asked for, and confirm with \
them before deleting.";

const READ_ONLY_NOTE: &str = " This connection is read-only: the tools that change tasks are not available.";

pub struct Server {
    store: Store,
    read_only: bool,
    /// Whether the file was already copied aside before this connection's first change.
    backed_up: Cell<bool>,
    /// Number -> task id, as this agent last saw it. A number it sends back is looked up here,
    /// so it still means the same task when the user reordered the list in the meantime.
    shown: RefCell<HashMap<u64, u64>>,
    /// Names of the only lists this connection may see and change (`--list`). Empty: all of them.
    lists: Vec<String>,
}

impl Server {
    pub fn new(store: Store, read_only: bool, lists: Vec<String>) -> Self {
        Self { store, read_only, backed_up: Cell::new(false), shown: RefCell::default(), lists }
    }

    /// The part of the document this connection may see: everything, or only its lists with
    /// their tasks. Every tool works on this view, so the other lists do not exist for the agent.
    fn view(&self, full: &Doc) -> Result<Doc, String> {
        if self.lists.is_empty() {
            return Ok(full.clone());
        }
        for name in &self.lists {
            if !full.lists.iter().any(|l| l.name.to_lowercase() == name.to_lowercase()) {
                return Err(format!("This connection is limited to the list \"{name}\", which does not exist (was it renamed or deleted?). Ask the user to copy the AI agent setup from MyTasks again."));
            }
        }
        let allowed = |list: &List| self.lists.iter().any(|n| n.to_lowercase() == list.name.to_lowercase());
        let lists: Vec<List> = full.lists.iter().filter(|l| allowed(l)).cloned().collect();
        let tasks = full.tasks.iter().filter(|t| lists.iter().any(|l| l.id == t.list)).cloned().collect();
        let mut ui = full.ui.clone();
        if !lists.iter().any(|l| l.id == ui.current) {
            ui.current = lists[0].id.clone();
        }
        Ok(Doc { lists, tasks, ui })
    }

    /// Puts a changed view back into the whole document, which is what gets saved.
    /// Tasks of the other lists, the lists themselves and the app's settings stay as they were.
    fn merge(&self, full: Doc, view: &mut Doc) -> Doc {
        if self.lists.is_empty() {
            return view.clone();
        }
        let inside = |t: &Task| view.lists.iter().any(|l| l.id == t.list);
        let known: Vec<u64> = full.tasks.iter().filter(|t| inside(t)).map(|t| t.id).collect();
        let mut tasks: Vec<Task> = full.tasks.iter().filter(|t| !inside(t)).cloned().collect();
        // A task added inside the view got an id that may be taken in another list.
        let free = full.next_task_id().max(view.next_task_id());
        for (t, id) in view.tasks.iter_mut().filter(|t| !known.contains(&t.id)).zip(free..) {
            t.id = id;
        }
        tasks.extend(view.tasks.iter().cloned());
        Doc { tasks, ..full }
    }

    /// Replaces the "number" an agent sent with the id of the task it stands for.
    fn resolve(&self, doc: &Doc, mut args: Value) -> Result<Value, String> {
        let Some(v) = args.get("number").filter(|v| !v.is_null()) else { return Ok(args) };
        let n = v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().trim_start_matches('#').parse().ok())).ok_or("The \"number\" must be a whole number.")?;
        let seen = self.shown.borrow().get(&n).copied();
        let id = match seen {
            Some(id) if doc.tasks.iter().any(|t| t.id == id) => id,
            Some(_) => return Err(format!("Task {n} no longer exists. Read the tasks again with get_tasks.")),
            None => *n.checked_sub(1).and_then(|i| order(doc).get(i as usize).copied()).as_ref().ok_or_else(|| format!("There is no task number {n}. Use get_tasks to see the numbers."))?,
        };
        args["id"] = json!(id);
        Ok(args)
    }

    /// Notes which task each number in a reply stands for.
    fn remember(&self, doc: &Doc, reply: &Value) {
        fn walk(v: &Value, found: &mut Vec<u64>) {
            match v {
                Value::Object(map) => {
                    found.extend(map.get("number").and_then(Value::as_u64));
                    map.values().for_each(|v| walk(v, found));
                }
                Value::Array(items) => items.iter().for_each(|v| walk(v, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        walk(reply, &mut found);
        let order = order(doc);
        let mut shown = self.shown.borrow_mut();
        for n in found {
            if let Some(id) = n.checked_sub(1).and_then(|i| order.get(i as usize)) {
                shown.insert(n, *id);
            }
        }
    }
}

/// The settings block an AI app needs to start this connection: for every list, or for one.
pub fn setup_snippet(only_list: Option<&str>) -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "MyTasks.exe".into());
    let mut args = vec!["--mcp"];
    args.extend(only_list.into_iter().flat_map(|name| ["--list", name]));
    let config = json!({ "mcpServers": { "mytasks": { "command": exe, "args": args } } });
    serde_json::to_string_pretty(&config).unwrap_or_default()
}

/// What the tray menu copies: the settings block together with a guide written for the AI
/// agent, so the user can paste the whole thing to the agent and it knows what to do.
pub fn setup_guide(only_list: Option<&str>) -> String {
    let scope = match only_list {
        Some(name) => format!("This connection gives you one list only: \"{name}\". My other lists are not available through it, so do not look for them."),
        None => "This connection gives you all my lists.".to_string(),
    };
    format!(
        "# MyTasks: my to-do list

MyTasks is the to-do app I use on this PC. Connect to it as an MCP server so you can read my tasks and keep them up to date for me. {scope}

## Set it up

Add this local (stdio) MCP server to your MCP settings, then reload your MCP servers. If your settings file already has an \"mcpServers\" block, add only the \"mytasks\" entry to it.

```json
{config}
```

To be able to read but never change anything, add \"--read-only\" to \"args\".

## How to work with it

- Call get_tasks first. Open tasks come in my priority order, most important first.
- Every task has a number: #1 is the top open task, then #2, #3 and so on. Show me tasks with these numbers, and use the same numbers when you call the other tools.
- Numbers shift when tasks are added, finished, moved or deleted. Every change you make returns the current numbers, so use those from then on.
- Tasks I am working on right now are marked \"working_on_now\". get_current_task returns just those, and there can be several. When I say I am starting or stopping work on something, update the mark with set_current_task.
- When I finish something, use set_task_done. Use delete_task only when I ask to delete, and check with me first.
- New tasks: a short title, and everything else in \"details\". Write them in the language I used. They go to the top of the list unless I say otherwise.
- Change only what I asked for. Do not reword, reorder or tidy up my other tasks on your own.
- After a change, tell me in one line what you did, with the task's number and title.
- I may edit the list in the app at the same time. If something you expected is missing, read the tasks again instead of guessing.
",
        config = setup_snippet(only_list)
    )
}

/// Held while a request is being answered, so the connection never ends halfway through one.
static BUSY: Mutex<()> = Mutex::new(());

/// Size and date of the file at `path`, to tell one build of the exe from another.
fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

/// Ends this connection once MyTasks.exe has been replaced by another build (an update).
/// An AI app keeps its connection running for as long as it is open, which would otherwise
/// leave the old build running, and its file locked, long after the update.
pub fn quit_when_replaced() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(started_as) = stamp(&exe) else { return };
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(2));
            // A missing file is an update in progress: wait for the new one.
            if stamp(&exe).is_some_and(|now| now != started_as) {
                let _busy = BUSY.lock();
                std::process::exit(0);
            }
        }
    });
}

/// Answers requests until the agent closes the connection.
pub fn serve(server: &Server) {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let _busy = BUSY.lock();
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(server, &msg),
            Err(_) => Some(error(Value::Null, -32700, "Parse error")),
        };
        if let Some(reply) = reply
            && writeln!(out, "{reply}").and_then(|()| out.flush()).is_err()
        {
            break;
        }
    }
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// One request in, one reply out. Notifications (no id) get no reply.
fn handle(server: &Server, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned()?;
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
            let version = VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "mytasks", "title": "MyTasks", "version": env!("CARGO_PKG_VERSION") },
                "instructions": format!(
                    "{INSTRUCTIONS}{}{}",
                    if server.read_only { READ_ONLY_NOTE } else { "" },
                    if server.lists.is_empty() { String::new() } else { format!(" This connection only has access to: {}. The user's other lists are not available through it.", server.lists.join(", ")) }
                ),
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools(server.read_only, !server.lists.is_empty()) }),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(Value::Null);
            let outcome = match server.store.peek() {
                Ok(full) => server.view(&full).and_then(|mut doc| {
                    let reply = if !WRITERS.contains(&name) {
                        call(&doc, name, &args)?
                    } else if server.read_only {
                        return Err("This connection is read-only, so tasks cannot be changed through it.".to_string());
                    } else if name == "create_list" && !server.lists.is_empty() {
                        return Err("This connection is limited to certain lists, so it cannot create new ones.".to_string());
                    } else {
                        let args = server.resolve(&doc, args)?;
                        let reply = change(&mut doc, name, &args)?;
                        let whole = server.merge(full, &mut doc);
                        if !server.backed_up.replace(true) {
                            server.store.backup_for_agent();
                        }
                        server.store.save(&whole).map_err(|e| format!("Could not save the tasks file: {e}"))?;
                        reply
                    };
                    server.remember(&doc, &reply);
                    Ok(reply)
                }),
                Err(e) => Err(format!("Could not read the tasks file: {e}")),
            };
            let (text, failed) = match outcome {
                Ok(v) => (serde_json::to_string_pretty(&v).unwrap_or_default(), false),
                Err(e) => (e, true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// The tools that change tasks.
const WRITERS: [&str; 7] = ["add_task", "update_task", "set_task_done", "set_current_task", "move_task", "delete_task", "create_list"];

fn tools(read_only_connection: bool, limited_to_lists: bool) -> Value {
    let read_only = json!({ "readOnlyHint": true, "openWorldHint": false });
    let edits = json!({ "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false });
    let deletes = json!({ "readOnlyHint": false, "destructiveHint": true, "openWorldHint": false });
    let number = json!({ "type": "integer", "minimum": 1, "description": "The task's number, as returned by get_tasks or search_tasks." });
    let mut all = json!([
        {
            "name": "get_tasks",
            "title": "Read tasks",
            "description": "Returns the user's task lists with their tasks: number, title, details, notes, dates, and which task is being worked on right now. Open tasks are in the user's own order, top first, and their numbers follow that order (1, 2, 3...). Without arguments it returns every list.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "list": { "type": "string", "description": "Only this list (its name, case-insensitive). Omit for all lists." },
                    "status": { "type": "string", "enum": ["open", "done", "all"], "description": "Which tasks to include. Default: all." }
                }
            },
            "annotations": read_only,
        },
        {
            "name": "get_current_task",
            "title": "Task being worked on now",
            "description": "Returns the tasks the user marked as being worked on right now. There can be several, or none.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": read_only,
        },
        {
            "name": "search_tasks",
            "title": "Search tasks",
            "description": "Finds tasks whose title, details or notes contain the given text (case-insensitive), across all lists.",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string", "description": "Text to look for." } },
                "required": ["query"]
            },
            "annotations": read_only,
        }
    ]);
    if read_only_connection {
        return all;
    }
    let writers = json!([
        {
            "name": "add_task",
            "title": "Add a task",
            "description": "Adds a new open task. It goes to the top of the list unless position is \"bottom\". Without a list it goes to the list the user currently has open.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "Short name of the task." },
                    "details": { "type": "string", "description": "What needs to be done (optional)." },
                    "notes": { "type": "string", "description": "Extra notes (optional)." },
                    "list": { "type": "string", "description": "Name of the list to add to (optional)." },
                    "position": { "type": "string", "enum": ["top", "bottom"], "description": "Default: top." }
                },
                "required": ["title"]
            },
            "annotations": edits,
        },
        {
            "name": "update_task",
            "title": "Edit a task",
            "description": "Changes a task's title, details or notes, or moves it to another list. Only the fields given are changed; a given field replaces the old text completely.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "number": number,
                    "title": { "type": "string" },
                    "details": { "type": "string" },
                    "notes": { "type": "string" },
                    "list": { "type": "string", "description": "Name of the list to move the task to." }
                },
                "required": ["number"]
            },
            "annotations": edits,
        },
        {
            "name": "set_task_done",
            "title": "Mark a task done or open",
            "description": "Marks a task as done, or with done=false moves a finished task back to the top of its list.",
            "inputSchema": {
                "type": "object",
                "properties": { "number": number, "done": { "type": "boolean", "description": "Default: true." } },
                "required": ["number"]
            },
            "annotations": edits,
        },
        {
            "name": "set_current_task",
            "title": "Set the task being worked on",
            "description": "Sets or clears the \"working on it right now\" mark of an open task. Several tasks can carry the mark at once, and marking one leaves the others as they are. With working=false it clears that task's mark; without a number it clears every mark.",
            "inputSchema": { "type": "object", "properties": { "number": number, "working": { "type": "boolean", "description": "Default: true." } } },
            "annotations": edits,
        },
        {
            "name": "move_task",
            "title": "Reorder a task",
            "description": "Moves an open task to another place among the open tasks of its list: to_number is the number it should have afterwards, and the tasks in between shift by one.",
            "inputSchema": {
                "type": "object",
                "properties": { "number": number, "to_number": { "type": "integer", "minimum": 1, "description": "The number the task should have afterwards." } },
                "required": ["number", "to_number"]
            },
            "annotations": edits,
        },
        {
            "name": "delete_task",
            "title": "Delete a task",
            "description": "Deletes a task for good. Ask the user before deleting unless they clearly asked for it; to merely finish a task use set_task_done.",
            "inputSchema": { "type": "object", "properties": { "number": number }, "required": ["number"] },
            "annotations": deletes,
        },
        {
            "name": "create_list",
            "title": "Create a list",
            "description": "Creates a new, empty task list.",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string" } },
                "required": ["name"]
            },
            "annotations": edits,
        }
    ]);
    if let (Some(all), Value::Array(writers)) = (all.as_array_mut(), writers) {
        // A connection limited to certain lists cannot make new ones.
        all.extend(writers.into_iter().filter(|t| !(limited_to_lists && t["name"] == "create_list")));
    }
    all
}

/// Applies one of the `WRITERS` tools to the document. The caller saves it on success.
fn change(doc: &mut Doc, name: &str, args: &Value) -> Result<Value, String> {
    let text = |key: &str| args.get(key).and_then(Value::as_str);
    let filled = |key: &str| text(key).map(str::trim).filter(|s| !s.is_empty());
    let task_id = || {
        // `Server::resolve` has already turned the agent's "number" into the id.
        let id = args.get("id").and_then(Value::as_u64).ok_or("Give the task's \"number\".")?;
        if doc.tasks.iter().any(|t| t.id == id) { Ok(id) } else { Err("That task no longer exists. Read the tasks again with get_tasks.".to_string()) }
    };
    let list_id = |doc: &Doc, name: &str| {
        doc.lists.iter().find(|l| l.name.to_lowercase() == name.to_lowercase()).map(|l| l.id.clone()).ok_or_else(|| {
            let names: Vec<&str> = doc.lists.iter().map(|l| l.name.as_str()).collect();
            format!("No list named \"{name}\". The lists are: {}", names.join(", "))
        })
    };
    let id = match name {
        "add_task" => {
            let title = filled("title").ok_or("Give the task a \"title\".")?.to_string();
            let list = match filled("list") {
                Some(name) => list_id(doc, name)?,
                None => doc.ui.current.clone(),
            };
            let top = match filled("position").unwrap_or("top") {
                "top" => true,
                "bottom" => false,
                other => return Err(format!("Unknown position \"{other}\". Use top or bottom.")),
            };
            let task = Task {
                id: doc.next_task_id(),
                order: doc.edge_order(&list, top),
                list,
                title,
                details: text("details").unwrap_or("").trim().to_string(),
                notes: text("notes").unwrap_or("").trim().to_string(),
                created: now(),
                ..Task::default()
            };
            let id = task.id;
            doc.tasks.push(task);
            id
        }
        "update_task" => {
            let id = task_id()?;
            if ["title", "details", "notes", "list"].iter().all(|k| text(k).is_none()) {
                return Err("Give at least one of: title, details, notes, list.".into());
            }
            if text("title").is_some() && filled("title").is_none() {
                return Err("The title cannot be empty.".into());
            }
            let moved = match filled("list") {
                Some(name) => Some(list_id(doc, name)?),
                None => None,
            };
            let order = moved.as_ref().map(|l| doc.edge_order(l, true));
            let t = doc.task_mut(id).ok_or("The task is gone.")?;
            if let Some(v) = filled("title") {
                t.title = v.to_string();
            }
            if let Some(v) = text("details") {
                t.details = v.trim().to_string();
            }
            if let Some(v) = text("notes") {
                t.notes = v.trim().to_string();
            }
            if let (Some(list), Some(order)) = (moved, order)
                && t.list != list
            {
                t.list = list;
                t.order = order;
            }
            id
        }
        "set_task_done" => {
            let id = task_id()?;
            if args.get("done").and_then(Value::as_bool).unwrap_or(true) {
                doc.finish(id);
            } else if let Some(list) = doc.tasks.iter().find(|t| t.id == id && t.done).map(|t| t.list.clone()) {
                let order = doc.edge_order(&list, true);
                if let Some(t) = doc.task_mut(id) {
                    t.done = false;
                    t.done_at = None;
                    t.order = order;
                }
            }
            id
        }
        "set_current_task" => {
            if args.get("id").is_none_or(Value::is_null) {
                doc.tasks.iter_mut().for_each(|t| t.working = false);
                return Ok(json!({ "ok": true, "working_on_now": [] }));
            }
            let id = task_id()?;
            if doc.tasks.iter().any(|t| t.id == id && t.done) {
                return Err("That task is already done. Reopen it first with set_task_done (done=false).".into());
            }
            doc.set_working(id, args.get("working").and_then(Value::as_bool).unwrap_or(true));
            id
        }
        "move_task" => {
            let id = task_id()?;
            let to = args.get("to_number").and_then(Value::as_u64).ok_or("Give the number the task should get in \"to_number\".")?;
            let Some(list) = doc.tasks.iter().find(|t| t.id == id && !t.done).map(|t| t.list.clone()) else {
                return Err("Only open tasks can be moved.".into());
            };
            // A task moves within its own list, whose open tasks are numbered first..=last.
            let first = numbers(doc)[&split(doc, &list).0[0].id];
            let last = first + split(doc, &list).0.len() as u64 - 1;
            if !(first..=last).contains(&to) {
                return Err(format!("The open tasks of that list are numbered {first} to {last}, so to_number must be in that range."));
            }
            let position = to - first + 1;
            // `move_open` works on the list on screen; point it at the task's list for a moment.
            let shown = std::mem::replace(&mut doc.ui.current, list);
            doc.move_open(id, position as usize - 1);
            doc.ui.current = shown;
            id
        }
        "delete_task" => {
            let id = task_id()?;
            let i = doc.tasks.iter().position(|t| t.id == id).ok_or("The task is gone.")?;
            let list = list_name(doc, &doc.tasks[i]).to_string();
            let gone = doc.tasks.remove(i);
            // The deleted task has no number any more.
            return Ok(json!({ "ok": true, "deleted": describe(&HashMap::new(), &gone, Some(&list)), "open_tasks_now": open_now(doc) }));
        }
        "create_list" => {
            let name = filled("name").ok_or("Give the list a \"name\".")?;
            if doc.lists.iter().any(|l| l.name.to_lowercase() == name.to_lowercase()) {
                return Err(format!("There is already a list named \"{name}\"."));
            }
            let id = doc.next_list_id();
            doc.lists.push(List { id, name: name.to_string() });
            return Ok(json!({ "ok": true, "list": name }));
        }
        _ => return Err(format!("Unknown tool \"{name}\".")),
    };
    let t = doc.tasks.iter().find(|t| t.id == id).ok_or("The task is gone.")?;
    Ok(json!({ "ok": true, "task": describe(&numbers(doc), t, Some(list_name(doc, t))), "open_tasks_now": open_now(doc) }))
}

fn call(doc: &Doc, name: &str, args: &Value) -> Result<Value, String> {
    let arg = |key: &str| args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let n = numbers(doc);
    match name {
        "get_tasks" => {
            let status = arg("status").unwrap_or("all");
            if !["open", "done", "all"].contains(&status) {
                return Err(format!("Unknown status \"{status}\". Use open, done or all."));
            }
            let wanted = arg("list").map(str::to_lowercase);
            let lists: Vec<Value> = doc
                .lists
                .iter()
                .filter(|l| wanted.as_ref().is_none_or(|w| &l.name.to_lowercase() == w))
                .map(|l| {
                    let (open, done) = split(doc, &l.id);
                    let mut entry = json!({ "name": l.name, "open_count": open.len(), "done_count": done.len() });
                    if status != "done" {
                        entry["open"] = open.iter().map(|t| describe(&n, t, None)).collect();
                    }
                    if status != "open" {
                        entry["done"] = done.iter().map(|t| describe(&n, t, None)).collect();
                    }
                    entry
                })
                .collect();
            if lists.is_empty() {
                let names: Vec<&str> = doc.lists.iter().map(|l| l.name.as_str()).collect();
                return Err(format!("No list with that name. The lists are: {}", names.join(", ")));
            }
            Ok(json!({ "working_on_now": current(doc), "lists": lists }))
        }
        "get_current_task" => Ok(json!({ "working_on_now": current(doc) })),
        "search_tasks" => {
            let query = arg("query").ok_or("Give the text to look for in \"query\".")?.to_lowercase();
            let found: Vec<Value> = doc
                .tasks
                .iter()
                .filter(|t| [&t.title, &t.details, &t.notes].iter().any(|s| s.to_lowercase().contains(&query)))
                .map(|t| describe(&n, t, Some(list_name(doc, t))))
                .collect();
            Ok(json!({ "count": found.len(), "tasks": found }))
        }
        _ => Err(format!("Unknown tool \"{name}\".")),
    }
}

/// A list's open tasks in the user's order, then its finished ones, newest first.
fn split<'a>(doc: &'a Doc, list: &str) -> (Vec<&'a Task>, Vec<&'a Task>) {
    let mut open: Vec<&Task> = doc.tasks.iter().filter(|t| t.list == list && !t.done).collect();
    open.sort_by_key(|t| (t.order, t.id));
    let mut done: Vec<&Task> = doc.tasks.iter().filter(|t| t.list == list && t.done).collect();
    done.sort_by_key(|t| std::cmp::Reverse((t.done_at.unwrap_or(0), t.id)));
    (open, done)
}

fn list_name<'a>(doc: &'a Doc, t: &Task) -> &'a str {
    doc.lists.iter().find(|l| l.id == t.list).map_or("", |l| l.name.as_str())
}

fn current(doc: &Doc) -> Value {
    // In the order the tasks are numbered.
    let n = numbers(doc);
    let mut marked: Vec<&Task> = doc.tasks.iter().filter(|t| t.working && !t.done).collect();
    marked.sort_by_key(|t| n.get(&t.id).copied());
    marked.into_iter().map(|t| describe(&n, t, Some(list_name(doc, t)))).collect()
}

/// Task ids in the order agents count them: every list's open tasks in the user's order,
/// list after list, then the finished ones. The first is task number 1.
fn order(doc: &Doc) -> Vec<u64> {
    let lists: Vec<_> = doc.lists.iter().map(|l| split(doc, &l.id)).collect();
    let open = lists.iter().flat_map(|(open, _)| open.iter().map(|t| t.id));
    open.chain(lists.iter().flat_map(|(_, done)| done.iter().map(|t| t.id))).collect()
}

/// Task id -> its number.
fn numbers(doc: &Doc) -> HashMap<u64, u64> {
    order(doc).into_iter().zip(1..).collect()
}

/// Every open task with its current number, sent back after a change because numbers shift.
fn open_now(doc: &Doc) -> Value {
    let n = numbers(doc);
    let many = doc.lists.len() > 1;
    doc.lists
        .iter()
        .flat_map(|l| split(doc, &l.id).0.into_iter().map(move |t| (l, t)))
        .map(|(l, t)| {
            let mut v = json!({ "number": n.get(&t.id), "title": t.title });
            if many {
                v["list"] = json!(l.name);
            }
            v
        })
        .collect()
}

fn describe(numbers: &HashMap<u64, u64>, t: &Task, list: Option<&str>) -> Value {
    let mut v = json!({ "title": t.title, "status": if t.done { "done" } else { "open" } });
    if let Some(n) = numbers.get(&t.id) {
        v = json!({ "number": n, "title": t.title, "status": v["status"] });
    }
    if let Some(list) = list {
        v["list"] = json!(list);
    }
    if !t.details.trim().is_empty() {
        v["details"] = json!(t.details);
    }
    if !t.notes.trim().is_empty() {
        v["notes"] = json!(t.notes);
    }
    if t.working && !t.done {
        v["working_on_now"] = json!(true);
    }
    if t.created > 0 {
        v["created"] = json!(iso_date(t.created));
    }
    if let Some(at) = t.done_at.filter(|_| t.done) {
        v["done_on"] = json!(iso_date(at));
    }
    v
}

/// "2026-12-14" (UTC), computed without a date library.
fn iso_date(ts: i64) -> String {
    // Civil-from-days (Howard Hinnant).
    let z = ts.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::List;

    fn doc() -> Doc {
        let task = |id, list: &str, order, title: &str| Task { id, list: list.into(), order, title: title.into(), created: 1_797_206_400, ..Task::default() };
        let mut d = Doc {
            lists: vec![List { id: "l1".into(), name: "Work".into() }, List { id: "l2".into(), name: "Home".into() }],
            tasks: vec![task(1, "l1", 2, "Write report"), task(2, "l1", 1, "Call the bank"), task(3, "l2", 0, "לקנות חלב"), task(4, "l1", 0, "Old thing")],
            ..Doc::default()
        };
        d.tasks[0].notes = "Ask Dana for the numbers".into();
        d.tasks[1].working = true;
        d.tasks[3].done = true;
        d.tasks[3].done_at = Some(1_797_206_400);
        d.normalize();
        d
    }

    #[test]
    fn get_tasks_keeps_the_users_order_and_marks_the_current_task() {
        let v = call(&doc(), "get_tasks", &Value::Null).unwrap();
        assert_eq!(v["working_on_now"].as_array().unwrap().len(), 1);
        assert_eq!(v["working_on_now"][0]["title"], "Call the bank");
        assert_eq!(v["working_on_now"][0]["list"], "Work");
        let work = &v["lists"][0];
        assert_eq!(work["open"][0]["title"], "Call the bank");
        assert_eq!(work["open"][0]["number"], 1);
        assert_eq!(work["open"][1]["number"], 2);
        assert!(work["open"][0].get("id").is_none(), "agents see numbers, not ids");
        assert_eq!(v["lists"][1]["open"][0]["number"], 3, "the next list counts on");
        assert_eq!(work["done"][0]["number"], 4, "finished tasks come after the open ones");
        assert_eq!(work["open"][0]["working_on_now"], true);
        assert_eq!(work["open"][1]["notes"], "Ask Dana for the numbers");
        assert_eq!(work["done"][0]["done_on"], "2026-12-14");
        assert_eq!(v["lists"][1]["open"][0]["title"], "לקנות חלב");
    }

    #[test]
    fn get_tasks_filters_by_list_and_status() {
        let v = call(&doc(), "get_tasks", &json!({ "list": "home", "status": "open" })).unwrap();
        assert_eq!(v["lists"].as_array().unwrap().len(), 1);
        assert!(v["lists"][0].get("done").is_none());
        assert!(call(&doc(), "get_tasks", &json!({ "list": "nope" })).unwrap_err().contains("Work, Home"));
        assert!(call(&doc(), "get_tasks", &json!({ "status": "later" })).is_err());
    }

    #[test]
    fn search_looks_in_titles_details_and_notes() {
        let v = call(&doc(), "search_tasks", &json!({ "query": "DANA" })).unwrap();
        assert_eq!(v["count"], 1);
        assert_eq!(v["tasks"][0]["list"], "Work");
        assert_eq!(call(&doc(), "search_tasks", &json!({ "query": "חלב" })).unwrap()["count"], 1);
        assert!(call(&doc(), "search_tasks", &json!({})).is_err());
    }

    #[test]
    fn the_protocol_handshake_and_notifications() {
        let store = Server::new(Store::new(std::env::temp_dir().join("mytasks-mcp-test-missing")), true, Vec::new());
        let init = handle(&store, &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2024-11-05" } })).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(init["result"]["serverInfo"]["name"], "mytasks");
        assert!(handle(&store, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let list = handle(&store, &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 3);
        assert_eq!(tools(false, false).as_array().unwrap().len(), 3 + WRITERS.len());
        assert_eq!(tools(false, true).as_array().unwrap().len(), 3 + WRITERS.len() - 1, "no create_list on a limited connection");
        let unknown = handle(&store, &json!({ "jsonrpc": "2.0", "id": 3, "method": "nope" })).unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
        let call = handle(&store, &json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "get_current_task" } })).unwrap();
        assert_eq!(call["result"]["isError"], false);
        let write = handle(&store, &json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "add_task", "arguments": { "title": "x" } } })).unwrap();
        assert_eq!(write["result"]["isError"], true, "a read-only connection refuses changes");
    }

    #[test]
    fn an_agent_can_add_edit_reorder_finish_and_delete() {
        let mut d = doc();
        let added = change(&mut d, "add_task", &json!({ "title": " Buy stamps ", "list": "work", "details": "20 of them" })).unwrap();
        assert_eq!(added["task"]["title"], "Buy stamps");
        assert_eq!(added["task"]["number"], 1);
        assert_eq!(added["open_tasks_now"][1], json!({ "number": 2, "title": "Call the bank", "list": "Work" }));
        let id = d.tasks.iter().find(|t| t.title == "Buy stamps").unwrap().id;
        assert_eq!(change(&mut d, "add_task", &json!({ "title": "Last", "list": "Work", "position": "bottom" })).unwrap()["task"]["number"], 4);
        assert_eq!(d.ui.current, "l1", "the list on screen is left alone");

        let moved = change(&mut d, "move_task", &json!({ "id": id, "to_number": 3 })).unwrap();
        assert_eq!(moved["task"]["number"], 3);
        let titles: Vec<&str> = moved["open_tasks_now"].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap()).collect();
        assert_eq!(titles, ["Call the bank", "Write report", "Buy stamps", "Last", "לקנות חלב"]);
        assert!(change(&mut d, "move_task", &json!({ "id": id, "to_number": 5 })).unwrap_err().contains("1 to 4"), "a task stays in its list");
        let edited = change(&mut d, "update_task", &json!({ "id": id, "notes": "urgent", "list": "Home" })).unwrap();
        assert_eq!(edited["task"]["list"], "Home");
        assert_eq!(edited["task"]["details"], "20 of them");
        assert_eq!(edited["task"]["number"], 4, "top of the second list, after the three open Work tasks");

        assert_eq!(change(&mut d, "set_current_task", &json!({ "id": id })).unwrap()["task"]["working_on_now"], true);
        assert_eq!(d.tasks.iter().filter(|t| t.working).count(), 2, "the task marked before keeps its mark");
        let both = call(&d, "get_current_task", &Value::Null).unwrap();
        assert_eq!(both["working_on_now"].as_array().unwrap().len(), 2);
        assert_eq!(both["working_on_now"][0]["title"], "Call the bank");
        change(&mut d, "set_current_task", &json!({ "id": 2, "working": false })).unwrap();
        assert_eq!(d.tasks.iter().filter(|t| t.working).map(|t| t.id).collect::<Vec<_>>(), [id]);
        let done = change(&mut d, "set_task_done", &json!({ "id": id })).unwrap();
        assert_eq!(done["task"]["status"], "done");
        assert!(d.tasks.iter().all(|t| !t.working));
        assert!(change(&mut d, "set_current_task", &json!({ "id": id })).is_err());
        assert_eq!(change(&mut d, "set_task_done", &json!({ "id": id, "done": false })).unwrap()["task"]["number"], 4);
        change(&mut d, "set_current_task", &json!({ "id": 1 })).unwrap();
        change(&mut d, "set_current_task", &json!({ "id": 2 })).unwrap();
        assert_eq!(change(&mut d, "set_current_task", &json!({})).unwrap()["working_on_now"], json!([]));
        assert!(d.tasks.iter().all(|t| !t.working));

        let before = d.tasks.len();
        let deleted = change(&mut d, "delete_task", &json!({ "id": id })).unwrap();
        assert_eq!(deleted["deleted"]["title"], "Buy stamps");
        assert!(deleted["deleted"].get("number").is_none());
        assert_eq!(d.tasks.len(), before - 1);
        assert!(change(&mut d, "delete_task", &json!({ "id": id })).unwrap_err().contains("no longer exists"));

        change(&mut d, "create_list", &json!({ "name": "Trips" })).unwrap();
        assert!(change(&mut d, "create_list", &json!({ "name": "trips" })).is_err());
        assert!(change(&mut d, "add_task", &json!({ "title": "  " })).is_err());
        assert!(change(&mut d, "update_task", &json!({ "id": 1 })).is_err());
        assert!(change(&mut d, "update_task", &json!({ "id": 1, "title": "" })).is_err());
        assert!(change(&mut d, "add_task", &json!({ "title": "x", "list": "nope" })).is_err());
        assert!(change(&mut d, "set_task_done", &json!({})).unwrap_err().contains("number"));
    }

    #[test]
    fn a_number_means_the_task_the_agent_last_saw_under_it() {
        let dir = std::env::temp_dir().join(format!("mytasks-mcp-numbers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::new(dir.clone());
        store.save(&doc()).unwrap();
        let server = Server::new(Store::new(dir.clone()), false, Vec::new());
        let tool = |name: &str, args: Value| {
            let reply = handle(&server, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).unwrap();
            let text = reply["result"]["content"][0]["text"].as_str().unwrap().to_string();
            (reply["result"]["isError"] == true, serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text)))
        };
        // The agent reads: 1 = Call the bank, 2 = Write report.
        assert_eq!(tool("get_tasks", json!({})).1["lists"][0]["open"][1]["title"], "Write report");
        // Meanwhile the user drags "Write report" to the top in the app.
        let mut d = store.peek().unwrap();
        d.ui.current = "l1".into();
        d.move_open(1, 0);
        store.save(&d).unwrap();
        // "Finish number 2" still finishes Write report, and the reply carries the new numbers.
        let (failed, done) = tool("set_task_done", json!({ "number": 2 }));
        assert!(!failed);
        assert_eq!(done["task"]["title"], "Write report");
        assert_eq!(done["open_tasks_now"][0], json!({ "number": 1, "title": "Call the bank", "list": "Work" }));
        // Numbers the agent has not seen come from the current order; unknown ones are refused.
        assert_eq!(tool("update_task", json!({ "number": "#1", "notes": "n" })).1["task"]["title"], "Call the bank");
        assert!(tool("delete_task", json!({ "number": 99 })).0);
        assert!(tool("delete_task", json!({ "number": 0 })).0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_connection_limited_to_a_list_sees_and_changes_only_that_list() {
        let dir = std::env::temp_dir().join(format!("mytasks-mcp-scope-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::new(dir.clone());
        store.save(&doc()).unwrap();
        let server = Server::new(Store::new(dir.clone()), false, vec!["home".into()]);
        let tool = |name: &str, args: Value| {
            let reply = handle(&server, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).unwrap();
            let text = reply["result"]["content"][0]["text"].as_str().unwrap().to_string();
            (reply["result"]["isError"] == true, serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text)))
        };
        let init = handle(&server, &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" })).unwrap();
        assert!(init["result"]["instructions"].as_str().unwrap().contains("only has access to: home"));

        // Only Home exists for this agent, and its tasks are numbered from 1.
        let (_, all) = tool("get_tasks", json!({}));
        assert_eq!(all["lists"].as_array().unwrap().len(), 1);
        assert_eq!(all["lists"][0]["name"], "Home");
        assert_eq!(all["lists"][0]["open"][0], json!({ "number": 1, "title": "לקנות חלב", "status": "open", "created": "2026-12-14" }));
        assert_eq!(all["working_on_now"], json!([]), "the task marked in Work is not shown");
        assert!(tool("get_tasks", json!({ "list": "Work" })).0);
        assert_eq!(tool("search_tasks", json!({ "query": "bank" })).1["count"], 0);
        assert!(tool("set_task_done", json!({ "number": 2 })).0, "there is no second task here");
        assert!(tool("update_task", json!({ "number": 1, "list": "Work" })).0, "nothing can be moved out");
        assert!(tool("create_list", json!({ "name": "New" })).0);

        // Adding goes to Home even though Work is the list on screen, with an id that is free.
        let (failed, added) = tool("add_task", json!({ "title": "Fix the tap" }));
        assert!(!failed);
        assert_eq!(added["task"]["number"], 1);
        assert_eq!(added["open_tasks_now"], json!([{ "number": 1, "title": "Fix the tap" }, { "number": 2, "title": "לקנות חלב" }]));
        assert_eq!(tool("set_task_done", json!({ "number": 2 })).1["task"]["title"], "לקנות חלב");

        let saved = store.peek().unwrap();
        assert_eq!(saved.ui.current, "l1", "the list on screen is left alone");
        assert_eq!(saved.lists.len(), 2);
        let work: Vec<_> = saved.tasks.iter().filter(|t| t.list == "l1").map(|t| (t.id, t.title.as_str(), t.done, t.working)).collect();
        assert_eq!(work, [(1, "Write report", false, false), (2, "Call the bank", false, true), (4, "Old thing", true, false)], "Work is untouched");
        let new = saved.tasks.iter().find(|t| t.title == "Fix the tap").unwrap();
        assert_eq!((new.id, new.list.as_str()), (5, "l2"));
        assert!(saved.tasks.iter().find(|t| t.id == 3).unwrap().done);

        // A list that was renamed away is reported instead of opening everything.
        let gone = Server::new(Store::new(dir.clone()), false, vec!["Garden".into()]);
        let reply = handle(&gone, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "get_tasks" } })).unwrap();
        assert_eq!(reply["result"]["isError"], true);
        assert!(!reply["result"]["content"][0]["text"].as_str().unwrap().contains("Work"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_copied_guide_carries_working_settings() {
        let guide = setup_guide(Some("עבודה"));
        let block = guide.split("```json\n").nth(1).unwrap().split("\n```").next().unwrap();
        let config: Value = serde_json::from_str(block).unwrap();
        assert_eq!(config["mcpServers"]["mytasks"]["args"], json!(["--mcp", "--list", "עבודה"]));
        assert!(guide.contains("one list only: \"עבודה\""));
        let all = setup_guide(None);
        assert!(all.contains("all my lists"));
        // The guide names only tools that exist.
        let names: Vec<String> = tools(false, false).as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        for tool in ["get_tasks", "get_current_task", "set_current_task", "set_task_done", "delete_task"] {
            assert!(all.contains(tool) && names.iter().any(|n| n == tool));
        }
    }

    #[test]
    fn changes_are_saved_and_the_file_is_copied_aside_first() {
        let dir = std::env::temp_dir().join(format!("mytasks-mcp-write-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Store::new(dir.clone()).save(&doc()).unwrap();
        let server = Server::new(Store::new(dir.clone()), false, Vec::new());
        let reply = handle(&server, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "add_task", "arguments": { "title": "From the agent" } } })).unwrap();
        assert_eq!(reply["result"]["isError"], false);
        let saved = Store::new(dir.clone()).peek().unwrap();
        assert_eq!(saved.tasks.len(), 5);
        assert!(saved.tasks.iter().any(|t| t.title == "From the agent"));
        let before: Doc = serde_json::from_slice(&std::fs::read(dir.join("tasks.json.before-agent.bak")).unwrap()).unwrap();
        assert_eq!(before.tasks.len(), 4);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
