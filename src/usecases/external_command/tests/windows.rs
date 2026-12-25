//! The other tests of external commands run Unix programs; these run `cmd`
//! and cover the code that only Windows compiles.

use std::{sync::mpsc, time::Duration};

use windows_sys::Win32::System::Console::{SetConsoleCtrlHandler, CTRL_BREAK_EVENT};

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

// `ping` answers `CTRL_BREAK` with its statistics and goes on.
#[test]
fn stop_kills_a_command_that_does_not_stop_by_itself() {
    let (mut handle, rx) = start_command("ping -n 120 127.0.0.1", "NUL").unwrap();
    // Before its first line `ping` may not handle `CTRL_BREAK` yet.
    let first = rx.recv_timeout(TIMEOUT).expect("ping must print");
    assert!(matches!(first, CommandEvent::OutputLine { .. }));

    handle.stop();

    assert!(!run_until_exit(&rx).1);
}

#[test]
fn stop_lets_the_command_finish_by_itself() {
    // Test names carry no crate name.
    let (_, helper_module) = module_path!().split_once("::").unwrap();
    let test_binary = std::env::current_exe().unwrap();
    let (mut handle, rx) = start_command(
        &format!("{{file_path}} --exact {helper_module}::ctrl_break_helper --ignored --nocapture"),
        test_binary.to_str().unwrap(),
    )
    .unwrap();
    loop {
        match rx.recv_timeout(TIMEOUT).expect("helper must start") {
            CommandEvent::OutputLine { text, .. } if text.contains("waiting") => break,
            CommandEvent::OutputLine { .. } => {}
            CommandEvent::Exited { .. } => panic!("helper exited before the stop"),
        }
    }

    handle.stop();

    assert!(run_until_exit(&rx).1);
}

/// Not a test of its own: `stop_lets_the_command_finish_by_itself` runs it as
/// the command. Like ffmpeg, it exits successfully on `CTRL_BREAK`; a kill
/// would make it fail.
#[test]
#[ignore = "helper process of stop_lets_the_command_finish_by_itself"]
fn ctrl_break_helper() {
    unsafe extern "system" fn exit_on_ctrl_break(event: u32) -> windows_sys::core::BOOL {
        if event == CTRL_BREAK_EVENT {
            std::process::exit(0);
        }
        0
    }

    // SAFETY: the handler is a function, so it lives as long as the process.
    let installed = unsafe { SetConsoleCtrlHandler(Some(exit_on_ctrl_break), 1) };
    assert_ne!(installed, 0);
    println!("waiting");

    std::thread::sleep(TIMEOUT);
    panic!("no CTRL_BREAK arrived");
}
