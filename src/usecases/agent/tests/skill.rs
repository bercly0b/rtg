use std::{
    fs,
    path::{Path, PathBuf},
};

use strum::IntoEnumIterator;

use super::super::{error::AgentErrorCode, install_skill, GUIDE};

fn skill_file(home: &Path, agent_dir: &str) -> PathBuf {
    [agent_dir, "skills", "rtg", "SKILL.md"]
        .iter()
        .fold(home.to_path_buf(), |path, part| path.join(part))
}

#[test]
fn setup_writes_the_skill_for_claude_code_and_for_the_shared_skills_directory() {
    let home = tempfile::tempdir().expect("temp dir should be creatable");
    let claude = skill_file(home.path(), ".claude");
    let shared = skill_file(home.path(), ".agents");

    let answer = install_skill(home.path()).expect("skill is written");

    assert_eq!(
        serde_json::to_value(&answer).expect("json"),
        serde_json::json!({ "skills": [claude, shared] })
    );
    let skill = fs::read_to_string(&claude).expect("claude skill");
    assert_eq!(fs::read_to_string(&shared).expect("shared skill"), skill);
    assert!(skill.starts_with("---\nname: rtg\ndescription: "));
    assert!(skill.contains("`rtg agent guide`"));
}

#[test]
fn setup_overwrites_a_skill_written_before() {
    let home = tempfile::tempdir().expect("temp dir should be creatable");
    let claude = skill_file(home.path(), ".claude");
    fs::create_dir_all(claude.parent().expect("parent")).expect("skill dir");
    fs::write(&claude, "an old skill").expect("old skill");

    install_skill(home.path()).expect("skill is written");

    assert!(fs::read_to_string(&claude)
        .expect("claude skill")
        .starts_with("---\nname: rtg\n"));
}

#[test]
fn setup_reports_the_file_it_could_not_write() {
    let home = tempfile::tempdir().expect("temp dir should be creatable");
    fs::write(home.path().join(".claude"), "a file where a directory goes").expect("fixture");

    let error = install_skill(home.path()).expect_err("nothing to write into");

    assert_eq!(error.code, AgentErrorCode::Internal);
    assert!(error.message.contains("SKILL.md"), "{}", error.message);
}

#[test]
fn the_skill_uses_only_the_fields_every_agent_reads() {
    let skill = include_str!("../skill.md");
    let front_matter = skill
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .expect("front matter")
        .0;

    let fields: Vec<&str> = front_matter
        .lines()
        .filter_map(|line| line.split_once(": ").map(|(field, _)| field))
        .collect();

    assert_eq!(fields, ["name", "description"]);
}

#[test]
fn the_guide_tells_what_to_do_about_every_error_code() {
    for code in AgentErrorCode::iter() {
        let code = serde_json::to_value(code).expect("json");
        let code = code.as_str().expect("a code is a string");

        assert!(
            GUIDE
                .lines()
                .any(|line| line.starts_with('|') && line.contains(&format!("`{code}`"))),
            "the errors table of the guide has no row for `{code}`"
        );
    }
}
