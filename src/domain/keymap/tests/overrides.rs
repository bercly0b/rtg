use super::*;

#[test]
fn key_pattern_parse_single() {
    assert_eq!(KeyPattern::parse("j"), Some(KeyPattern::single("j")));
    assert_eq!(KeyPattern::parse("?"), Some(KeyPattern::single("?")));
}

#[test]
fn key_pattern_parse_ctrl() {
    assert_eq!(
        KeyPattern::parse("Ctrl+C"),
        Some(KeyPattern::single_ctrl("c"))
    );
}

#[test]
fn key_pattern_parse_sequence() {
    assert_eq!(
        KeyPattern::parse("dd"),
        Some(KeyPattern::sequence(vec!["d", "d"]))
    );
    assert_eq!(
        KeyPattern::parse("gg"),
        Some(KeyPattern::sequence(vec!["g", "g"]))
    );
}

#[test]
fn key_pattern_parse_special() {
    assert_eq!(
        KeyPattern::parse("Enter"),
        Some(KeyPattern::single("enter"))
    );
    assert_eq!(KeyPattern::parse("Esc"), Some(KeyPattern::single("esc")));
}

#[test]
fn key_pattern_parse_empty() {
    assert_eq!(KeyPattern::parse(""), None);
}

#[test]
fn with_overrides_rebinds_action() {
    let mut overrides = std::collections::HashMap::new();
    overrides.insert("select_next_chat".to_owned(), "n".to_owned());
    let mut km = Keymap::with_overrides(&overrides);
    assert_eq!(
        km.resolve("n", false, KeyContext::ChatList),
        ResolveResult::Action(Action::SelectNextChat, 1)
    );
    assert_eq!(
        km.resolve("j", false, KeyContext::ChatList),
        ResolveResult::Unmatched
    );
}

#[test]
fn digit_override_takes_precedence_over_a_count_only_in_its_context() {
    let mut overrides = std::collections::HashMap::new();
    overrides.insert("select_next_chat".to_owned(), "3".to_owned());
    let mut km = Keymap::with_overrides(&overrides);
    assert_eq!(
        km.resolve("3", false, KeyContext::ChatList),
        ResolveResult::Action(Action::SelectNextChat, 1)
    );
    assert_eq!(
        km.resolve("3", false, KeyContext::Messages),
        ResolveResult::Pending
    );
    assert_eq!(
        km.resolve("j", false, KeyContext::Messages),
        ResolveResult::Action(Action::ScrollNextMessage, 3)
    );
}

#[test]
fn with_overrides_unknown_action_ignored() {
    let mut overrides = std::collections::HashMap::new();
    overrides.insert("nonexistent_action".to_owned(), "x".to_owned());
    let km = Keymap::with_overrides(&overrides);
    assert_eq!(km.bindings.len(), default_bindings().len());
}

#[test]
fn with_overrides_sequence() {
    let mut overrides = std::collections::HashMap::new();
    overrides.insert("delete_message".to_owned(), "xx".to_owned());
    let mut km = Keymap::with_overrides(&overrides);
    assert_eq!(
        km.resolve("x", false, KeyContext::Messages),
        ResolveResult::Pending
    );
    assert_eq!(
        km.resolve("x", false, KeyContext::Messages),
        ResolveResult::Action(Action::DeleteMessage, 1)
    );
}

#[test]
fn display_label_for_patterns() {
    assert_eq!(KeyPattern::single("j").display_label(), "j");
    assert_eq!(KeyPattern::single("enter").display_label(), "Enter");
    assert_eq!(KeyPattern::single_ctrl("c").display_label(), "Ctrl+C");
    assert_eq!(KeyPattern::sequence(vec!["d", "d"]).display_label(), "dd");
}

#[test]
fn every_action_is_found_by_its_config_name() {
    for action in Action::iter() {
        let name = <&str>::from(action);
        assert_eq!(action.display_name(), name);
        assert_eq!(Action::try_from(name), Ok(action));
        assert_eq!(
            Action::from_name(action.display_name()),
            Some(action),
            "{action:?}"
        );
    }
}

#[test]
fn open_link_action_keeps_its_old_config_name() {
    assert_eq!(Action::OpenLink.display_name(), "open_link_or_mention");
    assert_eq!(
        Action::from_name("open_link_or_mention"),
        Some(Action::OpenLink)
    );
    assert_eq!(
        Action::from_name("open_link_in_browser"),
        Some(Action::OpenLink)
    );
    assert_eq!(
        Action::try_from("open_link_in_browser"),
        Ok(Action::OpenLink)
    );
}

#[test]
fn action_conversion_rejects_unknown_names() {
    assert!(Action::try_from("nonexistent_action").is_err());
    assert_eq!(Action::from_name("nonexistent_action"), None);
}

#[test]
fn back_from_forum_can_be_remapped_via_override() {
    let mut overrides = std::collections::HashMap::new();
    overrides.insert("back_from_forum".to_owned(), "b".to_owned());
    let mut km = Keymap::with_overrides(&overrides);
    assert_eq!(
        km.resolve("b", false, KeyContext::ForumTopicList),
        ResolveResult::Action(Action::BackFromForum, 1)
    );
}
