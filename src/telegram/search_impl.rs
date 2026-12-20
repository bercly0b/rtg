use crate::{
    domain::global_search_state::{ChatScope, FoundChat, FoundMessagesPage, SearchedChat},
    usecases::global_search::{GlobalSearchError, GlobalSearchSource},
};

use super::TelegramAdapter;

impl GlobalSearchSource for TelegramAdapter {
    fn search_chats(
        &self,
        query: &str,
        scope: ChatScope,
    ) -> Result<Vec<FoundChat>, GlobalSearchError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.search_chats(query, scope),
            None => Err(GlobalSearchError::Unavailable),
        }
    }

    fn search_messages(
        &self,
        query: &str,
        offset: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.search_messages(query, offset),
            None => Err(GlobalSearchError::Unavailable),
        }
    }

    fn search_chat_messages(
        &self,
        chat: SearchedChat,
        query: &str,
        offset: &str,
    ) -> Result<FoundMessagesPage, GlobalSearchError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.search_chat_messages(chat, query, offset),
            None => Err(GlobalSearchError::Unavailable),
        }
    }

    fn public_chat_username(&self, link: &str) -> Option<String> {
        self.tdlib_backend.as_ref()?.public_chat_username(link)
    }

    fn look_up_username(&self, username: &str) -> Result<Option<FoundChat>, GlobalSearchError> {
        match self.tdlib_backend.as_ref() {
            Some(backend) => backend.look_up_username(username),
            None => Err(GlobalSearchError::Unavailable),
        }
    }
}
