use super::*;

fn work_folder() -> ChatFolders {
    ChatFolders {
        folders: vec![crate::domain::chat_folder::ChatFolder {
            id: 3,
            title: "Work".to_owned(),
        }],
        main_list_position: 0,
    }
}

#[test]
fn unread_chat_count_is_kept_per_chat_list() {
    let mut state = ShellState::default();
    assert!(state.unread_chat_counts().is_empty());

    state.set_unread_chat_count(ChatListKind::Archive, 3);
    state.set_unread_chat_count(ChatListKind::Folder(7), 1);
    state.set_unread_chat_count(ChatListKind::Archive, 2);

    assert_eq!(
        state.unread_chat_counts().get(&ChatListKind::Archive),
        Some(&2)
    );
    assert_eq!(
        state.unread_chat_counts().get(&ChatListKind::Folder(7)),
        Some(&1)
    );
    assert_eq!(state.unread_chat_counts().get(&ChatListKind::Main), None);
}

#[test]
fn chat_folder_picker_opens_without_folders() {
    let mut state = ShellState::default();

    state.open_chat_folder_picker();

    assert!(state.chat_folder_picker().is_some());
}

#[test]
fn chat_folder_picker_opens_on_active_list() {
    let mut state = ShellState::default();
    state.set_chat_folders(work_folder());
    state.chat_list_mut().switch_to(ChatListKind::Folder(3));

    state.open_chat_folder_picker();

    let picker = state.chat_folder_picker().unwrap();
    assert_eq!(
        picker.selected().map(|entry| entry.list),
        Some(ChatListKind::Folder(3))
    );

    state.close_chat_folder_picker();
    assert!(state.chat_folder_picker().is_none());
}

#[test]
fn active_chat_list_title_follows_chat_list_kind() {
    let mut state = ShellState::default();
    state.set_chat_folders(work_folder());
    assert_eq!(state.active_chat_list_title(), None);

    state.chat_list_mut().switch_to(ChatListKind::Folder(3));
    assert_eq!(state.active_chat_list_title(), Some("Work"));

    state.set_chat_folders(ChatFolders::default());
    assert_eq!(state.active_chat_list_title(), None);

    state.chat_list_mut().switch_to(ChatListKind::Archive);
    assert_eq!(state.active_chat_list_title(), Some("Archive"));
}

#[test]
fn removing_active_folder_switches_chat_list_to_main() {
    let mut state = ShellState::default();
    state.set_chat_folders(work_folder());
    state.chat_list_mut().switch_to(ChatListKind::Folder(3));

    state.set_chat_folders(ChatFolders::default());

    assert_eq!(state.chat_list().kind(), ChatListKind::Main);
    assert_eq!(
        state.chat_list().ui_state(),
        crate::domain::chat_list_state::ChatListUiState::Loading
    );
}

#[test]
fn folders_update_keeps_existing_active_folder() {
    let mut state = ShellState::default();
    state.set_chat_folders(work_folder());
    state.chat_list_mut().switch_to(ChatListKind::Folder(3));
    state.chat_list_mut().set_ready(vec![chat(1, "Team")]);

    let mut renamed = work_folder();
    renamed.folders[0].title = "Job".to_owned();
    state.set_chat_folders(renamed);

    assert_eq!(state.chat_list().kind(), ChatListKind::Folder(3));
    assert_eq!(state.chat_list().chats().len(), 1);
    assert_eq!(state.active_chat_list_title(), Some("Job"));
}

#[test]
fn folders_update_keeps_archive_open() {
    let mut state = ShellState::default();
    state.set_chat_folders(work_folder());
    state.chat_list_mut().switch_to(ChatListKind::Archive);
    state.chat_list_mut().set_ready(vec![chat(1, "Old")]);
    state.open_chat_folder_picker();

    state.set_chat_folders(ChatFolders::default());

    assert_eq!(state.chat_list().kind(), ChatListKind::Archive);
    assert_eq!(state.chat_list().chats().len(), 1);
    let picker = state.chat_folder_picker().unwrap();
    assert_eq!(
        picker.selected().map(|entry| entry.list),
        Some(ChatListKind::Archive)
    );
}

#[test]
fn picker_cursor_on_removed_folder_moves_to_active_list() {
    let folder = |id, title: &str| crate::domain::chat_folder::ChatFolder {
        id,
        title: title.to_owned(),
    };
    let mut state = ShellState::default();
    state.set_chat_folders(ChatFolders {
        folders: vec![folder(3, "Work"), folder(7, "Family")],
        main_list_position: 1,
    });
    state.chat_list_mut().switch_to(ChatListKind::Folder(3));
    state.open_chat_folder_picker();

    state.set_chat_folders(ChatFolders {
        folders: vec![folder(7, "Family")],
        main_list_position: 1,
    });

    let picker = state.chat_folder_picker().unwrap();
    assert_eq!(
        picker.selected().map(|entry| entry.list),
        Some(ChatListKind::Main)
    );
}
