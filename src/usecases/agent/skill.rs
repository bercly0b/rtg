//! The agent guide and the agent skill, both built into the binary so that
//! they describe the installed version.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use super::AgentError;

pub const GUIDE: &str = include_str!("guide.md");

const SKILL: &str = include_str!("skill.md");

/// The directories of the home directory where agents keep user-level
/// skills: Claude Code, then the one shared by Codex, Gemini CLI, Cursor,
/// OpenCode and Copilot.
const AGENT_DIRS: [&str; 2] = [".claude", ".agents"];

#[derive(Debug, Serialize)]
pub struct SetupAnswer {
    skills: Vec<PathBuf>,
}

/// Writes the agent skill for every agent, installed or not, over a skill
/// written before.
pub fn install_skill(home: &Path) -> Result<SetupAnswer, AgentError> {
    let skills = AGENT_DIRS
        .iter()
        .map(|agent_dir| {
            let dir = home.join(agent_dir).join("skills").join("rtg");
            let file = dir.join("SKILL.md");
            fs::create_dir_all(&dir)
                .and_then(|()| fs::write(&file, SKILL))
                .map_err(|error| {
                    AgentError::internal(format!("cannot write {}: {error}", file.display()))
                })?;
            Ok(file)
        })
        .collect::<Result<_, AgentError>>()?;
    Ok(SetupAnswer { skills })
}
