use tdlib_rs::enums::{ButtonStyle, InlineKeyboardButtonType as Td, ReplyMarkup};
use tdlib_rs::types::{
    InlineKeyboardButton, InlineKeyboardButtonTypeCallback, InlineKeyboardButtonTypeCopyText,
    InlineKeyboardButtonTypeUrl, InlineKeyboardButtonTypeUser, InlineKeyboardButtonTypeWebApp,
    ReplyMarkupForceReply, ReplyMarkupInlineKeyboard,
};

use crate::domain::message::{ButtonAction, MessageButton, UnsupportedButton};
use crate::telegram::tdlib_mappers::{map_message_buttons, map_tdlib_message_to_domain};

use super::make_test_message;

fn td_button(text: &str, r#type: Td) -> InlineKeyboardButton {
    InlineKeyboardButton {
        text: text.to_owned(),
        icon_custom_emoji_id: 0,
        style: ButtonStyle::Default,
        r#type,
    }
}

fn inline_keyboard(rows: Vec<Vec<InlineKeyboardButton>>) -> ReplyMarkup {
    ReplyMarkup::InlineKeyboard(ReplyMarkupInlineKeyboard { rows })
}

fn button(label: &str, action: ButtonAction) -> MessageButton {
    MessageButton {
        label: label.to_owned(),
        action,
    }
}

#[test]
fn buttons_keep_the_rows_of_the_bot() {
    let markup = inline_keyboard(vec![
        vec![
            td_button(
                "Yes",
                Td::Callback(InlineKeyboardButtonTypeCallback {
                    data: "eWVz".to_owned(),
                }),
            ),
            td_button(
                "Site",
                Td::Url(InlineKeyboardButtonTypeUrl {
                    url: "https://example.com".to_owned(),
                }),
            ),
        ],
        vec![td_button(
            "Code",
            Td::CopyText(InlineKeyboardButtonTypeCopyText {
                text: "1234".to_owned(),
            }),
        )],
    ]);

    let buttons = map_message_buttons(Some(&markup), |_| None);

    assert_eq!(
        buttons,
        vec![
            vec![
                button(
                    "Yes",
                    ButtonAction::Callback {
                        data: "eWVz".to_owned()
                    }
                ),
                button("Site", ButtonAction::Url("https://example.com".to_owned())),
            ],
            vec![button("Code", ButtonAction::CopyText("1234".to_owned()))],
        ]
    );
}

#[test]
fn user_button_carries_the_name_of_the_user() {
    let user = || {
        td_button(
            "Author",
            Td::User(InlineKeyboardButtonTypeUser { user_id: 7 }),
        )
    };

    let known = map_message_buttons(Some(&inline_keyboard(vec![vec![user()]])), |id| {
        (id == 7).then(|| "Alice".to_owned())
    });
    let unknown = map_message_buttons(Some(&inline_keyboard(vec![vec![user()]])), |_| None);

    let action = |name: &str| ButtonAction::User {
        user_id: 7,
        name: name.to_owned(),
    };
    assert_eq!(known[0][0].action, action("Alice"));
    assert_eq!(unknown[0][0].action, action("User#7"));
}

#[test]
fn buttons_rtg_cannot_press_are_kept_as_unsupported() {
    let markup = inline_keyboard(vec![vec![
        td_button(
            "App",
            Td::WebApp(InlineKeyboardButtonTypeWebApp {
                url: "https://app.example.com".to_owned(),
            }),
        ),
        td_button("Play", Td::CallbackGame),
        td_button("Pay", Td::Buy),
    ]]);

    let actions: Vec<ButtonAction> = map_message_buttons(Some(&markup), |_| None)
        .remove(0)
        .into_iter()
        .map(|button| button.action)
        .collect();

    assert_eq!(
        actions,
        vec![
            ButtonAction::Unsupported(UnsupportedButton::WebApp),
            ButtonAction::Unsupported(UnsupportedButton::Game),
            ButtonAction::Unsupported(UnsupportedButton::Buy),
        ]
    );
}

#[test]
fn other_reply_markup_gives_no_buttons() {
    let force_reply = ReplyMarkup::ForceReply(ReplyMarkupForceReply {
        is_personal: false,
        input_field_placeholder: String::new(),
    });

    assert!(map_message_buttons(Some(&force_reply), |_| None).is_empty());
    assert!(map_message_buttons(None, |_| None).is_empty());
}

#[test]
fn mapped_message_carries_its_buttons() {
    let mut msg = make_test_message(1, "Pick one", false);
    msg.reply_markup = Some(inline_keyboard(vec![vec![td_button(
        "Site",
        Td::Url(InlineKeyboardButtonTypeUrl {
            url: "https://example.com".to_owned(),
        }),
    )]]));

    let mapped = map_tdlib_message_to_domain(&msg, "Bot".to_owned(), None, None, |_| None);

    assert_eq!(
        mapped.buttons,
        vec![vec![button(
            "Site",
            ButtonAction::Url("https://example.com".to_owned())
        )]]
    );
}
