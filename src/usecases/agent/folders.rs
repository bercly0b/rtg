use serde::Serialize;

use crate::domain::chat_folder::ChatListKind;

use super::{AgentError, ChatLists, ChatListsSource};

/// The chat list a command works on, as the agent names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatListChoice {
    Main,
    Archive,
    /// A folder by its ID or by its exact title, ignoring case.
    Folder(String),
}

impl ChatListChoice {
    pub(super) fn resolve(&self, lists: &ChatLists) -> Result<ChatListKind, AgentError> {
        let name = match self {
            Self::Main => return Ok(ChatListKind::Main),
            Self::Archive => return Ok(ChatListKind::Archive),
            Self::Folder(name) => name,
        };

        let folders = &lists.folders.folders;
        let by_id = name
            .parse::<i32>()
            .ok()
            .and_then(|id| folders.iter().find(|folder| folder.id == id));
        let lowercased = name.to_lowercase();
        by_id
            .or_else(|| {
                folders
                    .iter()
                    .find(|folder| folder.title.to_lowercase() == lowercased)
            })
            .map(|folder| ChatListKind::Folder(folder.id))
            .ok_or_else(|| AgentError::folder_not_found(name))
    }
}

#[derive(Debug, Serialize)]
struct UnreadChats {
    #[serde(skip_serializing_if = "Option::is_none")]
    unread_chat_count: Option<u32>,
}

#[derive(Debug, Serialize)]
struct FolderJson {
    id: i32,
    title: String,
    #[serde(flatten)]
    unread: UnreadChats,
}

/// The answer of `rtg agent folders`.
#[derive(Debug, Serialize)]
pub struct FoldersAnswer {
    main: UnreadChats,
    archive: UnreadChats,
    folders: Vec<FolderJson>,
}

pub fn folders(source: &impl ChatListsSource) -> Result<FoldersAnswer, AgentError> {
    let lists = source.chat_lists();
    let unread = |list: ChatListKind| UnreadChats {
        unread_chat_count: lists.unread_chat_counts.get(&list).copied(),
    };

    Ok(FoldersAnswer {
        main: unread(ChatListKind::Main),
        archive: unread(ChatListKind::Archive),
        folders: lists
            .folders
            .folders
            .iter()
            .map(|folder| FolderJson {
                id: folder.id,
                title: folder.title.clone(),
                unread: unread(ChatListKind::Folder(folder.id)),
            })
            .collect(),
    })
}
