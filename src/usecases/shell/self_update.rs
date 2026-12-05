use crate::{
    domain::update_check::SelfUpdateProgress,
    usecases::{background::TaskDispatcher, self_update::SelfUpdated},
};

use super::ShellCtx;

/// Starts `rtg update` in the background. While it runs, and after it has
/// installed a release, the key does nothing: running it again would reinstall
/// the same release, since the running RTG keeps its version until it
/// restarts. A run that installed nothing can be repeated right away.
pub(super) fn start_self_update<D: TaskDispatcher>(shell: &mut ShellCtx<'_, D>) {
    if !matches!(
        shell.state.self_update(),
        None | Some(SelfUpdateProgress::NotInstalled { .. })
    ) {
        return;
    }

    shell.state.set_self_update(SelfUpdateProgress::Checking);
    shell.dispatcher.dispatch_self_update();
}

pub(super) fn handle_self_update_installing<D: TaskDispatcher>(
    shell: &mut ShellCtx<'_, D>,
    version: String,
) {
    shell
        .state
        .set_self_update(SelfUpdateProgress::Installing { version });
}

pub(super) fn handle_self_update_finished<D: TaskDispatcher>(
    shell: &mut ShellCtx<'_, D>,
    result: Result<SelfUpdated, String>,
) {
    let progress = match result {
        Ok(SelfUpdated::To { version }) => {
            tracing::info!(version, "self-update: installed");
            SelfUpdateProgress::Installed { version }
        }
        Ok(SelfUpdated::AlreadyLatest) => SelfUpdateProgress::NotInstalled {
            message: concat!("rtg ", env!("CARGO_PKG_VERSION"), " is up to date").to_owned(),
        },
        Err(message) => SelfUpdateProgress::NotInstalled { message },
    };
    shell.state.set_self_update(progress);
}
