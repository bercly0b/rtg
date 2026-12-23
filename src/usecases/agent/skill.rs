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

/// Where agents look for user-level skills, relative to the home directory:
/// Claude Code, then the directory shared by Codex, Gemini CLI, Cursor,
/// OpenCode and Copilot.
const SKILL_DIRS: [&str; 2] = [".claude/skills/rtg", ".agents/skills/rtg"];

#[derive(Debug, Serialize)]
pub struct SetupAnswer {
    skills: Vec<PathBuf>,
}

/// Writes the agent skill for every agent, installed or not, over a skill
/// written before.
pub fn install_skill(home: &Path) -> Result<SetupAnswer, AgentError> {
    let skills = SKILL_DIRS
        .iter()
        .map(|dir| {
            let dir = home.join(dir);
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
