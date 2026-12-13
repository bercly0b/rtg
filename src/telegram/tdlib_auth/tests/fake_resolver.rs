use std::collections::HashMap;
use std::sync::Mutex;

use tdlib_rs::types::{Chat, User};

use crate::telegram::tdlib_auth::chat_list::ChatDataResolver;
use crate::telegram::tdlib_cache::TdLibCache;
use crate::telegram::tdlib_client::TdLibError;

pub(in crate::telegram::tdlib_auth) struct FakeResolver {
    pub(in crate::telegram::tdlib_auth) cache: TdLibCache,
    chats: HashMap<i64, Chat>,
    users: HashMap<i64, User>,
    get_chat_calls: Mutex<Vec<i64>>,
    get_user_calls: Mutex<Vec<i64>>,
}

impl FakeResolver {
    pub(in crate::telegram::tdlib_auth) fn new() -> Self {
        Self {
            cache: TdLibCache::new(),
            chats: HashMap::new(),
            users: HashMap::new(),
            get_chat_calls: Mutex::new(Vec::new()),
            get_user_calls: Mutex::new(Vec::new()),
        }
    }

    pub(in crate::telegram::tdlib_auth) fn with_cached_chat(self, chat: Chat) -> Self {
        self.cache.upsert_chat(chat);
        self
    }

    pub(in crate::telegram::tdlib_auth) fn with_cached_user(self, user: User) -> Self {
        self.cache.upsert_user(user);
        self
    }

    pub(in crate::telegram::tdlib_auth) fn with_tdlib_chat(mut self, chat: Chat) -> Self {
        self.chats.insert(chat.id, chat);
        self
    }

    pub(in crate::telegram::tdlib_auth) fn with_tdlib_user(mut self, user: User) -> Self {
        self.users.insert(user.id, user);
        self
    }

    pub(in crate::telegram::tdlib_auth) fn get_chat_call_count(&self) -> usize {
        self.get_chat_calls.lock().unwrap().len()
    }

    pub(in crate::telegram::tdlib_auth) fn get_user_call_count(&self) -> usize {
        self.get_user_calls.lock().unwrap().len()
    }
}

impl ChatDataResolver for FakeResolver {
    fn cache(&self) -> &TdLibCache {
        &self.cache
    }

    fn get_chat(&self, chat_id: i64) -> Result<Chat, TdLibError> {
        self.get_chat_calls.lock().unwrap().push(chat_id);
        self.chats
            .get(&chat_id)
            .cloned()
            .ok_or(TdLibError::Request {
                code: 404,
                message: format!("chat {chat_id} not found"),
            })
    }

    fn get_user(&self, user_id: i64) -> Result<User, TdLibError> {
        self.get_user_calls.lock().unwrap().push(user_id);
        self.users
            .get(&user_id)
            .cloned()
            .ok_or(TdLibError::Request {
                code: 404,
                message: format!("user {user_id} not found"),
            })
    }
}
