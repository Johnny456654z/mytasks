//! Phone access: a tiny web server on the home network, so the lists can be used from a
//! phone's browser. It is off until the user turns it on, serves one page and a small JSON
//! API. Devices on the home network that type the address get in with no code. Devices
//! outside the home (which only reach this PC if the user's router forwards the port) must
//! give a code. Changes go through the same code AI agents use, and the app picks them up
//! from the tasks file like any other outside change.

use crate::mcp;
use crate::store::{Doc, Store};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The one port MyTasks listens on. It never moves to another: the address people typed,
/// the Windows permission and a router's port forwarding all depend on it.
pub const PORT: u16 = 5989;
const PAGE: &str = include_str!("web/index.html");
/// Requests answered at the same time; more than a household of phones ever needs.
const MAX_BUSY: usize = 24;
const MAX_BODY: usize = 256 * 1024;

/// A running server. Dropping it stops the server.
pub struct Phone {
    port: u16,
    code: String,
    stop: Arc<AtomicBool>,
    server: Option<std::thread::JoinHandle<()>>,
}

impl Phone {
    pub fn port(&self) -> u16 {
        // A test copy listens elsewhere (see `listen_port`) but shows the real port in pictures.
        if cfg!(feature = "devshot") { PORT } else { self.port }
    }

    /// The code asked of devices outside the home, as shown to the user.
    pub fn code(&self) -> String {
        format!("{}-{}", &self.code[..self.code.len() / 2], &self.code[self.code.len() / 2..])
    }

    /// The address to type on the phone.
    pub fn url(&self) -> String {
        let ip = lan_ip().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
        format!("http://{ip}:{}", self.port)
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // The server thread is waiting for a connection: give it one so it sees the flag.
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_millis(300));
        // Wait until the port is free again, so turning it back on gets the same address.
        if let Some(server) = self.server.take() {
            let _ = server.join();
        }
    }
}

/// Always `PORT` in the real app. Tests and test copies can name another port in
/// `MYTASKS_TEST_PORT`, so they can run beside a MyTasks that is serving phones.
fn listen_port() -> u16 {
    if cfg!(any(test, feature = "devshot")) {
        return std::env::var("MYTASKS_TEST_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT);
    }
    PORT
}

/// Starts the server for the tasks in `dir`.
pub fn start(dir: PathBuf) -> Result<Phone, String> {
    let code = code(&dir, false);
    // Version 1.8.0 kept a secret for its links here; nothing uses it any more.
    let _ = std::fs::remove_file(dir.join("phone.key"));
    // A MyTasks that was just closed may hold the port for a moment longer: wait for it.
    let listener = (0..15)
        .find_map(|attempt| {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(200));
            }
            TcpListener::bind((Ipv4Addr::UNSPECIFIED, listen_port())).ok()
        })
        .ok_or(format!("Port {PORT} is in use by another program, so phone access could not start."))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let stop = Arc::new(AtomicBool::new(false));
    let shared = Arc::new(Shared { store: Store::new(dir), code: Some(code.clone()), misses: Mutex::new(Vec::new()), writing: Mutex::new(()), busy: AtomicUsize::new(0) });
    let flag = stop.clone();
    let server = std::thread::spawn(move || {
        for stream in listener.incoming() {
            if flag.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            if shared.busy.fetch_add(1, Ordering::SeqCst) >= MAX_BUSY {
                shared.busy.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let shared = shared.clone();
            std::thread::spawn(move || {
                serve(&shared, stream);
                shared.busy.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    Ok(Phone { port, code, stop, server: Some(server) })
}

/// The code for access from outside the home, kept beside the tasks file so a phone that
/// knows it keeps working. `fresh` replaces it, which locks out every device that has the old one.
pub fn code(dir: &Path, fresh: bool) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    const LEN: usize = 10;
    let path = dir.join("phone.code");
    if !fresh
        && let Ok(saved) = std::fs::read_to_string(&path)
        && saved.trim().len() == LEN
        && saved.trim().bytes().all(|b| LETTERS.contains(&b))
    {
        return saved.trim().to_string();
    }
    let code: String = random_bytes(LEN).into_iter().map(|b| LETTERS[b as usize % LETTERS.len()] as char).collect();
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&path, &code);
    code
}

fn random_bytes(n: usize) -> Vec<u8> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        /// RtlGenRandom: the system's cryptographic random generator.
        fn SystemFunction036(buffer: *mut u8, len: u32) -> u8;
    }
    let mut bytes = vec![0u8; n];
    // SAFETY: the buffer is valid for `n` bytes and the call only writes into it.
    if unsafe { SystemFunction036(bytes.as_mut_ptr(), n as u32) } == 0 {
        // Never expected to fail; std's per-process random hash keys are the fallback.
        use std::hash::{BuildHasher, Hasher};
        for chunk in bytes.chunks_mut(8) {
            let word = std::collections::hash_map::RandomState::new().build_hasher().finish().to_le_bytes();
            chunk.copy_from_slice(&word[..chunk.len()]);
        }
    }
    bytes
}

/// This PC's address on the home network: the one it would use to reach the internet.
/// Nothing is sent; connecting a UDP socket only picks the route.
pub fn lan_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then_some(ip)
}

struct Shared {
    store: Store,
    /// The code devices outside the home must give; with `None` they are not answered.
    code: Option<String>,
    /// When wrong codes were given lately, to stop guessing.
    misses: Mutex<Vec<Instant>>,
    /// Held from reading the tasks file to saving it, so two phones never overwrite each other.
    writing: Mutex<()>,
    busy: AtomicUsize,
}

struct Request {
    method: String,
    path: String,
    query: String,
    /// The `Host` the browser asked for.
    host: String,
    /// The request carries the header only our own page sends.
    ours: bool,
    /// The code the page was given by its user, if any.
    code: String,
    /// The device asking is on the home network (or is this PC).
    peer_local: bool,
    body: Vec<u8>,
}

fn is_home(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_loopback() || ip.is_link_local()
}

/// The device is on the same home network, or is this PC.
fn is_local(addr: &SocketAddr) -> bool {
    match addr.ip() {
        IpAddr::V4(ip) => is_home(ip),
        IpAddr::V6(ip) => ip.is_loopback(),
    }
}

fn serve(shared: &Shared, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let peer_local = stream.peer_addr().is_ok_and(|a| is_local(&a));
    if !peer_local && shared.code.is_none() {
        return;
    }
    let Some(mut request) = read_request(&mut stream) else { return };
    request.peer_local = peer_local;
    let (status, kind, body) = respond(shared, &request);
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src 'self' data:\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body)).and_then(|()| stream.flush());
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        if data.len() > 16 * 1024 {
            return None;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return None,
            Ok(n) => data.extend_from_slice(&chunk[..n]),
        }
    };
    let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, target) = (first.next()?.to_string(), first.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (mut length, mut host, mut ours, mut code) = (0usize, String::new(), false, String::new());
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().ok()?,
            "host" => host = value.trim().to_string(),
            "x-mytasks" => ours = true,
            "x-code" => code = value.trim().to_string(),
            _ => {}
        }
    }
    if length > MAX_BODY {
        return None;
    }
    let mut body = data[head_end + 4..].to_vec();
    while body.len() < length {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return None,
            Ok(n) => body.extend_from_slice(&chunk[..n]),
        }
    }
    body.truncate(length);
    Some(Request { method, path: path.to_string(), query: query.to_string(), host, ours, code, peer_local: false, body })
}

/// Wrong codes allowed within `MISS_WINDOW` before every code is refused for a while.
const MAX_MISSES: usize = 10;
const MISS_WINDOW: Duration = Duration::from_secs(600);

enum Access {
    Yes,
    /// Not our own page asking: a web page the user has open elsewhere, or a stray client.
    No,
    NeedCode,
    TooManyTries,
}

/// Compares without stopping at the first difference, so timing says nothing about the code.
fn same(given: &str, real: &str) -> bool {
    given.len() == real.len() && given.bytes().zip(real.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// Who may use the tasks. A request needs the header only our own page can send. It is let
/// in with no code when it comes from the home network AND was typed as a home address:
/// the second part keeps out web pages that point a site name at this PC, and anything
/// that reaches this PC through a tunnel. Everything else needs the code.
fn access(shared: &Shared, request: &Request) -> Access {
    if !request.ours {
        return Access::No;
    }
    let name = request.host.rsplit_once(':').map_or(request.host.as_str(), |(name, _)| name);
    if request.peer_local && (name == "localhost" || name.parse::<Ipv4Addr>().is_ok_and(is_home)) {
        return Access::Yes;
    }
    let Some(code) = &shared.code else { return Access::No };
    let Ok(mut misses) = shared.misses.lock() else { return Access::NeedCode };
    misses.retain(|at| at.elapsed() < MISS_WINDOW);
    if misses.len() >= MAX_MISSES {
        return Access::TooManyTries;
    }
    let given: String = request.code.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
    if same(&given, code) {
        return Access::Yes;
    }
    if !given.is_empty() {
        misses.push(Instant::now());
    }
    Access::NeedCode
}

fn respond(shared: &Shared, request: &Request) -> (&'static str, &'static str, Vec<u8>) {
    const JSON: &str = "application/json; charset=utf-8";
    let json_reply = |status, value: Value| (status, JSON, value.to_string().into_bytes());
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/") => ("200 OK", "text/html; charset=utf-8", PAGE.as_bytes().to_vec()),
        ("GET", "/icon.png") => ("200 OK", "image/png", icon_png()),
        ("GET", "/api/state") | ("POST", "/api/do") => {
            match access(shared, request) {
                Access::Yes => {}
                Access::No => return json_reply("403 Forbidden", json!({ "error": "Open MyTasks by typing the address shown on your PC." })),
                Access::NeedCode => return json_reply("401 Unauthorized", json!({ "error": "Enter the code shown in MyTasks on your PC." })),
                Access::TooManyTries => return json_reply("429 Too Many Requests", json!({ "error": "Too many wrong codes. Try again in ten minutes." })),
            }
            let outcome = if request.method == "GET" {
                let have = request.query.split('&').find_map(|pair| pair.strip_prefix("v=")).unwrap_or("");
                if !have.is_empty() && have == version(&shared.store) {
                    return json_reply("200 OK", json!({ "same": true }));
                }
                shared.store.peek().map_err(|e| format!("Could not read the tasks file: {e}")).map(|doc| state(&shared.store, &doc))
            } else {
                serde_json::from_slice::<Value>(&request.body).map_err(|_| "That request could not be read.".to_string()).and_then(|op| act(shared, &op))
            };
            match outcome {
                Ok(value) => json_reply("200 OK", value),
                Err(message) => json_reply("400 Bad Request", json!({ "error": message })),
            }
        }
        _ => ("404 Not Found", "text/plain; charset=utf-8", b"Not found".to_vec()),
    }
}

/// Changes with every save of the tasks file, so a phone can ask "anything new?" cheaply.
fn version(store: &Store) -> String {
    match store.signature() {
        Some((time, len)) => {
            let nanos = time.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            format!("{nanos:x}-{len:x}")
        }
        None => "0".into(),
    }
}

/// Everything the page shows: the lists, each with its open tasks in the user's order and
/// then its finished ones.
fn state(store: &Store, doc: &Doc) -> Value {
    let lists: Vec<Value> = doc
        .lists
        .iter()
        .map(|l| {
            let (open, done) = mcp::split(doc, &l.id);
            let show = |t: &&crate::store::Task| json!({ "id": t.id, "title": t.title, "details": t.details, "notes": t.notes, "done": t.done, "working": t.working && !t.done });
            json!({ "id": l.id, "name": l.name, "open": open.iter().map(show).collect::<Vec<_>>(), "done": done.iter().map(show).collect::<Vec<_>>() })
        })
        .collect();
    json!({ "v": version(store), "current": doc.ui.current, "lists": lists })
}

/// Applies one change from the page and returns the new state.
fn act(shared: &Shared, op: &Value) -> Result<Value, String> {
    let _writing = shared.writing.lock().map_err(|_| "Try again.".to_string())?;
    let mut doc = shared.store.peek().map_err(|e| format!("Could not read the tasks file: {e}"))?;
    let text = |key: &str| op.get(key).and_then(Value::as_str);
    let task = || op.get("id").and_then(Value::as_u64).map(|id| json!([id])).ok_or("That task is missing.".to_string());
    let list_name = |doc: &Doc| {
        let id = text("list").ok_or("That list is missing.")?;
        doc.lists.iter().find(|l| l.id == id).map(|l| l.name.clone()).ok_or("That list no longer exists.".to_string())
    };
    let mut fields = serde_json::Map::new();
    for key in ["title", "details", "notes"] {
        if let Some(value) = text(key) {
            fields.insert(key.into(), json!(value));
        }
    }
    let (tool, args) = match text("op").unwrap_or("") {
        "add" => {
            fields.insert("list".into(), json!(list_name(&doc)?));
            ("add_task", Value::Object(fields))
        }
        "edit" => {
            fields.insert("_tasks".into(), task()?);
            ("update_task", Value::Object(fields))
        }
        "to_list" => ("update_task", json!({ "_tasks": task()?, "list": list_name(&doc)? })),
        "done" => ("set_task_done", json!({ "_tasks": task()?, "done": op.get("done").and_then(Value::as_bool).unwrap_or(true) })),
        "working" => ("set_current_task", json!({ "_tasks": task()?, "working": op.get("on").and_then(Value::as_bool).unwrap_or(true) })),
        "move" => {
            // The page says where the task should sit among its list's open tasks (0 is the top).
            let id = op.get("id").and_then(Value::as_u64).ok_or("That task is missing.")?;
            let list = doc.tasks.iter().find(|t| t.id == id && !t.done).map(|t| t.list.clone()).ok_or("That task is not open any more.")?;
            let open = mcp::split(&doc, &list).0;
            let first = mcp::numbers(&doc)[&open[0].id];
            let to = op.get("to").and_then(Value::as_u64).unwrap_or(0).min(open.len() as u64 - 1);
            ("move_task", json!({ "_tasks": [id], "to_number": first + to }))
        }
        "delete" => ("delete_task", json!({ "_tasks": task()? })),
        "add_list" => ("create_list", json!({ "name": text("name").unwrap_or("") })),
        "rename_list" => ("rename_list", json!({ "list": list_name(&doc)?, "new_name": text("name").unwrap_or("") })),
        "delete_list" => ("delete_list", json!({ "list": list_name(&doc)?, "delete_tasks": true })),
        other => return Err(format!("Unknown action \"{other}\".")),
    };
    mcp::change(&mut doc, tool, &args)?;
    shared.store.save(&doc).map_err(|e| format!("Could not save the tasks file: {e}"))?;
    Ok(state(&shared.store, &doc))
}

/// The app icon as a PNG, for the phone's home screen.
fn icon_png() -> Vec<u8> {
    const SIZE: u32 = 180;
    let rgba = crate::icon::rgba(SIZE);
    // One filter byte (0: none) before each row, on an opaque backdrop as iOS expects.
    let mut raw = Vec::with_capacity((SIZE * (SIZE * 3 + 1)) as usize);
    for row in rgba.chunks((SIZE * 4) as usize) {
        raw.push(0);
        for px in row.chunks(4) {
            let a = u32::from(px[3]);
            for (c, back) in px[..3].iter().zip([0x0Eu32, 0x10, 0x24]) {
                raw.push(((u32::from(*c) * a + back * (255 - a)) / 255) as u8);
            }
        }
    }
    // zlib container around uncompressed blocks: no compressor needed for one small picture.
    let mut zlib = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    while let Some(block) = blocks.next() {
        zlib.push(u8::from(blocks.peek().is_none()));
        zlib.extend_from_slice(&(block.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for byte in &raw {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = png.len();
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        let mut crc = !0u32;
        for byte in &png[start..] {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
            }
        }
        png.extend_from_slice(&(!crc).to_be_bytes());
    };
    let mut header = Vec::new();
    header.extend_from_slice(&SIZE.to_be_bytes());
    header.extend_from_slice(&SIZE.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bits, RGB
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &zlib);
    chunk(b"IEND", &[]);
    png
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{List, Task};

    fn shared(name: &str) -> (Shared, PathBuf) {
        let dir = std::env::temp_dir().join(format!("mytasks-web-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let task = |id, list: &str, order, title: &str| Task { id, list: list.into(), order, title: title.into(), ..Task::default() };
        let mut doc = Doc {
            lists: vec![List { id: "l1".into(), name: "Work".into() }, List { id: "l2".into(), name: "Home".into() }],
            tasks: vec![task(7, "l1", 0, "Call the bank"), task(3, "l1", 1, "Write report"), task(9, "l2", 0, "לקנות חלב")],
            ..Doc::default()
        };
        doc.normalize();
        Store::new(dir.clone()).save(&doc).unwrap();
        (Shared { store: Store::new(dir.clone()), code: None, misses: Mutex::new(Vec::new()), writing: Mutex::new(()), busy: AtomicUsize::new(0) }, dir)
    }

    fn ask(shared: &Shared, method: &str, path: &str, host: &str, ours: bool, body: Value) -> (String, Value) {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let request = Request { method: method.into(), path: path.into(), query: query.into(), host: host.into(), ours, code: String::new(), peer_local: true, body: body.to_string().into_bytes() };
        let (status, _, body) = respond(shared, &request);
        (status.to_string(), serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    const HOME: &str = "192.168.1.5:8765";

    #[test]
    fn typing_the_address_is_enough_but_other_web_pages_get_nothing() {
        let (shared, dir) = shared("open");
        let (status, state) = ask(&shared, "GET", "/api/state", HOME, true, Value::Null);
        assert!(status.starts_with("200"));
        assert_eq!(state["lists"][0]["open"][0]["title"], "Call the bank");
        assert_eq!(state["lists"][1]["open"][0]["title"], "לקנות חלב");
        // A page from another site cannot add our header, and a site name is not our address.
        assert!(ask(&shared, "POST", "/api/do", HOME, false, json!({ "op": "delete", "id": 7 })).0.starts_with("403"));
        assert!(ask(&shared, "GET", "/api/state", "tasks.example.com:8765", true, Value::Null).0.starts_with("403"));
        assert!(ask(&shared, "POST", "/api/do", "tasks.example.com", true, json!({ "op": "delete", "id": 7 })).0.starts_with("403"));
        assert_eq!(shared.store.peek().unwrap().tasks.len(), 3, "nothing was deleted");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn outside_the_home_needs_the_code() {
        let (mut shared, dir) = shared("outside");
        let from = |shared: &Shared, peer_local: bool, host: &str, code: &str| {
            let request = Request { method: "GET".into(), path: "/api/state".into(), query: String::new(), host: host.into(), ours: true, code: code.into(), peer_local, body: Vec::new() };
            respond(shared, &request).0.to_string()
        };
        // With no code set, nothing but the home network typed as a home address.
        assert!(from(&shared, false, "203.0.113.9:5989", "ABCDE23456").starts_with("403"));
        assert!(from(&shared, true, "203.0.113.9:5989", "").starts_with("403"));
        shared.code = Some("ABCDE23456".into());
        assert!(from(&shared, true, HOME, "").starts_with("200"), "at home there is still no code");
        assert!(from(&shared, false, "203.0.113.9:5989", "").starts_with("401"));
        assert!(from(&shared, false, "203.0.113.9:5989", "abcde-23456").starts_with("200"), "as typed from the panel");
        // Through a tunnel the device looks like this PC, but the address is a site's name.
        assert!(from(&shared, true, "my-tunnel.example.com", "").starts_with("401"));
        assert!(from(&shared, true, "my-tunnel.example.com", "ABCDE23456").starts_with("200"));
        // Guessing stops after a few wrong codes, even for the right one.
        for _ in 0..MAX_MISSES {
            assert!(from(&shared, false, "203.0.113.9:5989", "WRONG22222").starts_with("401"));
        }
        assert!(from(&shared, false, "203.0.113.9:5989", "ABCDE23456").starts_with("429"));
        assert!(from(&shared, true, HOME, "").starts_with("200"), "home is not locked out");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_code_is_kept_until_a_new_one_is_asked_for() {
        let dir = std::env::temp_dir().join(format!("mytasks-web-code-{}", std::process::id()));
        let first = code(&dir, false);
        assert_eq!(first.len(), 10);
        assert_eq!(code(&dir, false), first);
        assert_ne!(code(&dir, true), first);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_phone_can_add_edit_reorder_finish_and_delete() {
        let (shared, dir) = shared("do");
        let act = |body: Value| ask(&shared, "POST", "/api/do", HOME, true, body);
        let titles = |state: &Value, list: usize, part: &str| -> Vec<String> {
            state["lists"][list][part].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().to_string()).collect()
        };
        let (_, state) = act(json!({ "op": "add", "list": "l2", "title": "Fix the tap", "details": "kitchen" }));
        assert_eq!(titles(&state, 1, "open"), ["Fix the tap", "לקנות חלב"]);
        let new = state["lists"][1]["open"][0]["id"].as_u64().unwrap();
        let (_, state) = act(json!({ "op": "move", "id": new, "to": 5 }));
        assert_eq!(titles(&state, 1, "open"), ["לקנות חלב", "Fix the tap"], "past the end means the bottom");
        let (_, state) = act(json!({ "op": "move", "id": 3, "to": 0 }));
        assert_eq!(titles(&state, 0, "open"), ["Write report", "Call the bank"]);
        let (_, state) = act(json!({ "op": "edit", "id": 3, "title": "Write the report", "notes": "by Friday" }));
        assert_eq!(state["lists"][0]["open"][0]["notes"], "by Friday");
        assert_eq!(state["lists"][0]["open"][0]["title"], "Write the report");
        let (_, state) = act(json!({ "op": "working", "id": 3, "on": true }));
        assert_eq!(state["lists"][0]["open"][0]["working"], true);
        let (_, state) = act(json!({ "op": "done", "id": 3 }));
        assert_eq!(titles(&state, 0, "done"), ["Write the report"]);
        let (_, state) = act(json!({ "op": "done", "id": 3, "done": false }));
        assert_eq!(titles(&state, 0, "open"), ["Write the report", "Call the bank"]);
        let (_, state) = act(json!({ "op": "to_list", "id": 7, "list": "l2" }));
        assert_eq!(titles(&state, 1, "open"), ["Call the bank", "לקנות חלב", "Fix the tap"]);
        let (_, state) = act(json!({ "op": "delete", "id": new }));
        assert_eq!(titles(&state, 1, "open"), ["Call the bank", "לקנות חלב"]);
        assert!(act(json!({ "op": "delete", "id": new })).0.starts_with("400"));
        assert!(act(json!({ "op": "add", "list": "l1", "title": " " })).0.starts_with("400"));

        let (_, state) = act(json!({ "op": "add_list", "name": "Trips" }));
        assert_eq!(state["lists"][2]["name"], "Trips");
        let (_, state) = act(json!({ "op": "rename_list", "list": "l3", "name": "Travel" }));
        assert_eq!(state["lists"][2]["name"], "Travel");
        let (_, state) = act(json!({ "op": "delete_list", "list": "l2" }));
        assert_eq!(state["lists"].as_array().unwrap().len(), 2);

        // "Anything new?" is answered without sending the lists again.
        let v = state["v"].as_str().unwrap().to_string();
        assert_eq!(ask(&shared, "GET", &format!("/api/state?v={v}"), HOME, true, Value::Null).1, json!({ "same": true }));
        assert!(ask(&shared, "GET", "/api/state?v=old", "localhost:8765", true, Value::Null).1.get("lists").is_some());
        // The saved file is what the app will read.
        assert!(shared.store.peek().unwrap().tasks.iter().any(|t| t.title == "Write the report"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_the_home_network_is_answered() {
        let at = |s: &str| is_local(&s.parse().unwrap());
        assert!(at("192.168.1.20:5000") && at("10.0.0.7:1") && at("127.0.0.1:9") && at("172.16.4.4:2"));
        assert!(!at("8.8.8.8:53") && !at("172.32.0.1:80"));
    }

    /// Not a check: serves invented tasks for two minutes, to look at the page in a browser.
    /// `cargo test serve_invented_tasks -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn serve_invented_tasks() {
        let (_, dir) = shared("look");
        // MYTASKS_LOOK_FILE: a tasks file to serve in place of the three built-in tasks.
        if let Some(file) = std::env::var_os("MYTASKS_LOOK_FILE") {
            std::fs::copy(file, dir.join("tasks.json")).unwrap();
        }
        let phone = start(dir.clone()).unwrap();
        println!("LINK http://127.0.0.1:{}", phone.port);
        std::thread::sleep(Duration::from_secs(120));
        drop(phone);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_icon_is_a_png() {
        let png = icon_png();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && png.ends_with(&[0xAE, 0x42, 0x60, 0x82]));
    }
}
