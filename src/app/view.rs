//! Everything drawn on screen.
//!
//! The interface is English and left-to-right. Text the user typed can be in any language:
//! it is placed by `side()`, so Hebrew or Arabic hugs the right edge and reads correctly.

use super::{ADD_DETAILS, ADD_INPUT, App, FLASH, TASKS, COMPLETE, Expanded, FADE_FROM, FILL, LIST_INPUT, ListEdit, Message, TITLE, Toast};
use crate::store::{List, Task};
use crate::theme::{self, BOLD, CYAN, DIM, FONT, INDIGO, MINT, MUTED, PAPER, PINK, SEMIBOLD, VIOLET};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    Id, button, column, container, mouse_area, progress_bar, rich_text, row, scrollable, space, span, stack,
    text, text_editor, text_input, tooltip,
};
use iced::{Element, Fill, Padding, window};

/// Content never grows wider than this, so a maximized window stays readable.
const CONTENT_WIDTH: f32 = 660.0;
/// Horizontal page margin shared by every section, so their edges line up.
const PAD: f32 = 20.0;

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        let content = column![self.header(), self.add_box(), self.task_list(), self.footer()].max_width(CONTENT_WIDTH);
        let body = column![self.titlebar(), container(content).width(Fill).height(Fill).align_x(Horizontal::Center)];
        let mut layers: Vec<Element<'_, Message>> =
            vec![container(body).style(theme::root).width(Fill).height(Fill).into()];
        if let Some(t) = &self.toast {
            layers.push(self.toast_layer(t));
        }
        if self.help {
            layers.push(self.help_layer());
        }
        if self.phone_panel {
            layers.push(self.phone_layer());
        }
        if self.agent_panel {
            layers.push(self.agent_layer());
        }
        if self.confirm_delete {
            layers.push(self.confirm_delete_layer());
        }
        if let Some(ghost) = self.drag_ghost() {
            layers.push(ghost);
        }
        layers.push(resize_edges());
        stack(layers).width(Fill).height(Fill).into()
    }

    fn titlebar(&self) -> Element<'_, Message> {
        let glyph = |s: &'static str| text(s).size(11.5).width(Fill).height(Fill).align_x(Horizontal::Center).align_y(Vertical::Center);
        let win_button = |s: &'static str, m: Message, close: bool| {
            button(glyph(s)).width(40).height(30).padding(0).on_press(m).style(theme::win_button(close))
        };
        let help = button(text("? Help").size(11.5)).padding([5, 14]).on_press(Message::ToggleHelp).style(theme::chip(false));
        let brand = row![text("✦").size(13).color(CYAN), text(TITLE).size(12.5).font(SEMIBOLD).color(MUTED)]
            .spacing(8)
            .align_y(Vertical::Center);
        let bar = row![
            brand,
            space().width(10),
            help,
            button(text(if self.phone.is_some() { "Phone: on" } else { "Phone" }).size(11.5)).padding([5, 14]).on_press(Message::PhonePanel).style(theme::chip(self.phone.is_some())),
            button(text("AI agent").size(11.5)).padding([5, 14]).on_press(Message::AgentPanel).style(theme::chip(false)),
            space().width(Fill),
            win_button("—", Message::Minimize, false),
            win_button("▢", Message::Maximize, false),
            win_button("✕", Message::Hide, true),
        ]
        .spacing(4)
        .padding(Padding { top: 8.0, right: 8.0, bottom: 0.0, left: PAD })
        .height(42)
        .align_y(Vertical::Center);
        mouse_area(bar).on_press(Message::Drag).on_double_click(Message::Maximize).into()
    }

    /// List name, progress and (once there is more than one list) the list switcher.
    fn header(&self) -> Element<'_, Message> {
        let current = &self.doc.ui.current;
        let new_list: Element<'_, Message> = match &self.list_edit {
            Some(ListEdit { id: None, name }) => self.list_input(name),
            _ => button(text("+ New list").size(11.5))
                .padding([5, 11])
                .on_press(Message::StartListEdit(None))
                .style(theme::chip(false))
                .into(),
        };
        let renaming = matches!(&self.list_edit, Some(ListEdit { id: Some(_), .. }));
        let switcher = self.doc.lists.len() > 1 || renaming;

        let name = self.doc.lists.iter().find(|l| &l.id == current).map_or("", |l| l.name.as_str());
        let title = hint_tip(
            mouse_area(text(name).size(28).font(BOLD))
                .on_double_click(Message::StartListEdit(Some(current.clone()))),
            "Double-click to rename",
        );
        let title = container(title).width(Fill).align_x(side(name));

        let all = self.doc.tasks.iter().filter(|t| &t.list == current).count();
        let done = (self.target_progress() * all as f32).round() as usize;
        let label = if all == 0 {
            "No tasks in this list yet".to_string()
        } else if done == all {
            format!("All {all} tasks done!")
        } else {
            format!("{done} of {all} done")
        };
        let progress = row![
            progress_bar(0.0..=1.0, self.shown_progress).girth(6).style(theme::progress),
            text(label).size(12.5).color(MUTED),
        ]
        .spacing(14)
        .align_y(Vertical::Center);

        let mut col = column![].spacing(10);
        if switcher {
            let mut chips: Vec<Element<'_, Message>> = self.doc.lists.iter().map(|l| self.list_chip(l)).collect();
            chips.push(new_list);
            col = col.push(container(row(chips).spacing(8).align_y(Vertical::Center).wrap()).width(Fill));
            let mut line = row![title].spacing(6).align_y(Vertical::Center);
            if !renaming && self.doc.lists.len() > 1 {
                line = line.push(
                    button(text("Delete list").size(12)).padding([4, 10]).on_press(Message::AskDeleteList).style(theme::ghost(theme::ROSE)),
                );
            }
            col = col.push(line);
        } else {
            col = col.push(row![title, new_list].spacing(12).align_y(Vertical::Center));
        }
        col.push(progress).padding(Padding { top: 8.0, right: PAD, bottom: 0.0, left: PAD }).into()
    }

    fn list_chip<'a>(&'a self, l: &'a List) -> Element<'a, Message> {
        if let Some(ListEdit { id: Some(id), name }) = &self.list_edit
            && id == &l.id
        {
            return self.list_input(name);
        }
        let active = l.id == self.doc.ui.current;
        let open = self.doc.tasks.iter().filter(|t| t.list == l.id && !t.done).count();
        let mut label = row![text(&l.name).size(12.5).font(if active { SEMIBOLD } else { FONT })].spacing(8).align_y(Vertical::Center);
        if open > 0 {
            label = label.push(
                container(text(open.to_string()).size(11).font(SEMIBOLD))
                    .padding([1, 7])
                    .style(theme::badge(if active { PAPER } else { CYAN })),
            );
        }
        button(label)
            .padding([5, 12])
            .on_press(Message::SelectList(l.id.clone()))
            .style(theme::chip(active))
            .into()
    }

    fn list_input<'a>(&self, name: &'a str) -> Element<'a, Message> {
        text_input("List name, then Enter", name)
            .id(Id::new(LIST_INPUT))
            .on_input(Message::ListEditChanged)
            .on_submit(Message::CommitListEdit)
            .size(12.5)
            .padding([5, 11])
            .width(170)
            .align_x(side(name))
            .style(theme::chip_input)
            .into()
    }

    /// The composer: task name, then "what to do". Enter walks through both and adds.
    fn add_box(&self) -> Element<'_, Message> {
        let ready = !self.add_text.trim().is_empty();
        let name = text_input("New task name", &self.add_text)
            .id(Id::new(ADD_INPUT))
            .on_input(Message::AddChanged)
            .on_submit(Message::AddNext)
            .size(15)
            .font(SEMIBOLD)
            .padding([6, 4])
            .align_x(side(&self.add_text))
            .style(theme::bare_input);
        let details = text_input("What needs to be done? Optional, press Enter to add", &self.add_details)
            .id(Id::new(ADD_DETAILS))
            .on_input(Message::AddDetailsChanged)
            .on_submit(Message::AddSubmit)
            .size(12.5)
            .padding([6, 4])
            .align_x(side(&self.add_details))
            .style(theme::bare_input);
        let add = button(row![text("Add").size(12.5).font(SEMIBOLD), text("✦").size(11.5)].spacing(8).align_y(Vertical::Center))
            .padding([7, 15])
            .on_press_maybe(ready.then_some(Message::AddSubmit))
            .style(theme::primary);
        let line = container(space().height(1)).height(1).width(Fill).style(theme::hairline);
        let card = container(column![name, line, row![details, add].spacing(12).align_y(Vertical::Center)].spacing(8))
            .padding(Padding { top: 7.0, right: 8.0, bottom: 8.0, left: 12.0 })
            .style(theme::composer(ready));
        container(card).padding(Padding { top: 14.0, right: PAD, bottom: 10.0, left: PAD }).into()
    }

    fn check_button<'a>(&'a self, t: &Task, fill: f32, fade: f32) -> Element<'a, Message> {
        let mark = text(if fill > 0.0 { "✓" } else { "" })
            .size(13)
            .font(BOLD)
            .width(Fill)
            .height(Fill)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center);
        let b = button(mark)
            .width(22)
            .height(22)
            .padding(0)
            .on_press(Message::Toggle(t.id))
            .style(theme::check(fill, fade));
        hint_tip(b, if t.done { "Move back to the list" } else { "Mark as done" })
    }

    /// The name of the task being dragged, carried next to the cursor.
    fn drag_ghost(&self) -> Option<Element<'_, Message>> {
        let d = self.drag.as_ref().filter(|d| d.active)?;
        let t = self.doc.tasks.iter().find(|t| t.id == d.id)?;
        let name = if t.title.trim().is_empty() { "Untitled".to_string() } else { short(&t.title, 42) };
        let pill = container(text(name).size(12.5).font(SEMIBOLD)).padding([6, 12]).style(theme::tip);
        Some(
            container(pill)
                .width(Fill)
                .height(Fill)
                .padding(Padding { top: (d.at.y + 14.0).max(0.0), left: (d.at.x + 14.0).max(0.0), ..Padding::ZERO })
                .into(),
        )
    }

    /// An open task at position `i`: it can be picked up and dragged to another position.
    fn open_row<'a>(&'a self, i: usize, t: &'a Task) -> Element<'a, Message> {
        let row = self.task_row(t);
        if self.expanded.as_ref().is_some_and(|e| e.id == t.id) {
            return row;
        }
        // While dragging, a bar on the hovered row's edge shows where the task will land.
        let from = self.drag.as_ref().filter(|d| d.active).and_then(|d| self.doc.open_tasks().iter().position(|x| x.id == d.id));
        let edge = match (from, self.hover) {
            (Some(from), Some(to)) if to == i && to < from => Some(Vertical::Top),
            (Some(from), Some(to)) if to == i && to > from => Some(Vertical::Bottom),
            _ => None,
        };
        let bar: Element<'_, Message> = match edge {
            Some(at) => container(container(space().height(3)).height(3).width(Fill).style(theme::drop_bar))
                .width(Fill)
                .height(Fill)
                .align_y(at)
                .into(),
            None => space().into(),
        };
        mouse_area(stack![row, bar]).on_enter(Message::HoverRow(i)).on_exit(Message::LeaveRow(i)).into()
    }

    fn task_row<'a>(&'a self, t: &'a Task) -> Element<'a, Message> {
        let (fill, fade, struck) = match self.completing.iter().find(|(id, _)| *id == t.id) {
            Some((_, at)) => {
                let e = at.elapsed();
                let fill = ease_out(e.as_secs_f32() / FILL.as_secs_f32());
                let fade = if e > FADE_FROM {
                    1.0 - ease_out((e - FADE_FROM).as_secs_f32() / (COMPLETE - FADE_FROM).as_secs_f32())
                } else {
                    1.0
                };
                (fill, fade, true)
            }
            None if t.done => (1.0, 1.0, true),
            None => (0.0, 1.0, false),
        };

        if let Some(e) = self.expanded.as_ref().filter(|e| e.id == t.id) {
            return self.editor_card(t, e, fill);
        }
        // The task being dragged stays in place, dimmed, until it is dropped.
        let fade = if self.drag.as_ref().is_some_and(|d| d.active && d.id == t.id) { fade * 0.35 } else { fade };
        let flash = match self.flash {
            Some((id, at)) if id == t.id => 1.0 - ease_out(at.elapsed().as_secs_f32() / FLASH.as_secs_f32()),
            _ => 0.0,
        };

        let title_color = theme::alpha(if struck { DIM } else { PAPER }, fade);
        let title_text = if t.title.trim().is_empty() { "Untitled" } else { t.title.as_str() };
        let title = container(
            rich_text([sp(title_text).strikethrough(struck).color(title_color)])
                .size(14.5)
                .font(if struck { FONT } else { SEMIBOLD })
                .align_x(side(title_text)),
        )
        .width(Fill)
        .align_x(side(title_text));
        let mut lines = column![title].spacing(4).width(Fill);
        let preview = short(&t.details, 90);
        let has_notes = !t.notes.trim().is_empty();
        if !struck && (!preview.is_empty() || has_notes) {
            let mut meta = row![].spacing(8).align_y(Vertical::Center);
            if has_notes {
                meta = meta.push(
                    container(text("✎ Notes").size(11)).padding([1, 8]).style(theme::badge(PINK)),
                );
            }
            if !preview.is_empty() {
                let at = side(&preview);
                meta = meta.push(aligned(text(preview).size(12).color(theme::alpha(MUTED, fade)), at));
            }
            lines = lines.push(meta);
        }
        let mut content = row![container(self.check_button(t, fill, fade)).padding([1, 0]), lines]
            .spacing(14)
            .align_y(Vertical::Center);
        if !struck {
            // The "I'm working on this now" marker: a quiet button until it is switched on.
            let (label, tip) = if t.working {
                (text("● Working on it").size(11).font(SEMIBOLD), "Click when you stop working on it")
            } else {
                (text("Start").size(10.5), "I'm working on this now")
            };
            let mark = button(label)
                .padding(if t.working { [3, 10] } else { [3, 9] })
                .on_press(Message::Working(t.id))
                .style(theme::chip(t.working));
            content = content.push(hint_tip(mark, tip));
        }
        button(content)
            .width(Fill)
            .padding([9, 12])
            .on_press(Message::Open(t.id))
            .style(theme::row_body(self.selected == Some(t.id), fade, flash))
            .into()
    }

    fn editor_card<'a>(&'a self, t: &'a Task, e: &'a Expanded, fill: f32) -> Element<'a, Message> {
        let title = text_input("Task name", &e.title)
            .on_input(Message::EditTitle)
            .on_submit(Message::Close)
            .size(13.5)
            .padding([7, 10])
            .align_x(side(&e.title))
            .style(theme::boxed_input);
        let label = |s: &'static str| text(s).size(11.5).font(SEMIBOLD).color(CYAN).width(Fill);
        let details = text_editor(&e.details)
            .placeholder("Details, steps, links...")
            .on_action(Message::EditDetails)
            .size(12.5)
            .padding([7, 10])
            .min_height(46)
            .style(theme::field);
        let notes = text_editor(&e.notes)
            .placeholder("Anything else worth remembering...")
            .on_action(Message::EditNotes)
            .size(12.5)
            .padding([7, 10])
            .min_height(38)
            .style(theme::field);
        let stamp = match (t.done, t.done_at, t.created) {
            (true, Some(at), _) => format!("Done {}", date(at)),
            (_, _, c) if c > 0 => format!("Created {}", date(c)),
            _ => String::new(),
        };
        let notes_block: Element<'_, Message> = if e.notes_open {
            column![label("Notes"), notes].spacing(6).into()
        } else {
            container(button(text("+ Add notes").size(11.5)).padding([6, 12]).on_press(Message::ShowNotes).style(theme::link(CYAN)))
                .width(Fill)
                .into()
        };
        let saved = if self.dirty { "Saving…" } else { "Saved ✓" };
        let done_label = if t.done { "↺ Move back to list" } else { "✓ Mark as done" };
        let actions = row![
            button(text("Delete").size(11.5)).padding([6, 11]).on_press(Message::Delete(t.id)).style(theme::ghost(theme::ROSE)),
            text(stamp).size(11).color(DIM),
            text(saved).size(11).color(if self.dirty { DIM } else { MINT }),
            space().width(Fill),
            button(text("Close").size(11.5)).padding([6, 12]).on_press(Message::Close).style(theme::ghost(MUTED)),
            button(text(done_label).size(11.5).font(SEMIBOLD)).padding([6, 14]).on_press(Message::Toggle(t.id)).style(theme::primary),
        ]
        .spacing(10)
        .align_y(Vertical::Center);
        // The header looks like the closed row, and clicking it again closes the card.
        let heading = if e.title.trim().is_empty() { "Untitled" } else { e.title.as_str() };
        let header = button(
            row![
                self.check_button(t, fill, 1.0),
                aligned(text(heading).size(14.5).font(SEMIBOLD), side(heading)),
                text("▴ Close").size(11).color(DIM)
            ]
            .spacing(14)
            .align_y(Vertical::Center),
        )
        .width(Fill)
        .padding([9, 12])
        .on_press(Message::Close)
        .style(theme::card_header);
        let fields = column![
            column![label("Task name"), title].spacing(6),
            column![label("What needs to be done"), details].spacing(6),
            notes_block,
            actions
        ]
        .spacing(10)
        .padding(Padding { top: 2.0, right: 12.0, bottom: 12.0, left: 12.0 });
        // Clicks on the card's empty areas close it too; fields and buttons keep their clicks.
        mouse_area(container(column![header, fields]).style(theme::open_card))
            .on_press(Message::Close)
            .into()
    }

    fn task_list(&self) -> Element<'_, Message> {
        let open = self.doc.open_tasks();
        let done = self.doc.done_tasks();
        let mut col = column![].spacing(6).padding(Padding { top: 0.0, right: PAD, bottom: 16.0, left: PAD });
        for (i, t) in open.iter().enumerate() {
            col = col.push(self.open_row(i, t));
        }
        if open.is_empty() {
            let (head, sub) = if done.is_empty() {
                ("✦ Nothing here yet", "Type your first task in the box above")
            } else {
                ("✦ All done!", "Nice work. Take a break, or add the next task")
            };
            col = col.push(
                container(
                    column![text(head).size(18).font(BOLD), text(sub).size(13).color(MUTED)]
                        .spacing(8)
                        .align_x(Horizontal::Center),
                )
                .width(Fill)
                .align_x(Horizontal::Center)
                .padding([36, 0]),
            );
        }
        if !done.is_empty() {
            let chevron = if self.doc.ui.show_done { "▾" } else { "▸" };
            let line = container(space().height(1)).height(1).width(Fill).style(theme::hairline);
            let caption = if self.doc.ui.show_done { "Hide" } else { "Show" };
            let head = row![
                text(chevron).size(11.5).color(MINT),
                text(format!("✓ Done ({})", done.len())).size(12.5).font(SEMIBOLD).color(MINT),
                line,
                text(caption).size(11).color(DIM),
            ]
            .spacing(10)
            .align_y(Vertical::Center);
            col = col.push(
                container(
                    button(head)
                        .width(Fill)
                        .padding([8, 12])
                        .on_press(Message::ToggleShowDone)
                        .style(theme::link(MUTED)),
                )
                .padding(Padding { top: 14.0, ..Padding::ZERO }),
            );
            if self.doc.ui.show_done {
                for t in &done {
                    col = col.push(self.task_row(t));
                }
            }
        }
        let list = scrollable(col)
            .id(Id::new(TASKS))
            .height(Fill)
            .on_scroll(Message::Scrolled)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new().width(6).scroller_width(6).margin(3),
            ));
        // The wheel is caught by an invisible layer on top, so the app can glide the list to
        // its new position instead of letting it jump. Clicks and hovers pass straight through.
        let wheel = mouse_area(space().width(Fill).height(Fill)).on_scroll(Message::Wheel);
        stack![list, wheel].width(Fill).height(Fill).into()
    }

    fn footer(&self) -> Element<'_, Message> {
        if self.hotkey_label.is_empty() {
            return space().height(14).into();
        }
        let hint = row![key_badge(self.hotkey_label), text("opens the app from anywhere").size(11).color(DIM)]
            .spacing(10)
            .align_y(Vertical::Center);
        container(hint)
            .width(Fill)
            .padding(Padding { top: 6.0, right: PAD, bottom: 10.0, left: PAD })
            .into()
    }

    fn help_layer(&self) -> Element<'_, Message> {
        let step = |icon: &'static str, c: iced::Color, head: &'static str, body: String| -> Element<'_, Message> {
            let badge = container(text(icon).size(15).width(Fill).height(Fill).align_x(Horizontal::Center).align_y(Vertical::Center))
                .width(34)
                .height(34)
                .style(theme::badge(c));
            row![
                badge,
                column![text(head).size(14).font(SEMIBOLD), text(body).size(12.5).color(MUTED)].spacing(3).width(Fill)
            ]
            .spacing(14)
            .align_y(Vertical::Center)
            .into()
        };
        let hk = self.hotkey_label;
        let keys = row![
            key_hint("Esc", "Close"),
            key_hint("Ctrl+Z", "Undo"),
            key_hint("Delete", "Delete"),
            key_hint("Space", "Mark done"),
            key_hint("↑↓", "Select"),
        ]
        .spacing(14)
        .wrap();
        let content = column![
            row![text("✦").size(19.5).color(CYAN), text("How it works").size(21.5).font(BOLD)].spacing(10).align_y(Vertical::Center),
            step("+", VIOLET, "Add a task", "Type the task name and press Enter, type what needs to be done (optional) and press Enter again.".into()),
            step("✓", MINT, "Mark as done", "Click the circle on the left of a task. It moves down to the Done section, and you can undo that or move it back.".into()),
            step("✎", PINK, "Details and notes", "Click a task to open it, change its name or details and add notes. Everything saves by itself. Click it again to close.".into()),
            step("●", CYAN, "Working on it", "Click Start on a task to mark that you are working on it right now. You can mark as many as you like. Click the mark again when you stop.".into()),
            step("↑", VIOLET, "Change the order", "Drag a task up or down and let go where it should sit. Alt+↑ and Alt+↓ move the selected task.".into()),
            step("☰", CYAN, "Lists", "New list creates another list, and the buttons at the top switch between them. Double-click a list name to rename it; Delete list sits next to the name.".into()),
            step("✦", PINK, "AI agents", "Right-click the icon next to the clock and choose Copy AI agent setup (MCP), then paste it to your AI agent: it holds the settings and a guide that tells the agent how to use your lists. The agent can then read your lists and add, edit, finish or reorder tasks for you, and the app shows its changes right away. Choose \"open list only\" to give an agent just the list you have open.".into()),
            step("⚡", INDIGO, "Quick access", if hk.is_empty() {
                "The icon next to the clock opens the app. The ✕ button only hides it there. To quit completely, right-click that icon.".to_string()
            } else {
                format!("{hk} opens the app from anywhere. The ✕ button only hides it to the icon next to the clock. To quit completely, right-click that icon.")
            }),
            container(text("Keyboard shortcuts").size(12.5).font(SEMIBOLD).color(CYAN)).padding(Padding { top: 6.0, ..Padding::ZERO }),
            container(keys).width(Fill),
            container(button(text("Got it, let's start").size(13).font(SEMIBOLD)).padding([9, 22]).on_press(Message::ToggleHelp).style(theme::primary))
                .width(Fill)
                .align_x(Horizontal::Center)
                .padding(Padding { top: 8.0, ..Padding::ZERO }),
        ]
        .spacing(12);
        let card = container(scrollable(container(content).padding([20, 22])).height(iced::Length::Shrink))
            .max_width(470)
            .style(theme::help_card);
        let card = mouse_area(card).on_press(Message::Noop);
        mouse_area(
            container(card)
                .width(Fill)
                .height(Fill)
                .padding([40, 24])
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .style(theme::scrim),
        )
        .on_press(Message::ToggleHelp)
        .into()
    }

    /// Choosing which lists an AI agent gets, and copying its setup.
    fn agent_layer(&self) -> Element<'_, Message> {
        let pick = |on: bool, name: String, count: String, msg: Message| {
            let mark = text(if on { "✓" } else { "" }).size(13).color(CYAN).width(16);
            let label = text(name).size(14).font(if on { SEMIBOLD } else { FONT }).width(Fill);
            button(row![mark, label, text(count).size(12).color(MUTED)].spacing(8).align_y(Vertical::Center)).width(Fill).padding([9, 12]).on_press(msg).style(theme::pick(on))
        };
        let all = self.agent_lists.is_empty();
        let mut lists = column![pick(all, "All lists".into(), format!("{} lists", self.doc.lists.len()), Message::AgentAll)].spacing(6);
        for list in &self.doc.lists {
            let open = self.doc.tasks.iter().filter(|t| t.list == list.id && !t.done).count();
            let count = if open == 1 { "1 open task".to_string() } else { format!("{open} open tasks") };
            lists = lists.push(pick(self.agent_lists.contains(&list.id), list.name.clone(), count, Message::AgentList(list.id.clone())));
        }
        let read_only = self.agent_read_only;
        let content = column![
            row![text("✦").size(19.5).color(CYAN), text("Connect an AI agent").size(21.5).font(BOLD)].spacing(10).align_y(Vertical::Center),
            text("Choose which lists the agent may see, then copy the setup and paste it to your AI agent.").size(13.5),
            lists,
            row![
                button(text("Read and change").size(12.5)).padding([6, 12]).on_press(Message::AgentReadOnly(false)).style(theme::chip(!read_only)),
                button(text("Read only").size(12.5)).padding([6, 12]).on_press(Message::AgentReadOnly(true)).style(theme::chip(read_only)),
            ]
            .spacing(8),
            text(if all { "The agent will see every list, including ones you add later." } else { "The agent will see only the ticked lists, and cannot add, rename or delete lists." }).size(12.5).color(MUTED),
            row![
                space().width(Fill),
                button(text("Close").size(13)).padding([7, 16]).on_press(Message::AgentPanel).style(theme::ghost(MUTED)),
                button(text("Copy setup").size(13).font(SEMIBOLD)).padding([7, 18]).on_press(Message::AgentCopy).style(theme::primary),
            ]
            .spacing(8),
        ]
        .spacing(12);
        let card = container(scrollable(container(content).padding([20, 22])).height(iced::Length::Shrink)).max_width(430).style(theme::help_card);
        let card = mouse_area(card).on_press(Message::Noop);
        mouse_area(container(card).width(Fill).height(Fill).padding([40, 24]).align_x(Horizontal::Center).align_y(Vertical::Center).style(theme::scrim))
            .on_press(Message::AgentPanel)
            .into()
    }

    /// Turning phone access on and off, with the code a phone scans to open the lists.
    fn phone_layer(&self) -> Element<'_, Message> {
        fn note<'a>(s: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
            text(s).size(12.5).color(MUTED)
        }
        let mut content = column![row![text("✦").size(19.5).color(CYAN), text("Use it from your phone").size(21.5).font(BOLD)].spacing(10).align_y(Vertical::Center)].spacing(12);
        match &self.phone {
            None => {
                content = content
                    .push(text("Turn this on and MyTasks opens a small page on your home Wi-Fi. Your phone can then show your lists in Safari or any browser, and add, edit, finish and reorder tasks.").size(13.5))
                    .push(note("It stays off until you turn it on. While it is on, anyone on your home Wi-Fi who types the address gets in."))
                    .push(note("The first time, Windows asks you to approve letting phones on your home network reach MyTasks."))
                    .push(
                        row![
                            if self.firewall {
                                Element::from(button(text("Remove Windows permission").size(13)).padding([7, 14]).on_press(Message::PhoneForget).style(theme::ghost(MUTED)))
                            } else {
                                space().into()
                            },
                            space().width(Fill),
                            button(text("Close").size(13)).padding([7, 16]).on_press(Message::PhonePanel).style(theme::ghost(MUTED)),
                            button(text("Turn on").size(13).font(SEMIBOLD)).padding([7, 18]).on_press(Message::PhoneSet(true)).style(theme::primary),
                        ]
                        .spacing(8),
                    );
            }
            Some(phone) => {
                let address = phone.url().trim_start_matches("http://").to_string();
                let port = phone.port();
                // Pictures show an example address, not the one of the PC they were taken on.
                #[cfg(feature = "devshot")]
                let address = std::env::var("MYTASKS_PHONE_ADDR").unwrap_or(address);
                content = content
                    .push(text("Type this address in your phone's browser").size(13.5))
                    .push(container(text(address).size(25).font(BOLD).color(CYAN)).width(Fill).padding([10, 0]).align_x(Horizontal::Center))
                    .push(note("The phone must be on the same Wi-Fi as this PC, and MyTasks must be running."))
                    .push(if self.firewall {
                        Element::from(space())
                    } else {
                        row![
                            text("Windows is blocking phones from reaching MyTasks.").size(12.5).color(theme::ROSE).width(Fill),
                            button(text("Allow in Windows").size(13).font(SEMIBOLD)).padding([7, 14]).on_press(Message::PhoneAllow).style(theme::primary),
                        ]
                        .spacing(10)
                        .align_y(Vertical::Center)
                        .into()
                    })
                    .push(note("On an iPhone, Share and then Add to Home Screen keeps it as an app."))
                    .push(note("Anyone on your Wi-Fi who types this address can see and change your tasks."))
                    .push(
                        column![
                            row![
                                text("Away from home it asks for this code").size(13.5).width(Fill),
                                button(text("New code").size(12)).padding([5, 10]).on_press(Message::PhoneNewCode).style(theme::ghost(MUTED)),
                            ]
                            .spacing(8)
                            .align_y(Vertical::Center),
                            container(text(phone.code()).size(22).font(BOLD).color(CYAN)).width(Fill).align_x(Horizontal::Center),
                            note(format!("Only works if your router forwards port {port} to this PC. Then type your home's public address with :{port} at the end. That connection is not encrypted, so avoid it on public Wi-Fi.")),
                        ]
                        .spacing(8),
                    )
                    .push(
                        row![
                            button(text("Turn off").size(13)).padding([7, 14]).on_press(Message::PhoneSet(false)).style(theme::danger),
                            space().width(Fill),
                            button(text("Copy address").size(13)).padding([7, 14]).on_press(Message::PhoneCopy).style(theme::ghost(MUTED)),
                            button(text("Done").size(13).font(SEMIBOLD)).padding([7, 18]).on_press(Message::PhonePanel).style(theme::primary),
                        ]
                        .spacing(8)
                        .align_y(Vertical::Center),
                    );
            }
        }
        let card = container(scrollable(container(content).padding([20, 22])).height(iced::Length::Shrink)).max_width(430).style(theme::help_card);
        let card = mouse_area(card).on_press(Message::Noop);
        mouse_area(container(card).width(Fill).height(Fill).padding([40, 24]).align_x(Horizontal::Center).align_y(Vertical::Center).style(theme::scrim))
            .on_press(Message::PhonePanel)
            .into()
    }

    /// "Are you sure?" before a list and its tasks are deleted.
    fn confirm_delete_layer(&self) -> Element<'_, Message> {
        let current = &self.doc.ui.current;
        let name = self.doc.lists.iter().find(|l| &l.id == current).map_or("", |l| l.name.as_str());
        let tasks = self.doc.tasks.iter().filter(|t| &t.list == current).count();
        let body = match tasks {
            0 => "This list is empty.".to_string(),
            1 => "The 1 task in it will be deleted too.".to_string(),
            n => format!("The {n} tasks in it will be deleted too."),
        };
        let buttons = row![
            space().width(Fill),
            button(text("Cancel").size(13)).padding([7, 16]).on_press(Message::CancelDeleteList).style(theme::ghost(MUTED)),
            button(text("Delete list").size(13).font(SEMIBOLD)).padding([7, 16]).on_press(Message::DeleteList).style(theme::danger),
        ]
        .spacing(8);
        let content = column![
            text("Delete this list?").size(18).font(BOLD),
            aligned(text(name).size(14.5).font(SEMIBOLD).color(CYAN), side(name)),
            text(body).size(13).color(MUTED),
            container(buttons).padding(Padding { top: 8.0, ..Padding::ZERO }),
        ]
        .spacing(8);
        let card = mouse_area(container(content).padding([20, 22]).max_width(360).style(theme::help_card)).on_press(Message::Noop);
        mouse_area(
            container(card)
                .width(Fill)
                .height(Fill)
                .padding(24)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .style(theme::scrim),
        )
        .on_press(Message::CancelDeleteList)
        .into()
    }

    fn toast_layer<'a>(&'a self, t: &'a Toast) -> Element<'a, Message> {
        let mut r = row![aligned(text(&t.text).size(12.5), side(&t.text))].spacing(12).align_y(Vertical::Center);
        if t.undo {
            r = r.push(button(text("↺ Undo").size(12.5).font(SEMIBOLD)).padding([5, 12]).on_press(Message::Undo).style(theme::toast_button));
        }
        container(container(r).padding([9, 13]).width(Fill).max_width(CONTENT_WIDTH - 2.0 * PAD).style(theme::toast(t.error)))
            .width(Fill)
            .height(Fill)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Bottom)
            .padding(Padding { top: 0.0, right: PAD, bottom: 48.0, left: PAD })
            .into()
    }
}

/// True when the text reads right-to-left: its first letter is Hebrew, Arabic or another
/// right-to-left script. Digits, punctuation and symbols before it are skipped.
pub(crate) fn is_rtl(s: &str) -> bool {
    s.chars()
        .find(|c| c.is_alphabetic())
        .is_some_and(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFC | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF))
}

/// The edge a piece of user text starts from: right for right-to-left text, left otherwise.
fn side(s: &str) -> Horizontal {
    if is_rtl(s) { Horizontal::Right } else { Horizontal::Left }
}

/// Fills the row and puts the text at `at`, wrapped lines included (right-aligned
/// right-to-left text relies on the vendored iced_graphics fix).
fn aligned<'a>(t: iced::widget::Text<'a>, at: Horizontal) -> Element<'a, Message> {
    container(t.align_x(at)).width(Fill).align_x(at).into()
}

/// Hover hint in a small glowing bubble.
fn hint_tip<'a>(content: impl Into<Element<'a, Message>>, tip: &'a str) -> Element<'a, Message> {
    tooltip(content, container(text(tip).size(11)).padding([5, 10]).style(theme::tip), tooltip::Position::Bottom)
        .gap(6)
        .into()
}

fn key_badge(k: &str) -> Element<'_, Message> {
    container(text(k).size(11).font(SEMIBOLD)).padding([2, 8]).style(theme::badge(CYAN)).into()
}

fn key_hint<'a>(k: &'a str, what: &'a str) -> Element<'a, Message> {
    row![key_badge(k), text(what).size(11.5).color(MUTED)].spacing(6).align_y(Vertical::Center).into()
}

/// Invisible 6px strips along every edge that resize the borderless window.
fn resize_edges<'a>() -> Element<'a, Message> {
    use iced::mouse::Interaction as I;
    use window::Direction as D;
    const E: f32 = 6.0;
    fn zone<'a>(d: D, w: iced::Length, h: iced::Length, i: I) -> Element<'a, Message> {
        mouse_area(space().width(w).height(h)).on_press(Message::ResizeDir(d)).interaction(i).into()
    }
    let e = iced::Length::Fixed(E);
    column![
        row![zone(D::NorthWest, e, e, I::ResizingDiagonallyDown), zone(D::North, Fill, e, I::ResizingVertically), zone(D::NorthEast, e, e, I::ResizingDiagonallyUp)],
        row![zone(D::West, e, Fill, I::ResizingHorizontally), space().width(Fill).height(Fill), zone(D::East, e, Fill, I::ResizingHorizontally)],
        row![zone(D::SouthWest, e, e, I::ResizingDiagonallyUp), zone(D::South, Fill, e, I::ResizingVertically), zone(D::SouthEast, e, e, I::ResizingDiagonallyDown)],
    ]
    .into()
}

/// "Dec 14" style short date, computed without a date library.
fn date(ts: i64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    // Civil-from-days (Howard Hinnant), UTC.
    let days = ts.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{} {d}", MONTHS[(m - 1) as usize])
}

/// A plain (link-less) rich-text span.
fn sp<'a>(s: impl text::IntoFragment<'a>) -> text::Span<'a, (), iced::Font> {
    span(s)
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn short(s: &str, max: usize) -> String {
    let line = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    if line.chars().count() > max {
        format!("{}…", line.chars().take(max).collect::<String>())
    } else {
        line.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_follows_the_first_letter() {
        assert!(is_rtl("לבדוק את האתר"));
        assert!(is_rtl("24 שעות"));
        assert!(is_rtl("مرحبا"));
        assert!(!is_rtl("Send invoice לקוח"));
        assert!(!is_rtl("Проверить сайт"));
        assert!(!is_rtl("買い物"));
        assert!(!is_rtl(""));
        assert!(!is_rtl("123 !"));
    }

    #[test]
    fn dates_are_english() {
        assert_eq!(date(1_797_206_400), "Dec 14");
    }
}
