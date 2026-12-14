//! Read-only connection for AI agents: `MyTasks.exe --mcp` speaks the Model Context
//! Protocol over stdin / stdout (one JSON-RPC message per line) and answers questions
//! about the lists. It reads tasks.json fresh for every call and never writes to it.

use crate::store::{Doc, Store, Task};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "MyTasks is the user's personal to-do app. Use get_tasks to read their lists \
(open tasks come in the user's own priority order, top first), get_current_task for the task they marked \
as being worked on right now, and search_tasks to find tasks by text. This connection is read-only.";

/// The settings block an AI app needs to start this connection.
pub fn setup_snippet() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "MyTasks.exe".into());
    let config = json!({ "mcpServers": { "mytasks": { "command": exe, "args": ["--mcp"] } } });
    serde_json::to_string_pretty(&config).unwrap_or_default()
}

/// Answers requests until the agent closes the connection.
pub fn serve(store: Store) {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&store, &msg),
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
fn handle(store: &Store, msg: &Value) -> Option<Value> {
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
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(Value::Null);
            let (text, failed) = match store.peek() {
                Ok(doc) => match call(&doc, name, &args) {
                    Ok(v) => (serde_json::to_string_pretty(&v).unwrap_or_default(), false),
                    Err(e) => (e, true),
                },
                Err(e) => (format!("Could not read the tasks file: {e}"), true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tools() -> Value {
    let read_only = json!({ "readOnlyHint": true, "openWorldHint": false });
    json!([
        {
            "name": "get_tasks",
            "title": "Read tasks",
            "description": "Returns the user's task lists with their tasks: title, details, notes, dates, and which task is being worked on right now. Open tasks are in the user's own order, top first. Without arguments it returns every list.",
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
            "description": "Returns the task the user marked as the one they are working on right now, or null when none is marked.",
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
    ])
}

fn call(doc: &Doc, name: &str, args: &Value) -> Result<Value, String> {
    let arg = |key: &str| args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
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
                        entry["open"] = open.iter().map(|t| describe(t, None)).collect();
                    }
                    if status != "open" {
                        entry["done"] = done.iter().map(|t| describe(t, None)).collect();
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
                .map(|t| describe(t, Some(list_name(doc, t))))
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
    doc.tasks.iter().find(|t| t.working && !t.done).map_or(Value::Null, |t| describe(t, Some(list_name(doc, t))))
}

fn describe(t: &Task, list: Option<&str>) -> Value {
    let mut v = json!({ "id": t.id, "title": t.title, "status": if t.done { "done" } else { "open" } });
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
        assert_eq!(v["working_on_now"]["title"], "Call the bank");
        assert_eq!(v["working_on_now"]["list"], "Work");
        let work = &v["lists"][0];
        assert_eq!(work["open"][0]["title"], "Call the bank");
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
        let store = Store::new(std::env::temp_dir().join("mytasks-mcp-test-missing"));
        let init = handle(&store, &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2024-11-05" } })).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(init["result"]["serverInfo"]["name"], "mytasks");
        assert!(handle(&store, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let list = handle(&store, &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 3);
        let unknown = handle(&store, &json!({ "jsonrpc": "2.0", "id": 3, "method": "nope" })).unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
        let call = handle(&store, &json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "get_current_task" } })).unwrap();
        assert_eq!(call["result"]["isError"], false);
    }
}
