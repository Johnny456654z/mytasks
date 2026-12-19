<div align="center">

<img src="docs/hero-phone.png" alt="MyTasks on the desktop, the panel that connects an AI agent, and the same list on a phone" width="100%">

# MyTasks

### A to-do list for people who have tried every to-do app and kept the list anyway.

It lives in your tray, on your phone, and inside your AI agent.<br>
It weighs 7 MB. That is smaller than most photos of to-do lists.

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-MyTasks.exe-7c5cff?style=for-the-badge&logo=windows11&logoColor=white)](https://github.com/Johnny456654z/mytasks/releases/latest/download/MyTasks.exe)

[![Release](https://img.shields.io/github/v/release/Johnny456654z/mytasks?color=22d3ee&label=release)](https://github.com/Johnny456654z/mytasks/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Johnny456654z/mytasks/total?color=22d3ee)](https://github.com/Johnny456654z/mytasks/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/Johnny456654z/mytasks/ci.yml?branch=main&label=build)](https://github.com/Johnny456654z/mytasks/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/built_with-Rust-dea584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![License](https://img.shields.io/github/license/Johnny456654z/mytasks?color=34d399)](LICENSE)

</div>

<br>

## What it does, in one breath

You press a hotkey, a small dark window appears, you type the thing you are avoiding, you press <kbd>Enter</kbd> twice, the window goes away. Later you click a circle and the thing is gone. That is the whole product. Everything below is decoration.

<table>
<tr>
<td width="50%" align="center"><img src="docs/desktop.png" alt="The main list: five open tasks, one marked as being worked on, three finished ones below" width="100%"></td>
<td width="50%" align="center"><img src="docs/task.png" alt="A task opened: name, what needs to be done, and notes" width="100%"></td>
</tr>
<tr>
<td align="center"><b>The list.</b><br>Yours, in your order. Finished things sink to the bottom, where they can no longer hurt you.</td>
<td align="center"><b>The details.</b><br>Click a task to open it. Write the excuse in Notes. It saves by itself.</td>
</tr>
</table>

<div align="center">
<img src="docs/demo.gif" alt="A short tour: typing a new task, selecting, opening a task, and the guide" width="400">
<br>
<sub>Moving pictures, for those who do not trust still ones.</sub>
</div>

<br>

## 🤖 Your AI agent can nag you now

<div align="center">
<img src="docs/agent.png" alt="An illustration: you ask your AI agent to add a task and say what you are working on, and the task appears at the top of the list in MyTasks" width="100%">
<br>
<sub>An illustration. Your agent may be more polite. Or less.</sub>
</div>

<br>

MyTasks has a built-in [MCP](https://modelcontextprotocol.io) server. In human words: any AI app that speaks MCP can read your lists and add, edit, finish and reorder tasks for you. You say "add milk", it adds milk, the app shows milk a second later. Nobody had to open a window.

<table>
<tr>
<td width="50%" align="center"><img src="docs/agent-setup.png" alt="The Connect an AI agent panel: every list with a tick, a read-only switch, and Copy setup" width="100%"></td>
<td width="50%" align="center" valign="middle"><b>1. Click AI agent.</b><br>Top of the window, or the tray menu.<br><br><b>2. Tick the lists it may see.</b><br>All of them, or only the ones you are not ashamed of.<br><br><b>3. Copy setup. Paste it to your agent.</b><br>It carries the settings and a guide written for the agent, so you do not have to explain anything to a robot.</td>
</tr>
</table>

- **Trust issues?** Pick **Read only**. The agent may look, and that is all.
- **Secret list?** Leave it unticked. For that agent, it does not exist.
- **Agent went rogue?** Before its first change in a session, your tasks are copied to `tasks.json.before-agent.bak`.

<details>
<summary><b>The fine print: settings, all 14 tools, list limits, read-only mode</b></summary>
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

## 📱 Your phone gets it too

No app store. No account. No "sign in to continue". Your PC simply serves the list to your phone, like a very small, very loyal waiter.

<table>
<tr>
<td width="34%" align="center"><img src="docs/phone-setup.png" alt="The Phone panel showing the address to type and the code for use away from home" width="100%"></td>
<td width="33%" align="center"><img src="docs/phone.png" alt="The same list in a phone's browser" width="92%"></td>
<td width="33%" align="center"><img src="docs/phone-code.png" alt="The phone page asking for the code when opened away from home" width="92%"></td>
</tr>
<tr>
<td align="center"><b>1. Click Phone, then Turn on.</b><br>Windows asks if you are sure. You are. Once.</td>
<td align="center"><b>2. Type the address on your phone.</b><br>At home that is it. No code, nothing to install.</td>
<td align="center"><b>3. Away from home?</b><br>It asks for the code from the Phone panel.</td>
</tr>
</table>

From the phone you can add, edit, finish, reorder and delete. The PC shows it within a second. On an iPhone, **Share → Add to Home Screen** and it sits there with an icon, pretending to be a real app.

### 🌍 The "away from home" part, honestly

MyTasks always listens on port **5989**. Whether the outside world can reach it is up to your router, not us.

| You... | Then... |
| :-- | :-- |
| leave the router alone | it works at home only. The internet never hears about your tasks. |
| forward TCP port **5989** to your PC | it works from anywhere: open `http://` + your home's public address + `:5989`, enter the code. |

- At home: no code, ever. Away: code, always.
- Ten wrong codes and it sulks for ten minutes. **New code** kicks out every device that knew the old one.
- The outside connection is plain HTTP, not encrypted. Fine on mobile data, a bad idea on airport Wi-Fi.
- Home internet addresses change now and then. If it stops loading away from home, that is the first suspect.
- At home there is no password at all, so anyone on your Wi-Fi who types the address can read your list and judge you.

<br>

## 🚀 Get it

**[⬇ Download MyTasks.exe](https://github.com/Johnny456654z/mytasks/releases/latest/download/MyTasks.exe)** and double-click it. That was the installation. You may sit back down.

| 📦 Size | ⏱ Opens in | 💤 In the tray | 🔋 Idle CPU | 🔒 Your data |
| :-: | :-: | :-: | :-: | :-: |
| **7 MB**, one file | **~0.13 s** | **~2 MB** of memory | **0%** | one file on your PC |

<sub>Measured on one Windows 11 desktop. Your computer may be faster, slower, or a laptop.</sub>

> [!NOTE]
> The exe is not code-signed yet, so SmartScreen may say *"Windows protected your PC"* on first launch. Click **More info → Run anyway**. Prefer not to trust a binary? [Build it yourself](#smaller-things-that-are-still-nice) in one command.

<br>

## Smaller things that are still nice

- **Any language, any direction.** Hebrew and Arabic align right and read right-to-left; mixed lines sort themselves out. The buttons stay in English, they are shy.
- **Several lists.** Work, home, the side project that will definitely ship. Double-click a name to rename it.
- **"Working on it".** Press **Start** on the tasks you are actually doing. As many as you dare.
- **Undo.** <kbd>Ctrl</kbd>+<kbd>Z</kbd>, including for the list you just deleted in a moment of clarity.
- **Low-memory mode.** Right-click the tray icon. About 28 MB with the window open, in place of about 125 MB on the GPU.
- **No cloud.** Everything is in `%APPDATA%\MyTasks\tasks.json`, with a backup refreshed at every start. No account, no sync, no telemetry. The app never contacts the internet on its own.

<details>
<summary><b>⌨️ Keyboard shortcuts, for people who think the mouse is a detour</b></summary>
<br>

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

</details>

<details>
<summary><b>🛠️ Build it yourself, because you read the word "exe" and flinched</b></summary>
<br>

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

</details>

<br>

## ❓ Questions people ask, and one nobody asked

<details>
<summary><b>I closed the window. Where did it go?</b></summary>
<br>
Nowhere. The ✕ button tucks MyTasks into the tray, next to the clock, so the hotkey can bring it back instantly. To really quit, right-click the tray icon and choose <b>Quit</b>. It will not take it personally.
</details>

<details>
<summary><b>How do I make it start with Windows?</b></summary>
<br>
Right-click the tray icon and tick <b>Start with Windows</b>. It is off by default, and ticking it is the only time the app touches the registry.
</details>

<details>
<summary><b>Can I use it from my phone?</b></summary>
<br>
Yes. Click <b>Phone</b>, turn it on, and type the address it shows into the phone's browser. At home there is no code; with port 5989 forwarded on your router it also works from anywhere, with a code. See <a href="#-your-phone-gets-it-too">Your phone gets it too</a>.
</details>

<details>
<summary><b>The page will not load on my phone.</b></summary>
<br>
The usual suspects, in order of how often they did it:
<ul>
<li>The address is old. It must end in <code>:5989</code>. Bookmarks and Home Screen icons from earlier versions point at ports that no longer answer.</li>
<li>The browser added an <code>s</code>. It must start with <code>http://</code>, not <code>https://</code>.</li>
<li>The phone is not on your home Wi-Fi (mobile data and guest networks do not count as home).</li>
<li>MyTasks is not running on the PC.</li>
<li>The Phone panel says Windows is blocking phones. Click <b>Allow in Windows</b>, then Yes.</li>
<li>You are away from home and the router does not forward port 5989, or your home's public address changed.</li>
</ul>
</details>

<details>
<summary><b>How do I connect my AI agent?</b></summary>
<br>
Click <b>AI agent</b>, tick the lists, click <b>Copy setup</b>, paste it to the agent. See <a href="#-your-ai-agent-can-nag-you-now">Your AI agent can nag you now</a>.
</details>

<details>
<summary><b>Windows says it protected my PC. From a to-do list?</b></summary>
<br>
The exe is not code-signed yet, so SmartScreen gets nervous on first launch. Click <b>More info → Run anyway</b>, or build it from source and trust nobody.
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

<details>
<summary><b>How do I uninstall it?</b></summary>
<br>
Quit from the tray, delete <code>MyTasks.exe</code>, and delete the <code>%APPDATA%\MyTasks</code> folder if you no longer want your tasks. If you ever turned on phone access, first turn it off and click <b>Remove Windows permission</b> in the Phone panel. That is everything. No leftovers, no hard feelings.
</details>

<details>
<summary><b>Will this app make me productive?</b></summary>
<br>
No. It will make your list fast, pretty and available everywhere. The doing is still on you. Sorry.
</details>

<br>

## 🤝 Contributing

Bug reports and ideas are welcome in [Issues](https://github.com/Johnny456654z/mytasks/issues). For code changes, please run `cargo test` and `cargo clippy` before opening a pull request.

## 📄 License

[MIT](LICENSE). The vendored iced crates are MIT-licensed by their authors ([`vendor/LICENSE-iced`](vendor/LICENSE-iced)).

<div align="center">
<br>
<sub>Built with Rust 🦀 and a suspicious number of unfinished tasks.</sub>
</div>
