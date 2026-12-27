//! The creation skill's own text. The skill lives in the
//! skills library as a built-in playbook (core/13-skills,
//! playbooks/pro-creation/SKILL.md, registered in that
//! crate's builtins table); this constant compiles the
//! same file in here so the procedure and the library
//! entry are one text, never two copies that can drift.

/// The pro-creation SKILL.md, exactly as the library
/// carries it.
pub const SKILL_MD: &str = include_str!("../../13-skills/playbooks/pro-creation/SKILL.md");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_text_carries_the_research_first_procedure() {
        assert!(SKILL_MD.contains("name: pro-creation"));
        assert!(SKILL_MD.contains("Research first"));
        assert!(SKILL_MD.contains("Examples are required"));
        assert!(SKILL_MD.contains("unresearched"));
        assert!(SKILL_MD.contains("pro_creation_mode"));
    }
}
