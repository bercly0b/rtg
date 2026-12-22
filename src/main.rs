mod app;
mod cli;
mod domain;
mod infra;
mod telegram;
#[cfg(test)]
mod test_support;
mod ui;
mod usecases;

use std::process::ExitCode;

use anyhow::Result;

fn main() -> Result<ExitCode> {
    infra::secrets::install_panic_redaction_hook();

    match cli::Cli::parse_or_exit() {
        Ok(cli) => app::run(cli),
        Err(exit_code) => Ok(exit_code),
    }
}
