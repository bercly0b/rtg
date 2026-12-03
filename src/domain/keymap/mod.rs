mod action;
mod default_bindings;
mod help;
mod key_pattern;

use std::time::{Duration, Instant};

pub use action::Action;
use default_bindings::default_bindings;
pub use key_pattern::KeyPattern;

const SEQUENCE_TIMEOUT: Duration = Duration::from_secs(1);
const MAXIMUM_MULTIPLIER: u64 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyContext {
    ChatList,
    ForumTopicList,
    Messages,
    Global,
}

impl KeyContext {
    fn permits_multiplier(&self) -> bool {
        // explicitly permit in contexts (this is for future proofing)
        matches!(self, Self::ChatList | Self::ForumTopicList | Self::Messages)
    }
}

#[derive(Debug, Clone)]
pub struct KeyBinding {
    pub pattern: KeyPattern,
    pub action: Action,
    pub context: KeyContext,
}

#[derive(Debug, Clone)]
pub struct Keymap {
    bindings: Vec<KeyBinding>,
    pending_keys: Vec<String>,
    pending_multiplier: Option<u64>,
    pending_since: Option<Instant>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self {
            bindings: default_bindings(),
            pending_keys: Vec::new(),
            pending_multiplier: None,
            pending_since: None,
        }
    }
}

impl Keymap {
    pub fn with_overrides(overrides: &std::collections::HashMap<String, String>) -> Self {
        let mut keymap = Self::default();
        for (action_name, key_str) in overrides {
            let Some(action) = Action::from_name(action_name) else {
                tracing::warn!(
                    action_name,
                    key_str,
                    "unknown action in key config, skipping"
                );
                continue;
            };
            let Some(pattern) = KeyPattern::parse(key_str) else {
                tracing::warn!(
                    action_name,
                    key_str,
                    "invalid key pattern in config, skipping"
                );
                continue;
            };
            keymap.rebind(action, pattern);
        }
        keymap
    }

    pub fn resolve(&mut self, key: &str, ctrl: bool, context: KeyContext) -> ResolveResult {
        if self.sequence_timed_out() {
            self.pending_keys.clear();
            self.pending_multiplier = None;
            self.pending_since = None;
        }

        // we don't treat numeric keybinds as multipliers
        if let Some(parsed) = Self::key_is_multiplier(key) {
            if !ctrl
                && !self.has_pending()
                && self.find_single_match(key, ctrl, context).is_none()
                && !self.has_sequence_prefix(&[key.to_owned()], context)
            {
                let mut valid_multiplier = true;
                if let Some(pending) = self.pending_multiplier {
                    self.pending_multiplier =
                        Some(pending.saturating_mul(10).saturating_add(parsed));
                } else {
                    if parsed != 0 {
                        self.pending_multiplier = Some(parsed);
                    } else {
                        valid_multiplier = false;
                    }
                }
                if valid_multiplier {
                    if self.pending_since.is_none() {
                        self.pending_since = Some(Instant::now());
                    }
                    return ResolveResult::Pending;
                }
            }
        }

        let mut candidate_keys = self.pending_keys.clone();
        candidate_keys.push(key.to_owned());

        if let Some(action) = self.find_exact_match(&candidate_keys, ctrl, context) {
            return self.fire_action(action, context);
        }

        if !ctrl && self.has_sequence_prefix(&candidate_keys, context) {
            self.pending_keys = candidate_keys;
            if self.pending_since.is_none() {
                self.pending_since = Some(Instant::now());
            }
            return ResolveResult::Pending;
        }

        if let Some(action) = self.find_single_match(key, ctrl, context) {
            return self.fire_action(action, context);
        }

        self.pending_keys.clear();
        self.pending_since = None;
        ResolveResult::Unmatched
    }

    #[allow(dead_code, reason = "used only by tests")]
    pub fn reset_pending(&mut self) {
        self.pending_keys.clear();
        self.pending_since = None;
    }

    pub fn has_pending(&self) -> bool {
        !self.pending_keys.is_empty()
    }

    fn key_is_multiplier(key: &str) -> Option<u64> {
        key.parse::<u64>().ok()
    }

    fn fire_action(&mut self, action: Action, context: KeyContext) -> ResolveResult {
        let multiplier = if action.permits_multiplier() && context.permits_multiplier() {
            if let Some(pending) = self.pending_multiplier {
                pending.min(MAXIMUM_MULTIPLIER)
            } else {
                1
            }
        } else {
            1
        };
        self.pending_keys.clear();
        self.pending_multiplier = None;
        self.pending_since = None;
        ResolveResult::Action(action, multiplier)
    }

    fn rebind(&mut self, action: Action, new_pattern: KeyPattern) {
        let contexts: Vec<KeyContext> = self
            .bindings
            .iter()
            .filter(|b| b.action == action)
            .map(|b| b.context)
            .collect();

        self.bindings.retain(|b| b.action != action);

        for ctx in contexts {
            self.bindings.push(KeyBinding {
                pattern: new_pattern.clone(),
                action,
                context: ctx,
            });
        }
    }

    fn find_exact_match(&self, keys: &[String], ctrl: bool, context: KeyContext) -> Option<Action> {
        for binding in &self.bindings {
            if binding.context != context && binding.context != KeyContext::Global {
                continue;
            }
            match &binding.pattern {
                KeyPattern::Single { key, ctrl: bc } => {
                    if keys.len() == 1 && keys[0] == *key && ctrl == *bc {
                        return Some(binding.action);
                    }
                }
                KeyPattern::Sequence(seq) => {
                    if !ctrl && keys == seq.as_slice() {
                        return Some(binding.action);
                    }
                }
            }
        }
        None
    }

    fn find_single_match(&self, key: &str, ctrl: bool, context: KeyContext) -> Option<Action> {
        for binding in &self.bindings {
            if binding.context != context && binding.context != KeyContext::Global {
                continue;
            }
            if let KeyPattern::Single { key: bk, ctrl: bc } = &binding.pattern {
                if key == bk && ctrl == *bc {
                    return Some(binding.action);
                }
            }
        }
        None
    }

    fn has_sequence_prefix(&self, keys: &[String], context: KeyContext) -> bool {
        for binding in &self.bindings {
            if binding.context != context && binding.context != KeyContext::Global {
                continue;
            }
            if let KeyPattern::Sequence(seq) = &binding.pattern {
                if seq.len() > keys.len() && seq.starts_with(keys) {
                    return true;
                }
            }
        }
        false
    }

    fn sequence_timed_out(&self) -> bool {
        self.pending_since
            .map(|t| t.elapsed() >= SEQUENCE_TIMEOUT)
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveResult {
    Action(Action, u64),
    Pending,
    Unmatched,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpEntry {
    pub key_label: String,
    pub action_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpGroup {
    pub title: &'static str,
    pub entries: Vec<HelpEntry>,
}

#[cfg(test)]
mod tests;
