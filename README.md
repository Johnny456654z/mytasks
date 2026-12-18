<div align="center">

<img src="docs/hero.png" alt="MyTasks: the main list, a task open for editing, and the built-in guide" width="100%">

# MyTasks

### Your to-do list, one hotkey away.

A native Windows task manager that opens in a blink, sits quietly in the tray,<br>
and ships as **a single 6.9 MB exe**. No installer, no account, no Electron.

<br>

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-MyTasks.exe-7c5cff?style=for-the-badge&logo=windows11&logoColor=white)](https://github.com/Johnny456654z/mytasks/releases/latest/download/MyTasks.exe)

[![Release](https://img.shields.io/github/v/release/Johnny456654z/mytasks?color=22d3ee&label=release)](https://github.com/Johnny456654z/mytasks/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Johnny456654z/mytasks/total?color=22d3ee)](https://github.com/Johnny456654z/mytasks/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/Johnny456654z/mytasks/ci.yml?branch=main&label=build)](https://github.com/Johnny456654z/mytasks/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/built_with-Rust-dea584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![License](https://img.shields.io/github/license/Johnny456654z/mytasks?color=34d399)](LICENSE)

[Download](#-download) · [Features](#-features) · [Shortcuts](#%EF%B8%8F-keyboard-shortcuts) · [AI agents](#-connect-an-ai-agent) · [Performance](#-performance) · [FAQ](#-faq) · [Build from source](#%EF%B8%8F-build-from-source)

</div>

<br>

## 🚀 Download

**[⬇ Download MyTasks.exe](https://github.com/Johnny456654z/mytasks/releases/latest/download/MyTasks.exe)** and run it. That is the entire setup.

- One file. Keep it on the desktop, in a folder, or on a USB stick.
- Nothing else is installed, and no other files appear next to it.
- Works on Windows 10 and 11 (64-bit).

> [!NOTE]
> The exe is not code-signed yet, so SmartScreen may say *"Windows protected your PC"* on first launch. Click **More info → Run anyway**. Prefer not to trust a binary? [Build it yourself](#%EF%B8%8F-build-from-source) in one command.

<br>

## ✨ Features

<table>
<tr>
<td width="50%" valign="top">

### ⚡ Capture in seconds
Press the global shortcut from any app, type the task, hit <kbd>Enter</kbd> twice. The shortcut is <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>, or <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>T</kbd> when another app already uses that one; the app shows which at the bottom of its window.

### ✅ Satisfying to finish
One click marks a task done. It fades into a **Done** section, the progress bar moves, and anything can be undone.

### 📝 Room for the details
Each task has a "what needs to be done" field and optional notes. Click a task to open it; changes save by themselves.

### 🎯 Know what you are on
Drag tasks into the order you want, and press **Start** on the tasks you are working on right now, as many as you like. Each stays marked until you stop or finish it.

</td>
<td width="50%" valign="top">

### 🗂 Several lists
Work, home, a side project. Each list has its own counter and progress, double-click its name to rename it, or delete it with the button next to the name (it asks first, and can be undone).

### 🌍 Write in any language
The interface is English, but your text follows its own direction. Hebrew and Arabic align right and read right-to-left; mixed lines just work.

### 🪶 Stays out of the way
Closing the window tucks it into the tray, where it uses about 2 MB of memory and no CPU.

### 📱 On your phone too
Turn on **Phone** and type the address it shows into the phone's browser: your lists open over your home Wi-Fi, where you can add, edit, finish and reorder tasks. [How it works](#-use-it-from-your-phone).

### 🤖 Readable by your AI agent
A built-in [MCP server](#-connect-an-ai-agent) lets an AI assistant read your lists, see what you are working on, and add or update tasks for you.

</td>
</tr>
</table>

<div align="center">
<img src="docs/demo.gif" alt="A short tour: the list, typing a new task, selecting, opening a task, and the guide" width="400">
</div>

<br>

## ⌨️ Keyboard shortcuts

| | |
| --- | --- |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd> | Open MyTasks from anywhere (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>T</kbd> if another app already uses it) |
| <kbd>Enter</kbd> | Next field, then add the task |
| <kbd>↑</kbd> <kbd>↓</kbd> | Select a task |
| <kbd>Space</kbd> or <kbd>Ctrl</kbd>+<kbd>D</kbd> | Mark the selected task done |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | Open the selected task |
| <kbd>Ctrl</kbd>+<kbd>W</kbd> | Mark or unmark the selected task as being worked on |
| <kbd>Alt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> | Move the selected task up or down (or drag it with the mouse) |
| <kbd>Delete</kbd> | Delete the selected task |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Undo |
| <kbd>Ctrl</kbd>+<kbd>N</kbd> | Jump to the new-task box |
| <kbd>Esc</kbd> | Close what is open, then hide the window |

<br>

## 🤖 Connect an AI agent

MyTasks includes a [Model Context Protocol](https://modelcontextprotocol.io) server, so any MCP-capable AI app can read your tasks and manage them for you. Changes an agent makes appear in the open app within a second.

1. Right-click the tray icon and choose **Copy AI agent setup (MCP), all lists**.
2. Paste it to your AI agent. What you copied holds the settings and a short guide written for the agent: how to connect, how your tasks are numbered, and how to behave (finish instead of delete, change only what you asked for). To set it up by hand instead, put the settings block into your AI app's MCP settings. It looks like this, with the path to your copy of the exe:

```json
{
  "mcpServers": {
    "mytasks": {
      "command": "C:\\Users\\you\\Desktop\\MyTasks.exe",
      "args": ["--mcp"]
    }
  }
}
```

The agent gets these tools:

| Tool | What it does |
| :-- | :-- |
| `get_tasks` | Reads every list with its open tasks (in your order) and finished tasks. Can be narrowed to one list, or to open / done only. |
| `get_current_task` | Reads the tasks you marked as being worked on right now. |
| `get_lists` | Lists your lists with their task counts, and which one is open in the app. |
| `search_tasks` | Finds tasks whose title, details or notes contain some text. |
| `add_task` | Adds a task to a list, at the top or the bottom. |
| `add_tasks` | Adds several tasks in one go, in the order given. |
| `update_task` | Changes a task's title, details or notes, or moves it to another list. |
| `set_task_done` | Marks one or several tasks done, or reopens them. |
| `set_current_task` | Sets or clears a task's "working on it" mark. |
| `move_task` | Moves a task to another position in its list, or to its top or bottom. |
| `delete_task` | Deletes one or several tasks. |
| `create_list` | Creates a new list. |
| `rename_list` | Renames a list. |
| `delete_list` | Deletes a list. One that still has tasks is only deleted when the agent says so explicitly. |

- **Numbers follow your order:** the agent sees your tasks as #1, #2, #3… from the top of the list, and the numbers shift when the order changes. A task's id is that same number; there are no other ids. A number it uses always means the task it last saw under it, even if you reordered in the meantime.
- **One list only:** in the tray menu choose **Copy AI agent setup (MCP), open list only**, or add `"--list", "List name"` to `args` yourself. That agent then sees and changes only that list; your other lists do not exist for it. Repeat `--list` for more than one.
- **Read-only mode:** add `"--read-only"` to `args` and the agent can look but not change anything.
- **Safety net:** before an agent's first change in a session, the file is copied to `tasks.json.before-agent.bak` next to it.
- **Updates:** when `MyTasks.exe` is replaced by a newer build, open agent connections close by themselves within a few seconds, so no old build keeps running. Reconnect in your AI app to get the new one.
- The server runs only while the AI app is using it, works on `tasks.json` on your PC, and opens no network connection.

<br>

## 📱 Use it from your phone

MyTasks can serve your lists to a phone on the same Wi-Fi. Nothing goes through the internet and there is nothing to install on the phone.

1. In MyTasks click **Phone** at the top (or right-click the tray icon and choose **Use from phone (home Wi-Fi)**), then **Turn on**.
2. The first time, Windows asks you to approve letting phones on your home network reach MyTasks. Choose **Yes**.
3. Type the address MyTasks shows (something like `192.168.1.20:8765`) into Safari or any other browser on the phone. There is no code or password.
4. On an iPhone, **Share → Add to Home Screen** keeps it as an app icon.

From the phone you can switch lists, add tasks, edit the name, details and notes, mark what you are working on, finish, reorder, move between lists and delete. Changes show up in the app on the PC within a second, and the other way round.

Good to know:

- It is off until you turn it on, and it works only while MyTasks is running on the PC.
- Only devices on your home network are answered, and the Windows Firewall permission covers only MyTasks, that one port, and private networks. If Windows lists your network as Public, switch it to Private.
- There is no password: anyone on your Wi-Fi who types the address can see and change your tasks. Use it on Wi-Fi you trust.
- **Turn off** stops it; the Phone panel then offers to remove the Windows permission too.

<br>

## 📊 Performance

MyTasks is drawn natively on the GPU. There is no browser engine inside it.

| | MyTasks |
| :-- | :-- |
| 📦 Download | **6.9 MB**, one file |
| ⏱ Window on screen | **~0.13 s** after launch |
| 💤 Memory while in the tray | **~2 MB** |
| 🖥 Memory with the window open | ~125 MB on the GPU, or **~28 MB** in low-memory mode |
| 🔋 CPU while idle | **0%** |

<sub>Measured on one Windows 11 desktop (Direct3D 12). Your numbers will vary with hardware and drivers.</sub>

**Low-memory mode** (right-click the tray icon) draws on the CPU instead. It cuts memory with the window open to roughly a quarter, in exchange for less fluid scrolling on long lists.

<br>

## 🔒 Your data stays yours

- Everything lives in one readable file: `%APPDATA%\MyTasks\tasks.json`
- No account, no sync, no telemetry. The app never connects to the internet.
- The only network feature is [phone access](#-use-it-from-your-phone), which is off until you turn it on and stays inside your home network.
- A backup (`tasks.json.bak`) is refreshed every time the app starts.
- Moving to a new PC is copying that one file.

<br>

## ❓ FAQ

<details>
<summary><b>How do I make it start with Windows?</b></summary>
<br>
Right-click the tray icon and tick <b>Start with Windows</b>. It is off by default, and ticking it is the only time the app touches the registry.
</details>

<details>
<summary><b>I closed the window. Where did it go?</b></summary>
<br>
The ✕ button hides MyTasks in the tray, next to the clock, so the hotkey can bring it back instantly. To quit for real, right-click the tray icon and choose <b>Quit</b>.
</details>

<details>
<summary><b>Can I use it from my phone?</b></summary>
<br>
Yes, on your home Wi-Fi. Click <b>Phone</b>, turn it on, and type the address it shows into the phone's browser. See <a href="#-use-it-from-your-phone">Use it from your phone</a>.
</details>

<details>
<summary><b>The page will not load on my phone.</b></summary>
<br>
Check three things: MyTasks is running on the PC, the phone is on the same Wi-Fi (not mobile data or a guest network), and the Phone panel does not say Windows is blocking phones. If it does, click <b>Allow in Windows</b> and choose Yes.
</details>

<details>
<summary><b>How do I uninstall it?</b></summary>
<br>
Quit from the tray, delete <code>MyTasks.exe</code>, and delete the <code>%APPDATA%\MyTasks</code> folder if you no longer want your tasks. If you ever turned on phone access, first turn it off and click <b>Remove Windows permission</b> in the Phone panel. That is everything.
</details>

<details>
<summary><b>Can I change the interface language?</b></summary>
<br>
The interface is English only. Your tasks, notes and list names can be in any language, including right-to-left ones.
</details>

<details>
<summary><b>Does it run on macOS or Linux?</b></summary>
<br>
Not today. The tray, hotkey and startup integration are written for Windows.
</details>

<br>

## 🛠️ Build from source

Requires [Rust](https://rustup.rs) (stable, MSVC toolchain) and the Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/Johnny456654z/mytasks.git
cd mytasks
cargo build --release      # -> target\release\mytasks.exe
cargo test
```

<details>
<summary><b>Project layout</b></summary>
<br>

| Path | What is there |
| --- | --- |
| `src/main.rs` | Startup, window settings, renderer choice, data folder |
| `src/app/mod.rs` | State, messages and update logic |
| `src/app/view.rs` | Everything drawn on screen |
| `src/app/platform.rs` | Tray icon, tray menu and global hotkey |
| `src/store.rs` | Task model and atomic saving to `tasks.json` |
| `src/mcp.rs` | The MCP server for AI agents (`MyTasks.exe --mcp`) |
| `src/web.rs` | Phone access: the small web server for the home network |
| `src/web/index.html` | The page a phone sees |
| `src/theme.rs` | Palette and widget styles |
| `src/win.rs` | The few direct Windows calls: single instance, autostart, memory trim, the firewall permission for phone access |
| `vendor/` | Three patched [iced](https://github.com/iced-rs/iced) crates, see [`vendor/README.md`](vendor/README.md) |

</details>

<details>
<summary><b>Tech stack</b></summary>
<br>

- **[iced](https://github.com/iced-rs/iced)** for the interface, rendered with wgpu on Direct3D 12 (tiny-skia on the CPU in low-memory mode)
- **[tray-icon](https://github.com/tauri-apps/tray-icon)** and **[global-hotkey](https://github.com/tauri-apps/global-hotkey)** for the tray and the system-wide shortcut
- **serde** for the JSON file
- The C runtime is linked statically, so the exe depends only on DLLs that ship with Windows

</details>

<details>
<summary><b>Cutting a release</b></summary>
<br>
Push a tag such as <code>v1.1.0</code>. The release workflow builds <code>MyTasks.exe</code> and publishes it on the Releases page.
</details>

<br>

## 🤝 Contributing

Bug reports and ideas are welcome in [Issues](https://github.com/Johnny456654z/mytasks/issues). For code changes, please run `cargo test` and `cargo clippy` before opening a pull request.

## 📄 License

[MIT](LICENSE). The vendored iced crates are MIT-licensed by their authors ([`vendor/LICENSE-iced`](vendor/LICENSE-iced)).

<div align="center">
<br>
<sub>Built with Rust 🦀</sub>
</div>
