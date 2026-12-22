mod agent;

use std::{process::ExitCode, sync::Arc};

use anyhow::{anyhow, Context, Result};

use crate::{
    cli::{Cli, Command},
    domain, infra,
    infra::{self_update::AxoReleaseInstall, storage_layout::StorageLayout},
    telegram::{self, TelegramAdapter},
    ui,
    usecases::{
        self,
        agent::{acquire_instance_lock_after_agent_commands, TUI_LOCK_WAIT},
        bootstrap,
        context::AppContext,
        guided_auth::{run_guided_auth, GuidedAuthOutcome, RetryPolicy, StdTerminal},
        logout::logout_and_reset,
        self_update::{self_update, SelfUpdateError, SelfUpdated},
        startup::InstanceLockGuard,
    },
};

const AUTH_TUI_BOOTSTRAP_FAILED: &str = "AUTH_TUI_BOOTSTRAP_FAILED";

pub fn run(cli: Cli) -> Result<ExitCode> {
    tracing::debug!(
        ui = ui::module_name(),
        domain = domain::module_name(),
        telegram = telegram::module_name(),
        usecases = usecases::module_name(),
        infra = infra::module_name(),
        "module boundaries loaded"
    );

    let command = cli.command_or_default();

    // Acquire the single-instance lock before any TDLib initialization so a
    // second instance fails with a clear "another rtg instance is already
    // running" error instead of a low-level TDLib binlog lock failure mapped
    // to AUTH_BACKEND_UNAVAILABLE. `rtg update` does not touch TDLib, and the
    // TUI suggests it while running.
    let _instance_lock: Option<InstanceLockGuard> = match command {
        Command::Run | Command::Logout => Some(acquire_runtime_lock()?),
        Command::Update | Command::Agent { .. } => None,
    };

    match command {
        Command::Run => {
            let mut context = bootstrap::bootstrap(cli.config.as_deref())?;
            let session = run_session(&mut context);
            if let Err(error) = context.telegram.close() {
                tracing::warn!(error = %error, "failed to close TDLib on shutdown");
            }
            session?;
        }
        Command::Logout => {
            let mut telegram = build_logout_telegram(cli.config.as_deref())?;
            let outcome = logout_and_reset(&mut telegram)?;
            tracing::info!(
                tdlib_data_removed = outcome.tdlib_data_removed,
                "logout/reset completed"
            );
            println!("Logout completed. State is disconnected and ready for clean re-login.");
        }
        Command::Update => match update()? {
            SelfUpdated::AlreadyLatest => {
                println!("rtg {} is the latest release.", env!("CARGO_PKG_VERSION"));
            }
            SelfUpdated::To { version } => println!("rtg is updated to {version}."),
        },
        Command::Agent { command } => return Ok(agent::run(cli.config.as_deref(), command)),
    }

    Ok(ExitCode::SUCCESS)
}

fn update() -> Result<SelfUpdated, SelfUpdateError> {
    match AxoReleaseInstall::detect()? {
        Some(mut install) => self_update(&mut install, &mut |_| {}),
        None => Err(SelfUpdateError::OtherInstallChannel(
            infra::update_check::detect_install_channel(),
        )),
    }
}

/// Runs startup planning, guided auth and the TUI. The shell (and with it the
/// update monitors) is dropped before returning, so the caller can close TDLib.
fn run_session(context: &mut AppContext) -> Result<()> {
    let startup = usecases::startup::plan_startup(exclusive_telegram(&mut context.telegram)?);

    match startup.state {
        usecases::startup::StartupFlowState::LaunchTui => {
            let mut shell = bootstrap::compose_shell(context);
            shell.start_update_check(&context.config.updates);
            ui::shell::start(
                context,
                shell.event_source.as_mut(),
                shell.orchestrator.as_mut(),
            )?
        }
        usecases::startup::StartupFlowState::GuidedAuth { ref reason } => {
            tracing::info!(
                code = reason.code(),
                message = reason.user_message(),
                "starting guided CLI authorization"
            );

            let mut terminal = StdTerminal::new(context.config.logging.is_verbose());
            let auth_outcome = run_guided_auth(
                &mut terminal,
                exclusive_telegram(&mut context.telegram)?,
                &RetryPolicy::default(),
            )?;

            if matches!(auth_outcome, GuidedAuthOutcome::Authenticated) {
                let mut shell = bootstrap::compose_shell(context);
                shell.start_update_check(&context.config.updates);
                if let Err(error) = ui::shell::start(
                    context,
                    shell.event_source.as_mut(),
                    shell.orchestrator.as_mut(),
                ) {
                    report_post_auth_tui_bootstrap_failure(&error);
                }
            }
        }
    }

    Ok(())
}

/// Startup planning and guided auth run before the shell clones the adapter,
/// so it must still have a single owner here.
fn exclusive_telegram(telegram: &mut Arc<TelegramAdapter>) -> Result<&mut TelegramAdapter> {
    Arc::get_mut(telegram).context("telegram adapter is unexpectedly shared before the TUI starts")
}

fn acquire_runtime_lock() -> Result<InstanceLockGuard> {
    let layout = StorageLayout::resolve()?;
    layout.ensure_dirs()?;
    acquire_instance_lock_after_agent_commands(&layout, TUI_LOCK_WAIT).map_err(Into::into)
}

fn build_logout_telegram(config_path: Option<&std::path::Path>) -> Result<TelegramAdapter> {
    match bootstrap::bootstrap(config_path) {
        Ok(context) => into_exclusive_telegram(context.telegram),
        Err(error) => {
            tracing::warn!(
                error = ?error,
                "logout fallback: telegram bootstrap failed, continuing with local cleanup"
            );
            Ok(TelegramAdapter::stub())
        }
    }
}

/// A stub fallback here would skip closing TDLib before its data is wiped.
fn into_exclusive_telegram(telegram: Arc<TelegramAdapter>) -> Result<TelegramAdapter> {
    Arc::try_unwrap(telegram)
        .map_err(|_| anyhow!("logout: telegram adapter is unexpectedly shared, cannot close TDLib"))
}

fn report_post_auth_tui_bootstrap_failure(error: &anyhow::Error) {
    tracing::error!(
        code = AUTH_TUI_BOOTSTRAP_FAILED,
        error = ?error,
        "post-auth TUI bootstrap failed after successful authentication"
    );

    for line in post_auth_tui_fallback_lines(AUTH_TUI_BOOTSTRAP_FAILED) {
        eprintln!("{line}");
    }
}

fn post_auth_tui_fallback_lines(error_code: &str) -> [String; 3] {
    [
        "Authentication successful. Session is saved.".to_owned(),
        format!("{error_code}: TUI failed to start in this run."),
        "Please restart RTG to enter TUI using the saved session.".to_owned(),
    ]
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use super::*;
    use crate::{cli::Cli, test_support::env_lock, usecases::startup::acquire_instance_lock};

    #[test]
    fn post_auth_fallback_lines_include_non_secret_error_code_and_guidance() {
        let lines = post_auth_tui_fallback_lines(AUTH_TUI_BOOTSTRAP_FAILED);

        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("Session is saved"));
        assert!(lines[1].contains(AUTH_TUI_BOOTSTRAP_FAILED));
        assert!(lines[2].contains("restart RTG"));
    }

    #[test]
    fn exclusive_telegram_returns_error_instead_of_panicking_when_shared() {
        let mut telegram = Arc::new(TelegramAdapter::stub());
        let _other_owner = Arc::clone(&telegram);

        assert!(exclusive_telegram(&mut telegram).is_err());
    }

    #[test]
    fn exclusive_telegram_borrows_sole_owner() {
        let mut telegram = Arc::new(TelegramAdapter::stub());

        assert!(exclusive_telegram(&mut telegram).is_ok());
    }

    #[test]
    fn logout_refuses_shared_adapter_instead_of_falling_back_to_stub() {
        let telegram = Arc::new(TelegramAdapter::stub());
        let _other_owner = Arc::clone(&telegram);

        assert!(into_exclusive_telegram(telegram).is_err());
    }

    #[test]
    fn logout_takes_sole_owned_adapter() {
        let telegram = Arc::new(TelegramAdapter::stub());

        assert!(into_exclusive_telegram(telegram).is_ok());
    }

    #[test]
    fn logout_succeeds_when_telegram_bootstrap_fails() {
        let _guard = env_lock();

        let root = tempfile::tempdir().expect("temp dir should be creatable");
        let xdg = root.path().join("xdg");
        fs::create_dir_all(&xdg).expect("xdg dir should be creatable");

        let old_xdg = env::var_os("XDG_CONFIG_HOME");
        // SAFETY: env is guarded by process-wide test mutex.
        unsafe { env::set_var("XDG_CONFIG_HOME", &xdg) };

        let config_path = root.path().join("invalid-config.toml");
        fs::write(&config_path, "[telegram]\napi_id = 1\n")
            .expect("invalid config fixture should be writable");

        let layout = crate::infra::storage_layout::StorageLayout::resolve().expect("layout");
        layout.ensure_dirs().expect("layout dirs should be created");

        // Create fake TDLib data to verify it gets cleaned up
        let db_dir = layout.tdlib_database_dir();
        fs::create_dir_all(&db_dir).expect("db dir should be creatable");
        fs::write(db_dir.join("td.binlog"), b"data").expect("fake data should be writable");

        let cli = Cli {
            config: Some(config_path),
            command: Some(crate::cli::Command::Logout),
        };

        run(cli).expect("logout should succeed despite bootstrap failure");
        assert!(!layout.tdlib_session_exists());

        match old_xdg {
            Some(value) => {
                // SAFETY: restoring env while guard is held.
                unsafe { env::set_var("XDG_CONFIG_HOME", value) }
            }
            None => {
                // SAFETY: restoring env while guard is held.
                unsafe { env::remove_var("XDG_CONFIG_HOME") }
            }
        }
    }

    #[test]
    fn run_returns_instance_busy_when_another_instance_holds_the_lock() {
        let _guard = env_lock();

        let root = tempfile::tempdir().expect("temp dir should be creatable");
        let xdg = root.path().join("xdg");
        fs::create_dir_all(&xdg).expect("xdg dir should be creatable");

        let old_xdg = env::var_os("XDG_CONFIG_HOME");
        // SAFETY: env is guarded by process-wide test mutex.
        unsafe { env::set_var("XDG_CONFIG_HOME", &xdg) };

        let layout = crate::infra::storage_layout::StorageLayout::resolve().expect("layout");
        layout.ensure_dirs().expect("layout dirs should be created");

        // Simulate another running rtg by holding the advisory lock here.
        let held_lock = acquire_instance_lock(layout.instance_lock_file())
            .expect("first lock should be acquirable in a fresh tempdir");

        // Telegram config left unconfigured; bootstrap would otherwise route to
        // stub/guided-auth. We expect the early lock check to fail before
        // reaching bootstrap at all.
        let config_path = root.path().join("config.toml");
        fs::write(&config_path, "").expect("empty config fixture should be writable");

        let cli = Cli {
            config: Some(config_path),
            command: Some(crate::cli::Command::Run),
        };

        let result = run(cli);

        match old_xdg {
            Some(value) => {
                // SAFETY: restoring env while guard is held.
                unsafe { env::set_var("XDG_CONFIG_HOME", value) }
            }
            None => {
                // SAFETY: restoring env while guard is held.
                unsafe { env::remove_var("XDG_CONFIG_HOME") }
            }
        }

        drop(held_lock);

        let err = result.expect_err("second instance must fail while lock is held");
        let app_err = err
            .downcast_ref::<crate::infra::error::AppError>()
            .expect("expected AppError::InstanceBusy, got non-AppError");
        assert!(
            matches!(app_err, crate::infra::error::AppError::InstanceBusy { .. }),
            "expected InstanceBusy, got: {app_err:?}"
        );
    }

    #[test]
    fn update_runs_while_the_tui_holds_the_lock_and_names_the_channel_command() {
        let _guard = env_lock();

        let root = tempfile::tempdir().expect("temp dir should be creatable");
        let xdg = root.path().join("xdg");
        let receipts = root.path().join("receipts");
        fs::create_dir_all(&xdg).expect("xdg dir should be creatable");
        fs::create_dir_all(&receipts).expect("receipt dir should be creatable");

        let old_xdg = env::var_os("XDG_CONFIG_HOME");
        // SAFETY: env is guarded by process-wide test mutex.
        unsafe {
            env::set_var("XDG_CONFIG_HOME", &xdg);
            env::set_var("AXOUPDATER_CONFIG_PATH", &receipts);
        }

        let layout = crate::infra::storage_layout::StorageLayout::resolve().expect("layout");
        layout.ensure_dirs().expect("layout dirs should be created");
        let held_lock = acquire_instance_lock(layout.instance_lock_file())
            .expect("first lock should be acquirable in a fresh tempdir");

        let result = run(Cli {
            config: None,
            command: Some(crate::cli::Command::Update),
        });

        // SAFETY: restoring env while guard is held.
        unsafe {
            env::remove_var("AXOUPDATER_CONFIG_PATH");
            match old_xdg {
                Some(value) => env::set_var("XDG_CONFIG_HOME", value),
                None => env::remove_var("XDG_CONFIG_HOME"),
            }
        }
        drop(held_lock);

        let err = result.expect_err("a test binary has no install receipt");
        assert!(
            matches!(
                err.downcast_ref::<SelfUpdateError>(),
                Some(SelfUpdateError::OtherInstallChannel(_))
            ),
            "expected OtherInstallChannel, got: {err:?}"
        );
    }
}
