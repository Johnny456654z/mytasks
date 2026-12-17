//! Windows integration: the tray icon and its menu, the global hotkey, and the bridge
//! that turns their callbacks into app messages.

use super::{Message, TITLE};
use crate::win;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use iced::event::{self, Event};
use iced::{keyboard, mouse, window};
use std::sync::{Arc, Mutex};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub(super) const MENU_OPEN: &str = "open";
pub(super) const MENU_AUTOSTART: &str = "autostart";
pub(super) const MENU_LITE: &str = "lite";
pub(super) const MENU_QUIT: &str = "quit";
pub(super) const MENU_PHONE: &str = "phone";
pub(super) const MENU_AGENT: &str = "agent";
pub(super) const MENU_AGENT_LIST: &str = "agent-list";

/// The tray icon and the menu items whose check marks the app reads.
/// Dropping it removes the icon.
pub(super) struct Tray {
    _icon: Option<TrayIcon>,
    pub autostart: CheckMenuItem,
    pub lite: CheckMenuItem,
    pub phone: CheckMenuItem,
}

/// Registers Ctrl+Alt+Space, or Ctrl+Alt+T if that combination is taken.
pub(super) fn register_hotkey(manager: &GlobalHotKeyManager) -> Option<&'static str> {
    [
        (HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space), "Ctrl+Alt+Space"),
        (HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyT), "Ctrl+Alt+T"),
    ]
    .into_iter()
    .find(|(hk, _)| manager.register(*hk).is_ok())
    .map(|(_, label)| label)
}

pub(super) fn build_tray(hotkey: &str, lite: bool, phone: bool) -> Tray {
    let open_label = if hotkey.is_empty() { "Open".to_string() } else { format!("Open    {hotkey}") };
    let open = MenuItem::with_id(MENU_OPEN, open_label, true, None);
    let autostart = CheckMenuItem::with_id(MENU_AUTOSTART, "Start with Windows", true, win::autostart_enabled(), None);
    let lite = CheckMenuItem::with_id(MENU_LITE, "Low-memory mode", true, lite, None);
    let phone = CheckMenuItem::with_id(MENU_PHONE, "Use from phone (home Wi-Fi)", true, phone, None);
    let agent = MenuItem::with_id(MENU_AGENT, "Copy AI agent setup (MCP), all lists", true, None);
    let agent_list = MenuItem::with_id(MENU_AGENT_LIST, "Copy AI agent setup (MCP), open list only", true, None);
    let quit = MenuItem::with_id(MENU_QUIT, "Quit", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[&open, &PredefinedMenuItem::separator(), &autostart, &lite, &PredefinedMenuItem::separator(), &phone, &PredefinedMenuItem::separator(), &agent, &agent_list, &PredefinedMenuItem::separator(), &quit]);
    let icon = tray_icon::Icon::from_rgba(crate::icon::rgba(32), 32, 32).ok().and_then(|icon| {
        TrayIconBuilder::new()
            .with_tooltip(TITLE)
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()
    });
    Tray { _icon: icon, autostart, lite, phone }
}

/// Bridges the hotkey and tray callbacks (which fire on the UI thread's message loop)
/// into iced messages.
pub(super) fn events() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(16, async |output| {
        let out = Arc::new(Mutex::new(output));
        let send = move |m: Message| {
            if let Ok(mut o) = out.lock() {
                let _ = o.try_send(m);
            }
        };
        let s = send.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed {
                s(Message::Hotkey);
            }
        }));
        let s = send.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                s(Message::TrayClick);
            }
        }));
        // Watches the tasks file so changes made by an AI agent show up while the app is
        // open. One file-status call a second; the app decides whether the change is its own.
        let s = send.clone();
        std::thread::spawn(move || {
            let store = crate::store::Store::new(crate::data_dir());
            let mut last = store.signature();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let now = store.signature();
                if now != last {
                    last = now;
                    s(Message::FileChanged);
                }
            }
        });
        let s = send;
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| s(Message::Menu(e.id.0.clone())))));
        iced::futures::future::pending::<()>().await;
    })
}

pub(super) fn on_event(event: Event, status: event::Status, _: window::Id) -> Option<Message> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            Some(Message::Key(key, modifiers, status == event::Status::Captured))
        }
        Event::Window(window::Event::Focused) => Some(Message::Focus(true)),
        Event::Window(window::Event::Unfocused) => Some(Message::Focus(false)),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Some(Message::PointerDown),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::PointerUp),
        _ => None,
    }
}

/// Cursor positions, listened to only while a task is being dragged.
pub(super) fn on_pointer_move(event: Event, _: event::Status, _: window::Id) -> Option<Message> {
    match event {
        Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::PointerAt(position)),
        _ => None,
    }
}
