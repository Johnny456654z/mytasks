<div align="center">

<img src="docs/hero-phone.png" alt="MyTasks on the desktop, the panel that connects an AI agent, and the same list on a phone" width="100%">

# MyTasks

**A fast, native to-do list for Windows.**<br>
Capture a task with one hotkey. Use it from the tray, from your phone, or through your AI agent.

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-MyTasks.exe-7c5cff?style=for-the-badge&logo=windows11&logoColor=white)](https://github.com/Johnny456654z/mytasks/releases/latest/download/MyTasks.exe)

[![Release](https://img.shields.io/github/v/release/Johnny456654z/mytasks?color=22d3ee&label=release)](https://github.com/Johnny456654z/mytasks/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Johnny456654z/mytasks/total?color=22d3ee)](https://github.com/Johnny456654z/mytasks/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/Johnny456654z/mytasks/ci.yml?branch=main&label=build)](https://github.com/Johnny456654z/mytasks/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/built_with-Rust-dea584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![License](https://img.shields.io/github/license/Johnny456654z/mytasks?color=34d399)](LICENSE)

[Install](#install) · [AI agents](#connect-an-ai-agent) · [Phone](#use-it-from-your-phone) · [Shortcuts](#keyboard-shortcuts) · [Performance](#performance) · [FAQ](#faq) · [Build](#build-from-source)

</div>

<br>

## Why MyTasks

<table>
<tr>
<td width="33%" valign="top"><b>⚡ Instant capture</b><br>A global hotkey opens the window from any app. Type, press <kbd>Enter</kbd> twice, and it is saved.</td>
<td width="33%" valign="top"><b>🤖 Works with AI agents</b><br>A built-in MCP server lets your AI assistant read and manage the lists you choose.</td>
<td width="33%" valign="top"><b>📱 On your phone</b><br>Open your lists in any phone browser, at home or away. Nothing to install.</td>
</tr>
<tr>
<td valign="top"><b>🪶 Tiny and native</b><br>One 7 MB exe, drawn on the GPU. About 2 MB of memory while it waits in the tray.</td>
<td valign="top"><b>🌍 Any language</b><br>Right-to-left text such as Hebrew and Arabic is aligned and edited correctly.</td>
<td valign="top"><b>🔒 Private by design</b><br>Your tasks stay in one file on your PC. No account, no sync, no telemetry.</td>
</tr>
</table>

<br>

## The app

<table>
<tr>
<td width="50%" align="center"><img src="docs/desktop.png" alt="The main list: five open tasks, one marked as being worked on, three finished ones below" width="100%"></td>
<td width="50%" align="center"><img src="docs/task.png" alt="A task opened: name, what needs to be done, and notes" width="100%"></td>
</tr>
<tr>
<td align="center"><b>Your list, in your order</b><br>Drag to reorder, mark what you are working on, and finish with one click. Done tasks move to the bottom.</td>
<td align="center"><b>Details when you need them</b><br>Every task has room for a description and notes. Changes save automatically.</td>
</tr>
</table>

<div align="center">
<img src="docs/demo.gif" alt="A short tour: typing a new task, selecting, opening a task, and the guide" width="400">
</div>

<br>

## Connect an AI agent

MyTasks includes a [Model Context Protocol](https://modelcontextprotocol.io) (MCP) server. Any MCP-capable AI app can read your lists and add, edit, complete and reorder tasks on your behalf. Changes appear in the app within a second.

<div align="center">
<img src="docs/agent.png" alt="An illustration: you ask your AI agent to add a task and say what you are working on, and the task appears at the top of the list in MyTasks" width="100%">
</div>

<br>

<table>
<tr>
<td width="50%" align="center"><img src="docs/agent-setup.png" alt="The Connect an AI agent panel: every list with a tick, a read-only switch, and Copy setup" width="100%"></td>
<td width="50%" valign="middle">

**Set up in three steps**

1. Click **AI agent** at the top of the window, or in the tray menu.
2. Tick the lists the agent may access, and choose **Read and change** or **Read only**.
3. Click **Copy setup** and paste it to your agent.

What you paste contains the connection settings and a guide written for the agent, so it knows how your tasks are numbered and how to behave.

</td>
</tr>
</table>

| | |
| :-- | :-- |
| **Scoped access** | An agent limited to chosen lists cannot see the others, and cannot add, rename or delete lists. |
| **Read-only mode** | The agent can read your tasks but cannot change anything. |
| **Safety backup** | Before an agent's first change in a session, your tasks are copied to `tasks.json.before-agent.bak`. |
| **Local only** | The server runs on your PC, only while the AI app is using it, and opens no network connection. |

<details>
<summary><b>Manual setup and the full tool reference</b></summary>
<br>

MyTasks includes a [Model Context Protocol](https://modelcontextprotocol.io) server, so any MCP-capable AI app can read your tasks and manage them for you. Changes an agent makes appear in the open app within a second.

1. Click **AI agent** at the top of the window (or right-click the tray icon and choose **Connect an AI agent (MCP)...**), tick the lists the agent may see, and click **Copy setup**.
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
- **Only some lists:** tick them in the **AI agent** panel, or add `"--list", "List name"` to `args` yourself. That agent then sees and changes only those lists; your other lists do not exist for it. Repeat `--list` for more than one.
- **Read-only mode:** choose **Read only** in the panel, or add `"--read-only"` to `args`, and the agent can look but not change anything.
- **Safety net:** before an agent's first change in a session, the file is copied to `tasks.json.before-agent.bak` next to it.
- **Updates:** when `MyTasks.exe` is replaced by a newer build, open agent connections close by themselves within a few seconds, so no old build keeps running. Reconnect in your AI app to get the new one.
- The server runs only while the AI app is using it, works on `tasks.json` on your PC, and opens no network connection.

</details>

<br>

## Use it from your phone

Turn on phone access and MyTasks serves your lists to any browser. There is no app to install and no account to create.

<table>
<tr>
<td width="34%" align="center"><img src="docs/phone-setup.png" alt="The Phone panel showing the address to type and the code for use away from home" width="100%"></td>
<td width="33%" align="center"><img src="docs/phone.png" alt="The same list in a phone's browser" width="92%"></td>
<td width="33%" align="center"><img src="docs/phone-code.png" alt="The phone page asking for the code when opened away from home" width="92%"></td>
</tr>
<tr>
<td align="center"><b>1. Turn it on</b><br>Click <b>Phone</b>, then <b>Turn on</b>. Approve the Windows prompt once.</td>
<td align="center"><b>2. Open the address</b><br>Type the address shown into your phone's browser. At home, no code is needed.</td>
<td align="center"><b>3. Away from home</b><br>Enter the code shown in the Phone panel. The phone remembers it.</td>
</tr>
</table>

From the phone you can switch lists, add, edit, complete, reorder, move and delete tasks. On an iPhone, **Share → Add to Home Screen** adds it as an app icon.

### Access from outside your home

MyTasks listens on port **5989**. Whether it can be reached from the internet depends on your router.

| Router setup | Result |
| :-- | :-- |
| Default (no port forwarding) | Available on your home network only. |
| TCP port **5989** forwarded to your PC | Available from anywhere at `http://<your public address>:5989`, protected by the code. |

> [!IMPORTANT]
> - On your home network there is no password: anyone on your Wi-Fi who opens the address can view and change your tasks.
> - From outside, the code is always required. Ten wrong attempts lock outside access for ten minutes, and **New code** signs out every device that has the old one.
> - The connection is plain HTTP and is not encrypted. Avoid using it over public Wi-Fi.
> - Phone access is off until you turn it on, and works only while MyTasks is running.

<br>

## Install

**[Download MyTasks.exe](https://github.com/Johnny456654z/mytasks/releases/latest/download/MyTasks.exe)** and run it. There is no installer.

- A single portable file. Keep it anywhere, including a USB drive.
- Windows 10 and 11, 64-bit.
- To remove it, delete the file. See the [FAQ](#faq) for a complete uninstall.

> [!NOTE]
> The exe is not code-signed yet, so SmartScreen may show *"Windows protected your PC"* on first launch. Click **More info → Run anyway**, or [build it from source](#build-from-source).

<br>

## Keyboard shortcuts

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

## Performance

MyTasks is drawn natively on the GPU. There is no browser engine inside it.

| | |
| :-- | :-- |
| Download size | **7 MB**, one file |
| Window on screen | **~0.13 s** after launch |
| Memory in the tray | **~2 MB** |
| Memory with the window open | ~125 MB on the GPU, or **~28 MB** in low-memory mode |
| CPU while idle | **0%** |

<sub>Measured on one Windows 11 desktop (Direct3D 12). Results vary with hardware and drivers.</sub>

**Low-memory mode** (right-click the tray icon) draws on the CPU instead. It uses about a quarter of the memory with the window open, in exchange for less fluid scrolling on large lists.

<br>

## Privacy

- Everything is stored in one readable file: `%APPDATA%\MyTasks\tasks.json`.
- No account, no sync, no telemetry. The app does not contact the internet.
- The only network feature is [phone access](#use-it-from-your-phone), which is off by default.
- A backup (`tasks.json.bak`) is refreshed every time the app starts.
- Moving to a new PC means copying that one file.

<br>

## FAQ

<details>
<summary><b>I closed the window. Where did it go?</b></summary>
<br>
The ✕ button hides MyTasks in the tray, next to the clock, so the hotkey can bring it back instantly. To quit, right-click the tray icon and choose <b>Quit</b>.
</details>

<details>
<summary><b>How do I make it start with Windows?</b></summary>
<br>
Right-click the tray icon and tick <b>Start with Windows</b>. It is off by default, and ticking it is the only time the app writes to the registry.
</details>

<details>
<summary><b>The page does not load on my phone.</b></summary>
<br>
Check the following:
<ul>
<li>The address ends in <code>:5989</code> and starts with <code>http://</code>, not <code>https://</code>. Bookmarks from earlier versions may point to a different port.</li>
<li>MyTasks is running on the PC and phone access is on.</li>
<li>At home, the phone is on the same Wi-Fi as the PC, not on mobile data or a guest network.</li>
<li>The Phone panel does not say Windows is blocking phones. If it does, click <b>Allow in Windows</b>.</li>
<li>Away from home, your router forwards port 5989 to the PC and you are using your current public address.</li>
</ul>
</details>

<details>
<summary><b>Can I change the interface language?</b></summary>
<br>
The interface is English. Tasks, notes and list names can be in any language, including right-to-left ones.
</details>

<details>
<summary><b>Does it run on macOS or Linux?</b></summary>
<br>
Not currently. The tray, hotkey and startup integration are written for Windows.
</details>

<details>
<summary><b>How do I uninstall it completely?</b></summary>
<br>
Quit from the tray and delete <code>MyTasks.exe</code>. Delete the <code>%APPDATA%\MyTasks</code> folder if you no longer want your tasks. If you used phone access, turn it off first and click <b>Remove Windows permission</b> in the Phone panel.
</details>

<br>

## Build from source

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
| `src/web.rs` | Phone access: the small web server on port 5989, open at home and behind a code from outside |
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

## Contributing

Bug reports and ideas are welcome in [Issues](https://github.com/Johnny456654z/mytasks/issues). For code changes, please run `cargo test` and `cargo clippy` before opening a pull request.

## License

[MIT](LICENSE). The vendored iced crates are MIT-licensed by their authors ([`vendor/LICENSE-iced`](vendor/LICENSE-iced)).
