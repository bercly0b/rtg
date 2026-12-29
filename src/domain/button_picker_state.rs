use super::message::MessageButton;

/// The message buttons of one message, laid out in the bot's rows, with one
/// of them selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonPickerState {
    chat_id: i64,
    message_id: i64,
    rows: Vec<Vec<MessageButton>>,
    row: usize,
    column: usize,
}

impl ButtonPickerState {
    pub fn new(chat_id: i64, message_id: i64, rows: Vec<Vec<MessageButton>>) -> Self {
        Self {
            chat_id,
            message_id,
            rows,
            row: 0,
            column: 0,
        }
    }

    pub fn chat_id(&self) -> i64 {
        self.chat_id
    }

    pub fn message_id(&self) -> i64 {
        self.message_id
    }

    pub fn rows(&self) -> &[Vec<MessageButton>] {
        &self.rows
    }

    /// Row and column of the selected button.
    pub fn selected_position(&self) -> (usize, usize) {
        (self.row, self.column)
    }

    pub fn selected(&self) -> Option<&MessageButton> {
        self.rows.get(self.row)?.get(self.column)
    }

    pub fn select_left(&mut self) {
        self.column = self.column.saturating_sub(1);
    }

    pub fn select_right(&mut self) {
        self.column += 1;
        self.keep_column_in_row();
    }

    pub fn select_up(&mut self) {
        self.row = self.row.saturating_sub(1);
        self.keep_column_in_row();
    }

    pub fn select_down(&mut self) {
        self.row = (self.row + 1).min(self.rows.len().saturating_sub(1));
        self.keep_column_in_row();
    }

    /// Shows the buttons the bot replaced the old ones with. The selection
    /// stays in its row and column, or as near to them as the new rows let it.
    pub fn replace_rows(&mut self, rows: Vec<Vec<MessageButton>>) {
        self.rows = rows;
        self.row = self.row.min(self.rows.len().saturating_sub(1));
        self.keep_column_in_row();
    }

    fn keep_column_in_row(&mut self) {
        let row_len = self.rows.get(self.row).map_or(0, Vec::len);
        self.column = self.column.min(row_len.saturating_sub(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::message::ButtonAction;

    fn button(label: &str) -> MessageButton {
        MessageButton {
            label: label.to_owned(),
            action: ButtonAction::Callback {
                data: label.to_owned(),
            },
        }
    }

    fn rows(labels: &[&[&str]]) -> Vec<Vec<MessageButton>> {
        labels
            .iter()
            .map(|row| row.iter().map(|label| button(label)).collect())
            .collect()
    }

    /// Three buttons, then one, then two.
    fn picker() -> ButtonPickerState {
        ButtonPickerState::new(1, 10, rows(&[&["a", "b", "c"], &["d"], &["e", "f"]]))
    }

    fn selected_label(picker: &ButtonPickerState) -> &str {
        &picker.selected().unwrap().label
    }

    #[test]
    fn opens_with_the_first_button_selected() {
        assert_eq!(selected_label(&picker()), "a");
    }

    #[test]
    fn selection_moves_along_a_row_and_stops_at_its_ends() {
        let mut picker = picker();

        picker.select_left();
        assert_eq!(selected_label(&picker), "a");

        picker.select_right();
        picker.select_right();
        picker.select_right();
        assert_eq!(selected_label(&picker), "c");
    }

    #[test]
    fn selection_moves_between_rows_and_stops_at_the_first_and_last() {
        let mut picker = picker();

        picker.select_up();
        assert_eq!(selected_label(&picker), "a");

        picker.select_down();
        picker.select_down();
        picker.select_down();
        assert_eq!(selected_label(&picker), "e");
    }

    #[test]
    fn column_is_cut_to_the_length_of_a_shorter_row() {
        let mut picker = picker();
        picker.select_right();
        picker.select_right();

        picker.select_down();
        assert_eq!(selected_label(&picker), "d");

        picker.select_down();
        assert_eq!(selected_label(&picker), "e");
    }

    #[test]
    fn replaced_rows_keep_the_selection_in_its_row_and_column() {
        let mut picker = picker();
        picker.select_down();
        picker.select_down();
        picker.select_right();

        picker.replace_rows(rows(&[&["1", "2"], &["3", "4"], &["prev", "next"]]));

        assert_eq!(selected_label(&picker), "next");
    }

    #[test]
    fn replaced_rows_cut_the_selection_to_what_is_left() {
        let mut picker = picker();
        picker.select_down();
        picker.select_down();
        picker.select_right();

        picker.replace_rows(rows(&[&["1", "2"], &["only"]]));

        assert_eq!(selected_label(&picker), "only");
    }
}
