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

/// The caret's x in the multi-line editor (Details, Notes) after each typed letter.
fn editor_caret_xs(typed: &str) -> Vec<f32> {
    use iced_graphics::core::text::editor::{Action, Edit, Editor as _, Selection};
    use iced_graphics::core::text::highlighter::PlainText;
    use iced_graphics::text::Editor;

    let mut editor = Editor::with_text("");
    let mut xs = Vec::new();
    for letter in typed.chars() {
        editor.perform(Action::Edit(Edit::Insert(letter)));
        editor.update(Size::new(300.0, 100.0), Font::with_name("Segoe UI"), Pixels(13.0), LineHeight::default(), Wrapping::Word, &mut PlainText);
        match editor.selection() {
            Selection::Caret(point) => xs.push(point.x),
            Selection::Range(_) => panic!("nothing is selected while typing"),
        }
    }
    xs
}

#[test]
fn hebrew_caret_in_the_editor_moves_left_as_you_type() {
    let xs = editor_caret_xs("שלום עולם");
    assert!(xs.windows(2).all(|w| w[1] < w[0]), "expected strictly decreasing x, got {xs:?}");
}

#[test]
fn english_caret_in_the_editor_moves_right_as_you_type() {
    let xs = editor_caret_xs("hello you");
    assert!(xs[0] > 0.0 && xs.windows(2).all(|w| w[1] > w[0]), "expected increasing x, got {xs:?}");
}

#[test]
fn english_inside_hebrew_keeps_the_editor_caret_at_the_word_being_typed() {
    // A Latin word in a Hebrew line grows leftwards from the space before it, so the caret
    // stays at the word's right end: left of the Hebrew, and never back at the line's edge.
    let xs = editor_caret_xs("שלום abc");
    let (after_hebrew, after_latin) = (xs[3], xs[7]);
    assert!(after_latin < after_hebrew && after_latin > 200.0, "got {xs:?}");
    assert!(xs[5..].iter().all(|x| (x - after_latin).abs() < 0.01), "got {xs:?}");
}

#[test]
fn selected_hebrew_in_a_one_line_field_gets_a_highlight_over_the_text() {
    // Selecting everything: the caret positions before the first and after the last letter.
    let xs = caret_xs("שלום");
    let (start, end) = (xs[0], xs[4]);
    assert!(end < start, "in Hebrew the end of the text is on the left, got {xs:?}");
    let (x, width) = iced::widget::text_input::selection_span(start, end);
    assert!(width > 20.0 && (x - end).abs() < 0.01, "expected a highlight from the left edge across the word, got x={x} width={width}");
    assert_eq!(iced::widget::text_input::selection_span(3.0, 10.0), (3.0, 7.0));
}
