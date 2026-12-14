//! The caret must follow typing order: in Hebrew it moves leftwards as you type,
//! in English rightwards. Guards the patch in vendor/iced_graphics.

use iced_graphics::core::text::{self, LineHeight, Paragraph as _, Shaping, Wrapping};
use iced_graphics::core::{Font, Pixels, Size, alignment};
use iced_graphics::text::Paragraph;

fn caret_xs(content: &str) -> Vec<f32> {
    let paragraph = Paragraph::with_text(text::Text {
        content,
        bounds: Size::new(f32::INFINITY, f32::INFINITY),
        size: Pixels(18.0),
        line_height: LineHeight::default(),
        font: Font::with_name("Segoe UI"),
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::None,
    });
    (0..=content.chars().count()).map(|i| paragraph.grapheme_position(0, i).expect("caret position").x).collect()
}

#[test]
fn hebrew_caret_moves_left_as_you_type() {
    let xs = caret_xs("שלום");
    assert!(xs.windows(2).all(|w| w[1] < w[0]), "expected strictly decreasing x, got {xs:?}");
    assert!(xs[4].abs() < 1.0, "caret after the last letter should sit at the left edge, got {xs:?}");
}

#[test]
fn english_caret_moves_right_as_you_type() {
    let xs = caret_xs("test");
    assert!(xs[0].abs() < 1.0 && xs.windows(2).all(|w| w[1] > w[0]), "expected increasing x from 0, got {xs:?}");
}
