use anyhow::Result;

use crate::domain::keymap::{Action, KeyContext};
use crate::usecases::{
    context::AppContext,
    contracts::{AppEvent, AppEventSource, ShellEffect, ShellOrchestrator},
    external_editor,
};

use super::{
    event_source::{ChannelCommandOutputSource, CrosstermEventSource},
    message_rendering::buttons_marker,
    terminal::TerminalSession,
    view,
};

pub fn start(
    context: &AppContext,
    event_source: &mut CrosstermEventSource,
    orchestrator: &mut dyn ShellOrchestrator,
) -> Result<()> {
    tracing::info!(
        log_level = %context.config.logging.level,
        telegram_adapter = ?context.telegram,
        "starting TUI shell"
    );

    let mut terminal = TerminalSession::new()?;

    let mut had_command_popup = false;

    let buttons_marker = buttons_marker(
        orchestrator
            .keymap()
            .key_label(Action::ShowMessageButtons, KeyContext::Messages)
            .as_deref(),
    );

    while orchestrator.state().is_running() {
        let help_groups = if orchestrator.state().help_visible() {
            let context = orchestrator.state().key_context();
            orchestrator.keymap().help_groups(context)
        } else {
            Vec::new()
        };
        terminal.draw(|frame| {
            view::render(
                frame,
                orchestrator.state_mut(),
                &help_groups,
                &buttons_marker,
            )
        })?;

        if let Some(event) = event_source.next_event()? {
            orchestrator.handle_event(event)?;
        }

        for effect in orchestrator.take_effects() {
            match effect {
                ShellEffect::StreamCommandOutput(rx) => {
                    event_source
                        .set_command_output_source(Box::new(ChannelCommandOutputSource::new(rx)));
                    had_command_popup = true;
                }
                ShellEffect::EditInExternalEditor { text } => {
                    let outcome =
                        terminal.suspend(|| external_editor::edit_in_external_editor(&text))?;
                    orchestrator.handle_event(AppEvent::ExternalEditorFinished(outcome))?;
                }
            }
        }

        // Clear the command output source once when the popup closes.
        if had_command_popup && orchestrator.state().command_popup().is_none() {
            event_source.clear_command_output_source();
            had_command_popup = false;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        infra::{contracts::ExternalOpener, stubs::StubStorageAdapter},
        ui::event_source::MockEventSource,
        usecases::{
            background::tests::StubTaskDispatcher, contracts::AppEvent,
            shell::DefaultShellOrchestrator,
        },
    };

    #[derive(Debug, Default)]
    struct NoopOpener;

    impl ExternalOpener for NoopOpener {
        fn open(&self, _target: &str) -> anyhow::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn mock_source_produces_quit_event() {
        let mut source = MockEventSource::from(vec![AppEvent::QuitRequested]);
        let event = source.next_event().expect("must read mock event");

        assert_eq!(event, Some(AppEvent::QuitRequested));
    }

    #[test]
    fn orchestrator_stops_on_quit_from_source() {
        let mut source = MockEventSource::from(vec![AppEvent::QuitRequested]);
        let mut orchestrator = DefaultShellOrchestrator::new(
            StubStorageAdapter::default(),
            NoopOpener,
            StubTaskDispatcher,
        );

        if let Some(event) = source.next_event().expect("must read mock event") {
            orchestrator
                .handle_event(event)
                .expect("must handle quit event");
        }

        assert!(!orchestrator.state().is_running());
    }
}
