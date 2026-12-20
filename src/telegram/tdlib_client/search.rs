use super::types::TdLibError;
use super::TdLibClient;

impl TdLibClient {
    /// Finds known chats by title and username via `searchChats`; an offline
    /// request.
    pub fn search_chats(&self, query: &str, limit: i32) -> Result<Vec<i64>, TdLibError> {
        let client_id = self.client_id;
        let query = query.to_owned();

        self.block_on_request("searchChats", async {
            let tdlib_rs::enums::Chats::Chats(chats) =
                tdlib_rs::functions::search_chats(query, limit, client_id).await?;
            Ok(chats.chat_ids)
        })
    }

    /// Finds the user's chats by title and username via
    /// `searchChatsOnServer`.
    pub fn search_chats_on_server(&self, query: &str, limit: i32) -> Result<Vec<i64>, TdLibError> {
        let client_id = self.client_id;
        let query = query.to_owned();

        self.block_on_request("searchChatsOnServer", async {
            let tdlib_rs::enums::Chats::Chats(chats) =
                tdlib_rs::functions::search_chats_on_server(query, limit, client_id).await?;
            Ok(chats.chat_ids)
        })
    }

    /// Finds public chats by username and title via `searchPublicChats`.
    /// TDLib leaves out the chats of the chat list and private chats with
    /// contacts, and chooses the number of results itself.
    pub fn search_public_chats(&self, query: &str) -> Result<Vec<i64>, TdLibError> {
        let client_id = self.client_id;
        let query = query.to_owned();

        self.block_on_request("searchPublicChats", async {
            let tdlib_rs::enums::Chats::Chats(chats) =
                tdlib_rs::functions::search_public_chats(query, client_id).await?;
            Ok(chats.chat_ids)
        })
    }

    /// Tells what an internal link leads to via `getInternalLinkType`: an
    /// offline request, which fails for text that is no internal link.
    pub fn get_internal_link_type(
        &self,
        link: &str,
    ) -> Result<tdlib_rs::enums::InternalLinkType, TdLibError> {
        let client_id = self.client_id;
        let link = link.to_owned();

        self.block_on_request("getInternalLinkType", async {
            Ok(tdlib_rs::functions::get_internal_link_type(link, client_id).await?)
        })
    }

    /// Finds contacts by name and username via `searchContacts`; returns
    /// user ids.
    pub fn search_contacts(&self, query: &str, limit: i32) -> Result<Vec<i64>, TdLibError> {
        let client_id = self.client_id;
        let query = query.to_owned();

        self.block_on_request("searchContacts", async {
            let tdlib_rs::enums::Users::Users(users) =
                tdlib_rs::functions::search_contacts(query, limit, client_id).await?;
            Ok(users.user_ids)
        })
    }

    /// Returns the private chat with a user via `createPrivateChat` with
    /// `force`: no server request, so only the chat's id, type and title are
    /// reliable. Such a chat joins no chat list.
    pub fn create_private_chat_offline(
        &self,
        user_id: i64,
    ) -> Result<tdlib_rs::types::Chat, TdLibError> {
        let client_id = self.client_id;

        self.block_on_request("createPrivateChat", async {
            let tdlib_rs::enums::Chat::Chat(chat) =
                tdlib_rs::functions::create_private_chat(user_id, true, client_id).await?;
            Ok(chat)
        })
    }

    /// Finds messages in all chats except secret ones via `searchMessages`,
    /// newest first: the main list and the archive alike, without filters.
    /// `offset` is empty for the first page, or the `next_offset` of the
    /// page before.
    pub fn search_messages(
        &self,
        query: &str,
        offset: &str,
        limit: i32,
    ) -> Result<tdlib_rs::types::FoundMessages, TdLibError> {
        let client_id = self.client_id;
        let query = query.to_owned();
        let offset = offset.to_owned();

        self.block_on_request("searchMessages", async {
            let tdlib_rs::enums::FoundMessages::FoundMessages(found) =
                tdlib_rs::functions::search_messages(
                    None, query, offset, limit, None, None, 0, 0, client_id,
                )
                .await?;
            Ok(found)
        })
    }

    /// Finds messages of one chat, or of one forum topic of it, via
    /// `searchChatMessages`, newest first, without a sender. `filter` narrows
    /// the search to one kind of messages. `from_message_id` is 0 for the
    /// first page, or the `next_from_message_id` of the page before. Secret
    /// chats are not searched this way.
    pub fn search_chat_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        query: &str,
        filter: Option<tdlib_rs::enums::SearchMessagesFilter>,
        from_message_id: i64,
        limit: i32,
    ) -> Result<tdlib_rs::types::FoundChatMessages, TdLibError> {
        let client_id = self.client_id;
        let query = query.to_owned();
        let topic = topic_id.map(forum_topic);

        self.block_on_request("searchChatMessages", async {
            let tdlib_rs::enums::FoundChatMessages::FoundChatMessages(found) =
                tdlib_rs::functions::search_chat_messages(
                    chat_id,
                    topic,
                    query,
                    None,
                    from_message_id,
                    0,
                    limit,
                    filter,
                    client_id,
                )
                .await?;
            Ok(found)
        })
    }

    /// Counts the messages of one kind in a chat, or in one forum topic of
    /// it, via `getChatMessageCount`, asking the server when TDLib does not
    /// know the number.
    pub fn get_chat_message_count(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        filter: tdlib_rs::enums::SearchMessagesFilter,
    ) -> Result<i32, TdLibError> {
        let client_id = self.client_id;
        let topic = topic_id.map(forum_topic);

        self.block_on_request("getChatMessageCount", async {
            let tdlib_rs::enums::Count::Count(count) = tdlib_rs::functions::get_chat_message_count(
                chat_id, topic, filter, false, client_id,
            )
            .await?;
            Ok(count.count)
        })
    }
}

fn forum_topic(forum_topic_id: i32) -> tdlib_rs::enums::MessageTopic {
    tdlib_rs::enums::MessageTopic::Forum(tdlib_rs::types::MessageTopicForum { forum_topic_id })
}
