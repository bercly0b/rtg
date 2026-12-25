use super::*;

fn entry(path: &str, modified_unix_s: i64) -> FileEntry {
    FileEntry {
        path: path.to_owned(),
        size: 1,
        modified_unix_s,
    }
}

fn visible_paths(picker: &FilePickerState) -> Vec<&str> {
    (0..picker.visible_len())
        .filter_map(|i| picker.visible_entry(i))
        .map(|entry| entry.path.as_str())
        .collect()
}

fn type_query(picker: &mut FilePickerState, query: &str) {
    query.chars().for_each(|ch| picker.insert_char(ch));
}

#[test]
fn newest_file_comes_first_whatever_order_the_command_names_them_in() {
    let mut picker = FilePickerState::new(1, None);

    picker.add_entries(vec![entry("/d/old.png", 100), entry("/d/new.png", 300)]);
    picker.add_entries(vec![entry("/d/mid.png", 200)]);

    assert_eq!(
        visible_paths(&picker),
        ["/d/new.png", "/d/mid.png", "/d/old.png"]
    );
    assert_eq!(picker.selected(), Some(&entry("/d/new.png", 300)));
}

#[test]
fn an_empty_picker_has_nothing_selected() {
    let picker = FilePickerState::new(1, None);

    assert_eq!(picker.selected_index(), None);
    assert_eq!(picker.selected(), None);
}

#[test]
fn query_keeps_files_whose_path_holds_every_word_ignoring_case() {
    let mut picker = FilePickerState::new(1, None);
    picker.add_entries(vec![
        entry("/home/me/Desktop/shot.png", 3),
        entry("/home/me/Desktop/notes.txt", 2),
        entry("/home/me/Downloads/photo.PNG", 1),
    ]);

    type_query(&mut picker, "desk png");

    assert_eq!(visible_paths(&picker), ["/home/me/Desktop/shot.png"]);
}

#[cfg(windows)]
#[test]
fn home_directory_is_shortened_in_a_windows_path() {
    let picker = FilePickerState::new(1, Some(r"C:\Users\me".to_owned()));

    assert_eq!(
        picker.display_path(&entry(r"C:\Users\me\Desktop\shot.png", 2)),
        r"~\Desktop\shot.png"
    );
}

#[test]
fn query_does_not_match_the_home_directory_hidden_behind_the_tilde() {
    let mut picker = FilePickerState::new(1, Some("/home/me".to_owned()));
    picker.add_entries(vec![
        entry("/home/me/Desktop/shot.png", 2),
        entry("/home/me/Desktop/home.txt", 1),
    ]);
    assert_eq!(
        picker.display_path(&entry("/home/me/Desktop/shot.png", 2)),
        "~/Desktop/shot.png"
    );
    assert_eq!(
        picker.display_path(&entry("/home/merlin/a.png", 2)),
        "/home/merlin/a.png"
    );

    type_query(&mut picker, "home");

    assert_eq!(visible_paths(&picker), ["/home/me/Desktop/home.txt"]);
}

#[test]
fn a_file_named_twice_is_listed_once() {
    let mut picker = FilePickerState::new(1, None);

    picker.add_entries(vec![entry("/d/a.png", 2), entry("/d/b.png", 1)]);
    picker.add_entries(vec![entry("/d/a.png", 2)]);

    assert_eq!(visible_paths(&picker), ["/d/a.png", "/d/b.png"]);
}

#[test]
fn deleting_the_query_brings_the_files_back() {
    let mut picker = FilePickerState::new(1, None);
    picker.add_entries(vec![entry("/d/a.png", 2), entry("/d/b.txt", 1)]);
    type_query(&mut picker, "q");
    assert_eq!(picker.visible_len(), 0);

    picker.delete_char_before();

    assert_eq!(picker.query(), "");
    assert_eq!(picker.visible_len(), 2);
}

#[test]
fn selection_stops_at_both_ends() {
    let mut picker = FilePickerState::new(1, None);
    picker.add_entries(vec![entry("/d/a", 2), entry("/d/b", 1)]);

    picker.select_previous();
    assert_eq!(picker.selected_index(), Some(0));

    picker.select_next();
    picker.select_next();
    assert_eq!(picker.selected_index(), Some(1));
}

#[test]
fn changing_the_query_selects_the_newest_match() {
    let mut picker = FilePickerState::new(1, None);
    picker.add_entries(vec![entry("/d/a.png", 3), entry("/d/b.png", 2)]);
    picker.select_next();

    type_query(&mut picker, "png");

    assert_eq!(picker.selected(), Some(&entry("/d/a.png", 3)));
}

#[test]
fn selection_stays_on_the_newest_file_while_untouched() {
    let mut picker = FilePickerState::new(1, None);
    picker.add_entries(vec![entry("/d/a", 100)]);

    picker.add_entries(vec![entry("/d/b", 200)]);

    assert_eq!(picker.selected(), Some(&entry("/d/b", 200)));
}

#[test]
fn selection_follows_the_chosen_file_when_newer_files_arrive() {
    let mut picker = FilePickerState::new(1, None);
    picker.add_entries(vec![entry("/d/a", 300), entry("/d/b", 200)]);
    picker.select_next();

    picker.add_entries(vec![entry("/d/c", 400), entry("/d/d", 250)]);

    assert_eq!(picker.selected(), Some(&entry("/d/b", 200)));
    assert_eq!(picker.selected_index(), Some(3));
}

#[test]
fn finish_records_how_the_listing_ended() {
    let mut picker = FilePickerState::new(1, None);
    assert_eq!(picker.listing(), &FileListing::Running);

    picker.finish(None);
    assert_eq!(picker.listing(), &FileListing::Finished);

    picker.finish(Some("command not found: fd".to_owned()));
    assert_eq!(
        picker.listing(),
        &FileListing::Failed("command not found: fd".to_owned())
    );
}
