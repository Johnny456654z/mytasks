//! "Aurora" palette: deep space background, violet → cyan gradients, glass cards and soft glows.

use iced::gradient::Linear;
use iced::widget::{button, container, progress_bar, text_editor, text_input};
use iced::{Background, Border, Color, Font, Gradient, Radians, Shadow, Theme, Vector, color, font};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};

pub const SPACE_TOP: Color = color!(0x17123A);
pub const SPACE_MID: Color = color!(0x0E1024);
pub const SPACE_LOW: Color = color!(0x0B1A2E);
pub const SURFACE: Color = color!(0x1A1C3A);
pub const PAPER: Color = color!(0xF5F4FF);
pub const MUTED: Color = color!(0xB4B2D6);
pub const DIM: Color = color!(0x8481AE);
pub const VIOLET: Color = color!(0x8B5CF6);
pub const INDIGO: Color = color!(0x6366F1);
pub const CYAN: Color = color!(0x22D3EE);
pub const PINK: Color = color!(0xEC4899);
pub const MINT: Color = color!(0x34D399);
pub const ROSE: Color = color!(0xF87171);

pub const FONT: Font = Font::with_name("Segoe UI");
pub const SEMIBOLD: Font = Font { weight: font::Weight::Semibold, ..FONT };
pub const BOLD: Font = Font { weight: font::Weight::Bold, ..FONT };

pub fn theme() -> Theme {
    Theme::custom(
        "Aurora".to_string(),
        iced::theme::Palette {
            background: SPACE_MID,
            text: PAPER,
            primary: VIOLET,
            success: MINT,
            warning: CYAN,
            danger: ROSE,
        },
    )
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}

/// The background lightened by `a`. Opaque on purpose: translucent white blends differently
/// on the GPU and CPU renderers, and opaque fills are cheaper to draw.
fn white(a: f32) -> Color {
    mix(color!(0x12132C), Color::WHITE, a)
}

/// Left-to-right violet → cyan gradient (angle in iced: 0 = up, PI/2 = right).
fn aurora(a: f32) -> Background {
    Background::Gradient(Gradient::Linear(
        Linear::new(Radians(PI / 2.0))
            .add_stop(0.0, alpha(VIOLET, a))
            .add_stop(0.55, alpha(INDIGO, a))
            .add_stop(1.0, alpha(CYAN, a)),
    ))
}

/// Low-memory mode draws on the CPU, where blurred glows and full-window gradients are
/// the expensive parts, so it skips them.
static LITE: AtomicBool = AtomicBool::new(false);

pub fn set_lite(on: bool) {
    LITE.store(on, Ordering::Relaxed);
}

fn lite() -> bool {
    LITE.load(Ordering::Relaxed)
}

/// Soft halo, only for layers that float above everything (toast, help panel). Anything
/// inside the page shows state with its border and fill instead: a halo there bleeds onto
/// the neighbours and gets cut off by the scroll area.
fn glow(c: Color, strength: f32) -> Shadow {
    if lite() {
        return Shadow::default();
    }
    Shadow { color: alpha(c, strength), offset: Vector::ZERO, blur_radius: 22.0 }
}

fn radius(r: f32) -> Border {
    Border { radius: r.into(), ..Border::default() }
}

pub fn root(_: &Theme) -> container::Style {
    container::Style {
        background: Some(if lite() {
            Background::Color(SPACE_MID)
        } else {
            Background::Gradient(Gradient::Linear(
                Linear::new(Radians(PI)) // top → bottom
                    .add_stop(0.0, SPACE_TOP)
                    .add_stop(0.45, SPACE_MID)
                    .add_stop(1.0, SPACE_LOW),
            ))
        }),
        text_color: Some(PAPER),
        border: Border { color: alpha(VIOLET, 0.35), width: 1.0, radius: 0.0.into() },
        ..container::Style::default()
    }
}

pub fn win_button(close: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: hot.then(|| Background::Color(if close { ROSE } else { white(0.10) })),
            text_color: if hot { PAPER } else { MUTED },
            border: radius(8.0),
            ..button::Style::default()
        }
    }
}

pub fn chip(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if active {
            button::Style {
                background: Some(aurora(1.0)),
                text_color: PAPER,
                border: Border { color: white(0.25), width: 1.0, radius: 999.0.into() },
                ..button::Style::default()
            }
        } else {
            button::Style {
                background: Some(Background::Color(white(if matches!(status, button::Status::Pressed) { 0.18 } else if hot { 0.10 } else { 0.05 }))),
                text_color: if hot { PAPER } else { MUTED },
                border: Border { color: if hot { alpha(CYAN, 0.6) } else { white(0.12) }, width: 1.0, radius: 999.0.into() },
                ..button::Style::default()
            }
        }
    }
}

pub fn chip_input(_: &Theme, _: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(SURFACE),
        border: Border { color: CYAN, width: 1.5, radius: 999.0.into() },
        icon: MUTED,
        placeholder: DIM,
        value: PAPER,
        selection: alpha(VIOLET, 0.45),
    }
}

/// A single-line field inside the open task card (matches `field`).
pub fn boxed_input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(color!(0x12132C)),
        border: Border { color: if focused { alpha(CYAN, 0.8) } else { white(0.10) }, width: 1.0, radius: 9.0.into() },
        icon: MUTED,
        placeholder: DIM,
        value: PAPER,
        selection: alpha(VIOLET, 0.45),
    }
}

/// The clickable top of an open task card.
pub fn card_header(_: &Theme, status: button::Status) -> button::Style {
    let lift = match status {
        button::Status::Pressed => 0.12,
        button::Status::Hovered => 0.07,
        _ => 0.0,
    };
    button::Style {
        background: (lift > 0.0).then(|| Background::Color(mix(color!(0x1C1C42), Color::WHITE, lift))),
        text_color: PAPER,
        border: radius(12.0),
        ..button::Style::default()
    }
}

pub fn bare_input(_: &Theme, _: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        icon: MUTED,
        placeholder: DIM,
        value: PAPER,
        selection: alpha(VIOLET, 0.45),
    }
}

pub fn field(_: &Theme, status: text_editor::Status) -> text_editor::Style {
    let focused = matches!(status, text_editor::Status::Focused { .. });
    text_editor::Style {
        background: Background::Color(color!(0x12132C)),
        border: Border { color: if focused { alpha(CYAN, 0.8) } else { white(0.10) }, width: 1.0, radius: 9.0.into() },
        placeholder: DIM,
        value: PAPER,
        selection: alpha(VIOLET, 0.45),
    }
}

/// Primary gradient button ("Add", "Mark as done").
pub fn primary(_: &Theme, status: button::Status) -> button::Style {
    let hot = matches!(status, button::Status::Hovered);
    let strength = match status {
        button::Status::Disabled => 0.35,
        button::Status::Pressed => 0.7,
        _ => 1.0,
    };
    button::Style {
        background: Some(aurora(strength)),
        text_color: PAPER,
        border: Border { color: if hot { PAPER } else { white(0.2) }, width: if hot { 1.5 } else { 1.0 }, radius: 11.0.into() },
        ..button::Style::default()
    }
}

/// A task card: glass panel that lights up on hover / selection.
pub fn row_body(selected: bool, fade: f32, flash: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let pressed = matches!(status, button::Status::Pressed);
        let hot = pressed || matches!(status, button::Status::Hovered);
        let lift = if pressed { 0.15 } else if hot || selected { 0.10 } else { 0.055 };
        let border = if selected {
            alpha(CYAN, 0.85 * fade)
        } else if hot {
            alpha(VIOLET, 0.7 * fade)
        } else {
            alpha(white(0.10), fade)
        };
        button::Style {
            background: Some(Background::Color(alpha(mix(white(lift), VIOLET, 0.22 * flash), fade))),
            text_color: alpha(PAPER, fade),
            border: Border { color: mix(border, CYAN, flash), width: if selected || flash > 0.0 { 1.5 } else { 1.0 }, radius: 9.0.into() },
            ..button::Style::default()
        }
    }
}

/// The bar that shows where a dragged task will land.
pub fn drop_bar(_: &Theme) -> container::Style {
    container::Style { background: Some(Background::Color(CYAN)), border: Border { radius: 2.0.into(), ..Border::default() }, ..container::Style::default() }
}

/// The add-task card. Lights up once there is a name to add.
pub fn composer(ready: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(SURFACE)),
        border: Border { color: if ready { VIOLET } else { alpha(VIOLET, 0.45) }, width: 1.5, radius: 11.0.into() },
        ..container::Style::default()
    }
}

pub fn open_card(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x1C1C42))),
        border: Border { color: alpha(VIOLET, 0.8), width: 1.5, radius: 11.0.into() },
        ..container::Style::default()
    }
}

/// The round check. `fill` animates 0 → 1 while completing.
pub fn check(fill: f32, fade: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let ring = if fill > 0.0 { mix(white(0.4), MINT, fill) } else if hot { CYAN } else { white(0.45) };
        button::Style {
            background: if fill > 0.0 {
                Some(Background::Color(alpha(MINT, fill * fade)))
            } else if hot {
                Some(Background::Color(alpha(CYAN, if matches!(status, button::Status::Pressed) { 0.4 } else { 0.15 })))
            } else {
                None
            },
            text_color: if fill > 0.0 { alpha(color!(0x06281C), fill) } else { alpha(CYAN, 0.9) },
            border: Border { color: alpha(ring, fade), width: 1.5, radius: 999.0.into() },
            ..button::Style::default()
        }
    }
}

/// Filled red button for the one destructive confirmation.
pub fn danger(_: &Theme, status: button::Status) -> button::Style {
    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if hot { mix(ROSE, PAPER, 0.15) } else { ROSE })),
        text_color: Color::from_rgb8(0x1B, 0x0B, 0x12),
        border: radius(9.0),
        ..button::Style::default()
    }
}

pub fn ghost(color: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Pressed) { alpha(color, 0.34) } else if hot { alpha(color, 0.18) } else { white(0.04) })),
            text_color: if hot { PAPER } else { color },
            border: Border { color: alpha(color, if hot { 0.7 } else { 0.3 }), width: 1.0, radius: 9.0.into() },
            ..button::Style::default()
        }
    }
}

/// Text-only button (section headers, links).
pub fn link(color: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: hot.then(|| Background::Color(white(0.06))),
            text_color: if hot { PAPER } else { color },
            border: radius(10.0),
            ..button::Style::default()
        }
    }
}

pub fn progress(_: &Theme) -> progress_bar::Style {
    progress_bar::Style {
        background: Background::Color(white(0.08)),
        bar: aurora(1.0),
        border: radius(999.0),
    }
}

pub fn hairline(_: &Theme) -> container::Style {
    container::Style { background: Some(Background::Color(white(0.12))), ..container::Style::default() }
}

pub fn toast(error: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if error { color!(0x3A1420) } else { color!(0x1E1D46) })),
        text_color: Some(PAPER),
        border: Border { color: if error { ROSE } else { alpha(CYAN, 0.7) }, width: 1.0, radius: 11.0.into() },
        shadow: glow(if error { ROSE } else { VIOLET }, 0.5),
        ..container::Style::default()
    }
}

pub fn toast_button(_: &Theme, status: button::Status) -> button::Style {
    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hot { aurora(1.0) } else { Background::Color(white(0.08)) }),
        text_color: if hot { PAPER } else { CYAN },
        border: radius(10.0),
        ..button::Style::default()
    }
}

/// A row that can be picked in a panel (a list to give to the AI agent).
pub fn pick(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if active { alpha(VIOLET, if hot { 0.34 } else { 0.26 }) } else { white(if hot { 0.10 } else { 0.05 }) })),
            text_color: PAPER,
            border: Border { color: if active { alpha(VIOLET, 0.95) } else { white(0.12) }, width: 1.0, radius: 10.0.into() },
            ..button::Style::default()
        }
    }
}

/// Dimmed backdrop behind the help panel.
pub fn scrim(_: &Theme) -> container::Style {
    container::Style { background: Some(Background::Color(Color::from_rgba(0.02, 0.02, 0.08, 0.72))), ..container::Style::default() }
}

pub fn help_card(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x17173A))),
        text_color: Some(PAPER),
        border: Border { color: alpha(VIOLET, 0.9), width: 1.5, radius: 16.0.into() },
        shadow: glow(VIOLET, 0.6),
        ..container::Style::default()
    }
}

/// Small rounded badge (keyboard keys, step icons).
pub fn badge(c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(alpha(c, 0.16))),
        text_color: Some(c),
        border: Border { color: alpha(c, 0.5), width: 1.0, radius: 10.0.into() },
        ..container::Style::default()
    }
}

pub fn tip(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x26254F))),
        text_color: Some(PAPER),
        border: Border { color: alpha(CYAN, 0.6), width: 1.0, radius: 8.0.into() },
        ..container::Style::default()
    }
}
