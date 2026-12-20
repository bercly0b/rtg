//! The external editor: the user's own text editor, opened on a temporary
//! file to write a message in.

use std::{fs, io::Write, process::Command};

use crate::domain::events::ExternalEditorOutcome;

#[cfg(windows)]
const FALLBACK_EDITOR: &str = "notepad";
#[cfg(not(windows))]
const FALLBACK_EDITOR: &str = "vi";

/// The editor command: `$VISUAL`, then `$EDITOR`, then a fallback, the way
/// git picks its editor.
pub fn editor_command() -> String {
    pick_editor_command(std::env::var("VISUAL").ok(), std::env::var("EDITOR").ok())
}

fn pick_editor_command(visual: Option<String>, editor: Option<String>) -> String {
    [visual, editor]
        .into_iter()
        .flatten()
        .find(|command| !command.trim().is_empty())
        .unwrap_or_else(|| FALLBACK_EDITOR.to_owned())
}

/// Runs the editor `command` on a temporary file holding `text` and waits
/// for it to exit. The editor takes over the terminal, so the caller hands
/// the terminal over first.
///
/// `command` is split with POSIX shell quoting rules (`code --wait` works)
/// and run without a shell.
pub fn edit_in_external_editor(command: &str, text: &str) -> ExternalEditorOutcome {
    let failed_to_start = || ExternalEditorOutcome::FailedToStart {
        command: command.to_owned(),
    };

    let argv = shell_words::split(command).unwrap_or_default();
    let Some((program, args)) = argv.split_first() else {
        return failed_to_start();
    };

    let file = tempfile::Builder::new()
        .prefix("rtg-message-")
        .suffix(".txt")
        .tempfile()
        .and_then(|mut file| file.write_all(text.as_bytes()).map(|()| file));
    // The handle is closed before the editor starts: an editor may replace
    // the file instead of rewriting it. The path removes the file on drop.
    let path = match file {
        Ok(file) => file.into_temp_path(),
        Err(error) => {
            tracing::warn!(%error, "could not create the file for the external editor");
            return failed_to_start();
        }
    };

    match Command::new(program).args(args).arg(&path).status() {
        Ok(status) if status.success() => match fs::read(&path) {
            Ok(bytes) => ExternalEditorOutcome::Saved(String::from_utf8_lossy(&bytes).into_owned()),
            Err(error) => {
                tracing::warn!(%error, "could not read the file of the external editor");
                ExternalEditorOutcome::Cancelled
            }
        },
        Ok(_) => ExternalEditorOutcome::Cancelled,
        Err(error) => {
            tracing::warn!(%error, "could not start the external editor");
            failed_to_start()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(value: &str) -> Option<String> {
        Some(value.to_owned())
    }

    #[test]
    fn visual_wins_over_editor() {
        assert_eq!(pick_editor_command(some("nvim"), some("nano")), "nvim");
    }

    #[test]
    fn editor_is_used_without_visual() {
        assert_eq!(pick_editor_command(None, some("nano")), "nano");
    }

    #[test]
    fn an_empty_variable_counts_as_unset() {
        assert_eq!(pick_editor_command(some(" "), some("nano")), "nano");
        assert_eq!(pick_editor_command(some(""), some("")), FALLBACK_EDITOR);
    }

    #[test]
    fn the_fallback_is_used_when_nothing_is_set() {
        assert_eq!(pick_editor_command(None, None), FALLBACK_EDITOR);
    }

    #[cfg(unix)]
    mod running {
        use super::*;

        #[test]
        fn the_editor_gets_the_text_and_its_saved_file_comes_back() {
            let outcome =
                edit_in_external_editor(r#"sh -c 'printf " and more\n" >> "$0"'"#, "draft");

            assert_eq!(
                outcome,
                ExternalEditorOutcome::Saved("draft and more\n".to_owned())
            );
        }

        #[test]
        fn an_editor_that_replaces_the_file_is_read_too() {
            let outcome = edit_in_external_editor(
                r#"sh -c 'printf new > "$0.tmp" && mv "$0.tmp" "$0"'"#,
                "draft",
            );

            assert_eq!(outcome, ExternalEditorOutcome::Saved("new".to_owned()));
        }

        #[test]
        fn a_failure_status_cancels() {
            assert_eq!(
                edit_in_external_editor("false", "draft"),
                ExternalEditorOutcome::Cancelled
            );
        }

        #[test]
        fn a_missing_editor_fails_to_start() {
            assert_eq!(
                edit_in_external_editor("rtg-no-such-editor --wait", "draft"),
                ExternalEditorOutcome::FailedToStart {
                    command: "rtg-no-such-editor --wait".to_owned()
                }
            );
        }

        #[test]
        fn a_command_that_cannot_be_split_fails_to_start() {
            assert_eq!(
                edit_in_external_editor("vim 'unclosed", "draft"),
                ExternalEditorOutcome::FailedToStart {
                    command: "vim 'unclosed".to_owned()
                }
            );
        }

        #[test]
        fn the_file_is_a_txt_in_the_temp_dir_and_is_removed_afterwards() {
            let marker = tempfile::NamedTempFile::new().unwrap();
            let command = format!(
                r#"sh -c 'printf %s "$0" > {}'"#,
                shell_words::quote(&marker.path().to_string_lossy())
            );

            edit_in_external_editor(&command, "draft");

            let edited = std::path::PathBuf::from(fs::read_to_string(marker.path()).unwrap());
            assert!(edited.starts_with(std::env::temp_dir()));
            assert_eq!(edited.extension().unwrap(), "txt");
            assert!(!edited.exists());
        }
    }
}
