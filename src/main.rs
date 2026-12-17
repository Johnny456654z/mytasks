#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod icon;
mod mcp;
mod store;
mod theme;
mod web;
mod win;

use iced::window::settings::platform::CornerPreference;
use iced::window::settings::PlatformSpecific;
use iced::window;
use iced::{Size, Theme};
use std::path::PathBuf;

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Where tasks.json lives: `%APPDATA%\MyTasks`, so the exe is the only file the user
/// handles. Tasks saved beside the exe by earlier versions are copied over once.
/// Dev builds (feature "devshot") keep their data beside the exe, away from the real app's.
pub fn data_dir() -> PathBuf {
    if cfg!(feature = "devshot") {
        return exe_dir();
    }
    let Some(dir) = std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("MyTasks")) else {
        return exe_dir();
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return exe_dir();
    }
    let (old, new) = (exe_dir().join("tasks.json"), dir.join("tasks.json"));
    if old.exists() && !new.exists() && std::fs::copy(&old, &new).is_err() {
        // Never start empty while the old tasks are still readable where they were.
        return exe_dir();
    }
    dir
}

fn main() {
    // `MyTasks.exe --mcp` is the connection for AI agents (add `--read-only` to forbid
    // changes, `--list` to open only some lists): no window, and it runs beside the app.
    if std::env::args().any(|a| a == "--mcp") {
        let read_only = std::env::args().any(|a| a == "--read-only");
        mcp::quit_when_replaced();
        // `--list "Name"` (repeatable) limits the connection to those lists.
        let args: Vec<String> = std::env::args().collect();
        let mut lists: Vec<String> = args.windows(2).filter(|pair| pair[0] == "--list").map(|pair| pair[1].clone()).collect();
        if lists.is_empty() && args.iter().any(|a| a == "--list") {
            // `--list` without a name must not open every list: no list is named "".
            lists.push(String::new());
        }
        mcp::serve(&mcp::Server::new(store::Store::new(data_dir()), read_only, lists));
        return;
    }
    // A second launch just brings the running window forward.
    // Dev builds (feature "devshot") may run beside the real app for testing.
    if !cfg!(feature = "devshot") && win::another_instance_running() {
        win::focus_existing(app::TITLE);
        return;
    }
    let start_hidden = std::env::args().any(|a| a == "--hidden");

    // The GPU renderer is smooth but costs about 100 MB of RAM. Low-memory mode (tray menu)
    // draws on the CPU instead. If the GPU can't be used, iced falls back to the CPU by itself.
    if store::Store::new(data_dir()).lite_mode() {
        theme::set_lite(true);
        // SAFETY: no other thread exists yet.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") };
    } else if std::env::var_os("WGPU_BACKEND").is_none() {
        // Direct3D 12 measured about 30 MB lighter than Vulkan here.
        // SAFETY: as above.
        unsafe { std::env::set_var("WGPU_BACKEND", "dx12") };
    }

    let settings = window::Settings {
        size: Size::new(480.0, 700.0),
        min_size: Some(Size::new(360.0, 460.0)),
        position: window::Position::Centered,
        decorations: false,
        visible: !start_hidden,
        icon: window::icon::from_rgba(icon::rgba(64), 64, 64).ok(),
        exit_on_close_request: false,
        platform_specific: PlatformSpecific {
            undecorated_shadow: true,
            corner_preference: CornerPreference::Round,
            ..PlatformSpecific::default()
        },
        ..window::Settings::default()
    };

    let result = iced::application(move || app::App::new(start_hidden), app::App::update, app::App::view)
        .title(|_: &app::App| app::TITLE.to_string())
        .theme(|_: &app::App| -> Theme { theme::theme() })
        .subscription(app::App::subscription)
        .default_font(theme::FONT)
        .window(settings)
        .run();

    if let Err(e) = result {
        let msg = format!("MyTasks could not start:\n{e}");
        let _ = std::fs::write(data_dir().join("mytasks.log"), &msg);
        win::error_box(app::TITLE, &msg);
    }
}
