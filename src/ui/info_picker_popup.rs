use ratatui::{layout::Rect, Frame};

use crate::domain::info_picker_state::{InfoPickerEntry, InfoPickerState};

use super::link_picker_popup::{render_picker, PickerRow};

const FOOTER: [&str; 2] = ["j/k navigate, Enter or I open", "Press q or Esc to close"];

pub fn render_info_picker(frame: &mut Frame<'_>, area: Rect, state: &InfoPickerState) {
    render_picker(
        frame,
        area,
        " Info ",
        &rows(state),
        state.selected_index(),
        &FOOTER,
    );
}

fn rows(state: &InfoPickerState) -> Vec<PickerRow> {
    state.entries().iter().map(row).collect()
}

fn row(entry: &InfoPickerEntry) -> PickerRow {
    match entry {
        InfoPickerEntry::Subject { label, .. } => PickerRow::plain(label.clone()),
        InfoPickerEntry::OriginalSender { name, .. } => {
            PickerRow::plain(format!("Forwarded from {name}"))
        }
        InfoPickerEntry::HiddenOriginalSender { name } => PickerRow {
            label: format!("Forwarded from {name}"),
            note: " (hidden account)",
            muted: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{backend::TestBackend, Terminal};

    use super::*;
    use crate::domain::chat_info_state::ChatInfoSubject;

    fn rendered(state: &InfoPickerState) -> String {
        rendered_at_width(state, 60)
    }

    fn rendered_at_width(state: &InfoPickerState, width: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, 20)).unwrap();
        terminal
            .draw(|frame| render_info_picker(frame, frame.area(), state))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        buffer
            .content()
            .chunks(usize::from(buffer.area.width))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn lists_the_sender_and_mentions_under_the_info_title() {
        let state = InfoPickerState::new(vec![
            InfoPickerEntry::Subject {
                label: "Bob".to_owned(),
                subject: ChatInfoSubject::User(7),
            },
            InfoPickerEntry::Subject {
                label: "@alice".to_owned(),
                subject: ChatInfoSubject::Mention("alice".to_owned()),
            },
        ]);

        let screen = rendered(&state);

        let position = |needle: &str| {
            screen
                .find(needle)
                .unwrap_or_else(|| panic!("{needle:?} is not on screen:\n{screen}"))
        };
        assert!(position(" Info ") < position("Bob"));
        assert!(position("Bob") < position("@alice"));
        assert!(position("@alice") < position("j/k navigate, Enter or I open"));
        position("Press q or Esc to close");
    }

    #[test]
    fn original_sender_row_says_forwarded_from() {
        let state = InfoPickerState::new(vec![InfoPickerEntry::OriginalSender {
            name: "Carol".to_owned(),
            subject: ChatInfoSubject::User(8),
        }]);

        let screen = rendered(&state);

        assert!(screen.contains("Forwarded from Carol "), "{screen}");
        assert!(!screen.contains("hidden account"), "{screen}");
    }

    #[test]
    fn hidden_original_sender_row_keeps_its_note_in_a_narrow_popup() {
        let state = InfoPickerState::new(vec![InfoPickerEntry::HiddenOriginalSender {
            name: "Carol with a very long name".to_owned(),
        }]);

        let wide = rendered_at_width(&state, 120);
        assert!(
            wide.contains("Forwarded from Carol with a very long name (hidden account)"),
            "{wide}"
        );
        let narrow = rendered_at_width(&state, 50);
        assert!(
            narrow.contains("Forwarded from… (hidden account)"),
            "{narrow}"
        );
    }
}
