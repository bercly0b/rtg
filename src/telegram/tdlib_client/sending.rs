use crate::domain::attachment::{AttachmentKind, MediaMetadata, OutgoingAttachment};

use super::types::TdLibError;
use super::TdLibClient;

impl TdLibClient {
    /// Sends a text message to a chat or forum topic.
    ///
    /// Pass `Some(forum_topic_id)` to post inside a specific topic of a
    /// forum supergroup; `None` posts to the chat itself (private, group,
    /// channel, or a non-forum supergroup).
    /// Returns the sent message (which may have a temporary ID until confirmed).
    pub fn send_message(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: &str,
        reply_to_message_id: Option<i64>,
    ) -> Result<tdlib_rs::types::Message, TdLibError> {
        let client_id = self.client_id;
        let text = text.to_owned();

        self.block_on_request("sendMessage", async {
            let formatted_text = tdlib_rs::types::FormattedText {
                text,
                entities: vec![],
            };

            let input_content = tdlib_rs::enums::InputMessageContent::InputMessageText(
                tdlib_rs::types::InputMessageText {
                    text: formatted_text,
                    link_preview_options: None,
                    clear_draft: true,
                },
            );

            let reply_to = reply_to_message_id.map(|msg_id| {
                tdlib_rs::enums::InputMessageReplyTo::Message(
                    tdlib_rs::types::InputMessageReplyToMessage {
                        message_id: msg_id,
                        quote: None,
                        checklist_task_id: 0,
                    },
                )
            });

            let message = tdlib_rs::functions::send_message(
                chat_id,
                topic_id.map(|id| {
                    tdlib_rs::enums::MessageTopic::Forum(tdlib_rs::types::MessageTopicForum {
                        forum_topic_id: id,
                    })
                }),
                reply_to,
                None, // options
                input_content,
                client_id,
            )
            .await?;

            match message {
                tdlib_rs::enums::Message::Message(m) => Ok(m),
            }
        })
    }

    /// Forwards a message into a chat or forum topic, keeping its original
    /// sender. Returns `None` when TDLib says the message cannot be forwarded.
    /// See [`send_message`](Self::send_message) for the `topic_id` semantics.
    pub fn forward_message(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_chat_id: i64,
        message_id: i64,
    ) -> Result<Option<tdlib_rs::types::Message>, TdLibError> {
        let client_id = self.client_id;

        self.block_on_request("forwardMessages", async {
            let messages = tdlib_rs::functions::forward_messages(
                chat_id,
                topic_id.map(|id| {
                    tdlib_rs::enums::MessageTopic::Forum(tdlib_rs::types::MessageTopicForum {
                        forum_topic_id: id,
                    })
                }),
                from_chat_id,
                vec![message_id],
                None,  // options
                false, // send_copy
                false, // remove_caption
                client_id,
            )
            .await?;

            match messages {
                tdlib_rs::enums::Messages::Messages(m) => {
                    Ok(m.messages.into_iter().next().flatten())
                }
            }
        })
    }

    /// Sends a voice note to a chat or forum topic.
    ///
    /// The voice note file must be Opus-encoded in an OGG container.
    /// See [`send_message`](Self::send_message) for the `topic_id` semantics.
    pub fn send_voice_note(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        file_path: &str,
        duration: i32,
        waveform: &str,
    ) -> Result<tdlib_rs::types::Message, TdLibError> {
        let client_id = self.client_id;
        let file_path = file_path.to_owned();
        let waveform = waveform.to_owned();

        self.block_on_request("sendMessage", async {
            let voice_note = tdlib_rs::enums::InputFile::Local(tdlib_rs::types::InputFileLocal {
                path: file_path,
            });

            let input_content = tdlib_rs::enums::InputMessageContent::InputMessageVoiceNote(
                tdlib_rs::types::InputMessageVoiceNote {
                    voice_note,
                    duration,
                    waveform,
                    caption: None,
                    self_destruct_type: None,
                },
            );

            let message = tdlib_rs::functions::send_message(
                chat_id,
                topic_id.map(|id| {
                    tdlib_rs::enums::MessageTopic::Forum(tdlib_rs::types::MessageTopicForum {
                        forum_topic_id: id,
                    })
                }),
                None, // reply_to
                None, // options
                input_content,
                client_id,
            )
            .await?;

            match message {
                tdlib_rs::enums::Message::Message(m) => Ok(m),
            }
        })
    }

    /// Sends a local file to a chat or forum topic, as the attachment kind
    /// `attachment.kind`. `metadata` goes along with a video, an audio
    /// file and an animation; zero and empty tell TDLib a value is unknown.
    ///
    /// See [`send_message`](Self::send_message) for the `topic_id` semantics.
    /// Returns as soon as TDLib has queued the message: the upload goes on
    /// in the background.
    pub fn send_attachment(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        attachment: &OutgoingAttachment,
        metadata: &MediaMetadata,
    ) -> Result<tdlib_rs::types::Message, TdLibError> {
        let client_id = self.client_id;
        let attachment = attachment.clone();
        let metadata = metadata.clone();

        self.block_on_request("sendMessage", async {
            let file = tdlib_rs::enums::InputFile::Local(tdlib_rs::types::InputFileLocal {
                path: attachment.path,
            });
            let caption =
                (!attachment.caption.is_empty()).then(|| tdlib_rs::types::FormattedText {
                    text: attachment.caption,
                    entities: vec![],
                });

            let input_content = match attachment.kind {
                AttachmentKind::Photo { width, height } => {
                    tdlib_rs::enums::InputMessageContent::InputMessagePhoto(
                        tdlib_rs::types::InputMessagePhoto {
                            photo: file,
                            thumbnail: None,
                            added_sticker_file_ids: vec![],
                            width: i32::try_from(width).unwrap_or(0),
                            height: i32::try_from(height).unwrap_or(0),
                            caption,
                            show_caption_above_media: false,
                            self_destruct_type: None,
                            has_spoiler: false,
                        },
                    )
                }
                AttachmentKind::Video => {
                    tdlib_rs::enums::InputMessageContent::InputMessageVideo(
                        tdlib_rs::types::InputMessageVideo {
                            video: file,
                            thumbnail: None,
                            cover: None,
                            start_timestamp: 0,
                            added_sticker_file_ids: vec![],
                            duration: metadata.duration_secs,
                            width: metadata.width,
                            height: metadata.height,
                            // Streaming needs the index at the start of the
                            // file, which is not checked.
                            supports_streaming: false,
                            caption,
                            show_caption_above_media: false,
                            self_destruct_type: None,
                            has_spoiler: false,
                        },
                    )
                }
                AttachmentKind::Audio => tdlib_rs::enums::InputMessageContent::InputMessageAudio(
                    tdlib_rs::types::InputMessageAudio {
                        audio: file,
                        album_cover_thumbnail: None,
                        duration: metadata.duration_secs,
                        title: metadata.title,
                        performer: metadata.performer,
                        caption,
                    },
                ),
                AttachmentKind::Animation => {
                    tdlib_rs::enums::InputMessageContent::InputMessageAnimation(
                        tdlib_rs::types::InputMessageAnimation {
                            animation: file,
                            thumbnail: None,
                            added_sticker_file_ids: vec![],
                            duration: metadata.duration_secs,
                            width: metadata.width,
                            height: metadata.height,
                            caption,
                            show_caption_above_media: false,
                            has_spoiler: false,
                        },
                    )
                }
                AttachmentKind::Document => {
                    tdlib_rs::enums::InputMessageContent::InputMessageDocument(
                        tdlib_rs::types::InputMessageDocument {
                            document: file,
                            thumbnail: None,
                            disable_content_type_detection: false,
                            caption,
                        },
                    )
                }
            };

            let reply_to = attachment.reply_to.map(|reply| {
                tdlib_rs::enums::InputMessageReplyTo::Message(
                    tdlib_rs::types::InputMessageReplyToMessage {
                        message_id: reply.message_id,
                        quote: None,
                        checklist_task_id: 0,
                    },
                )
            });

            let message = tdlib_rs::functions::send_message(
                chat_id,
                topic_id.map(|id| {
                    tdlib_rs::enums::MessageTopic::Forum(tdlib_rs::types::MessageTopicForum {
                        forum_topic_id: id,
                    })
                }),
                reply_to,
                None, // options
                input_content,
                client_id,
            )
            .await?;

            match message {
                tdlib_rs::enums::Message::Message(m) => Ok(m),
            }
        })
    }

    /// Whether the account has Telegram Premium (TDLib option `is_premium`).
    pub fn is_premium(&self) -> Result<bool, TdLibError> {
        let client_id = self.client_id;

        self.block_on_request("getOption", async {
            let value = tdlib_rs::functions::get_option("is_premium".to_owned(), client_id).await?;
            Ok(matches!(
                value,
                tdlib_rs::enums::OptionValue::Boolean(tdlib_rs::types::OptionValueBoolean {
                    value: true
                })
            ))
        })
    }

    pub fn edit_message_text(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
    ) -> Result<(), TdLibError> {
        let client_id = self.client_id;
        let text = text.to_owned();

        self.block_on_request("editMessageText", async {
            let formatted_text = tdlib_rs::types::FormattedText {
                text,
                entities: vec![],
            };

            let input_content = tdlib_rs::enums::InputMessageContent::InputMessageText(
                tdlib_rs::types::InputMessageText {
                    text: formatted_text,
                    link_preview_options: None,
                    clear_draft: true,
                },
            );

            tdlib_rs::functions::edit_message_text(chat_id, message_id, input_content, client_id)
                .await
                .map(|_| ())
                .map_err(TdLibError::from)
        })
    }
}
