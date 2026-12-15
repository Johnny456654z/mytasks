# Vendored iced crates

These are copies of three crates from [iced](https://github.com/iced-rs/iced), with small
fixes MyTasks needs. `Cargo.toml` points at them through `[patch.crates-io]`. Every change
is marked with a `mytasks patch` comment.

| Crate | Version | What was fixed |
| --- | --- | --- |
| `iced_graphics` | 0.14.0 | Right-aligned right-to-left text was laid out off-screen; strike-through was drawn beside Hebrew text instead of through it; the text caret and selection were mirrored in right-to-left text, in one-line fields and in the multi-line editor. |
| `iced_widget` | 0.14.2 | Selected right-to-left text in a one-line text field was not highlighted. |
| `iced_tiny_skia` | 0.14.1 | Shadows ignored the clip region, so glows smeared across the window on partial redraws (CPU renderer). |

All of them are MIT-licensed by Héctor Ramón and the iced contributors; see
[`LICENSE-iced`](LICENSE-iced).
