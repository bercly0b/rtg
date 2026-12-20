//! The other tests of external commands run Unix programs; these run `cmd`
//! and cover the code that only Windows compiles.

use std::{sync::mpsc, time::Duration};

use crate::domain::events::CommandEvent;

use super::super::start_command;

const TIMEOUT: Duration = Duration::from_secs(30);

fn run_until_exit(rx: &mpsc::Receiver<CommandEvent>) -> (Vec<String>, bool) {
    let mut lines = Vec::new();
    loop {
        match rx.recv_timeout(TIMEOUT).expect("command must exit") {
            CommandEvent::OutputLine { text, .. } => lines.push(text),
            CommandEvent::Exited { success } => return (lines, success),
        }
    }
}

#[test]
fn exit_code_decides_success() {
    let (_ok, ok_rx) = start_command("cmd /c exit 0", "NUL").unwrap();
    let (_failed, failed_rx) = start_command("cmd /c exit 3", "NUL").unwrap();

    assert!(run_until_exit(&ok_rx).1);
    assert!(!run_until_exit(&failed_rx).1);
}

#[test]
fn output_arrives_line_by_line() {
    let (_handle, rx) = start_command("cmd /c echo recording", "NUL").unwrap();

    let (lines, success) = run_until_exit(&rx);

    assert!(success);
    assert!(
        lines.iter().any(|line| line.trim() == "recording"),
        "{lines:?}"
    );
}

#[test]
fn stop_ends_a_running_command() {
    let (mut handle, rx) = start_command("ping -n 120 127.0.0.1", "NUL").unwrap();

    handle.stop();

    assert!(!run_until_exit(&rx).1);
}
