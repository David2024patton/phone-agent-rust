//! The data shapes every other file in this crate works with.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// Where a skill came from. Built-ins ship with the app and are
/// trusted. User skills come from a folder on disk and load only
/// when the owner has approved their exact current text. Project
/// skills come from the open workspace's own skills folder and
/// are pinned separately from user skills of the same name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    BuiltIn,
    User,
    Project,
}

impl Source {
    /// Short machine word for logs and storage.
    pub fn as_str(&self) -> &'static str {
        match self {
            Source::BuiltIn => "built_in",
            Source::User => "user",
            Source::Project => "project",
        }
    }

    /// Plain words for the owner.
    pub fn words(&self) -> &'static str {
        match self {
            Source::BuiltIn => "Built in",
            Source::User => "Added by you",
            Source::Project => "From this workspace",
        }
    }

    /// The one-word source label the skills_list tool prints,
    /// the original's words: bundled, user, workspace.
    pub fn tool_word(&self) -> &'static str {
        match self {
            Source::BuiltIn => "bundled",
            Source::User => "user",
            Source::Project => "workspace",
        }
    }

    /// The one-word source label the chat's skill badge
    /// prints beside a skill name, the original's
    /// SkillUsedBadge words: bundled, yours, workspace.
    pub fn badge_word(&self) -> &'static str {
        match self {
            Source::BuiltIn => "bundled",
            Source::User => "yours",
            Source::Project => "workspace",
        }
    }

    /// The origin words the skill_view header prints, the
    /// original's words: bundled, your skills, this workspace.
    pub fn origin_words(&self) -> &'static str {
        match self {
            Source::BuiltIn => "bundled",
            Source::User => "your skills",
            Source::Project => "this workspace",
        }
    }

    /// Precedence rank: the higher rank wins a name. Project
    /// wins, then user, then built-in, the original's order.
    pub fn precedence(&self) -> u8 {
        match self {
            Source::BuiltIn => 0,
            Source::User => 1,
            Source::Project => 2,
        }
    }
}

/// One parsed SKILL.md playbook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub when: String,
    pub apps: Vec<String>,
    pub tools: Vec<String>,
    pub keywords: Vec<String>,
    /// The skill's category, from its frontmatter, "general"
    /// when the file names none.
    pub category: String,
    /// Every top-level scalar frontmatter field, first
    /// occurrence winning, empty values dropped: the map the
    /// invocation flags, the command checks, and third-party
    /// fields like allowed-tools and model are read from.
    pub fields: BTreeMap<String, String>,
    /// False only when the frontmatter says
    /// disable-model-invocation: true. A skill the model may
    /// not invoke stays out of the model catalog; the user
    /// can still run it by name.
    pub model_invocable: bool,
    /// False only when the frontmatter says
    /// user-invocable: false. Such a skill is left out of
    /// the slash list.
    pub user_invocable: bool,
    /// Whether the owner has this skill turned on. Stamped
    /// by the caller from the disabled-names setting after
    /// load; the catalog itself loads everything as on.
    pub enabled: bool,
    pub source: Source,
    pub folder: String,
    pub body: String,
    pub body_bytes: u64,
    pub hash: String,
    /// The full file text as loaded (for a lenient load, the
    /// normalized text): what patch counts and replaces in,
    /// and what skill_view expands and returns.
    pub raw: String,
    /// The skill's support files, keyed "<folder>/<relative
    /// path>" with "/" separators: the contents of its
    /// references, templates, scripts, and assets folders,
    /// read as text at scan time.
    pub support: BTreeMap<String, String>,
    /// The listed supporting files, sorted: for a skill held
    /// in memory, its support keys; for a folder-backed
    /// skill, the live folder walk. Capped by the caller at
    /// the support list setting.
    pub linked_files: Vec<String>,
    /// The skill's real folder when its files are listed and
    /// read on demand from disk instead of from the support
    /// map. Our loaders never set this today (no plugin or
    /// config skill source exists yet); the read path
    /// supports it the way the original's does.
    pub directory: Option<PathBuf>,
    /// Where the skill's files really live, even when they
    /// are held in memory: the folder a user or project
    /// skill was scanned from. Built-ins have none. This is
    /// the value ${CLAUDE_SKILL_DIR} expands to and the
    /// folder the shell carve-out opens for winning skills.
    pub skill_folder: Option<PathBuf>,
}

/// One skill that was refused, with the plain words reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub folder: String,
    pub reason: String,
}

/// The result of loading skills: what loaded, and what was
/// refused and why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    pub skills: Vec<Skill>,
    pub refusals: Vec<Refusal>,
    /// Names carried by more than one copy inside a single
    /// source. Such a name is present but unresolvable: no
    /// copy of it is in `skills`, and a view of it answers
    /// with the ambiguous message.
    pub ambiguous: Vec<(String, usize)>,
}

impl Catalog {
    /// Find a loaded skill by its exact name.
    pub fn get(&self, name: &str) -> Option<&Skill> {
        self.skills.iter().find(|s| s.name == name)
    }

    /// True when the name exists but no copy may be picked,
    /// because one source carries it more than once.
    pub fn is_ambiguous(&self, name: &str) -> bool {
        self.ambiguous.iter().any(|(n, _)| n == name)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn source_words_are_stable() {
        assert_eq!(Source::BuiltIn.as_str(), "built_in");
        assert_eq!(Source::User.as_str(), "user");
        assert_eq!(Source::Project.as_str(), "project");
        assert_eq!(Source::BuiltIn.words(), "Built in");
        assert_eq!(Source::User.words(), "Added by you");
        assert_eq!(Source::Project.words(), "From this workspace");
        assert_eq!(Source::BuiltIn.badge_word(), "bundled");
        assert_eq!(Source::User.badge_word(), "yours");
        assert_eq!(Source::Project.badge_word(), "workspace");
        assert_eq!(Source::BuiltIn.tool_word(), "bundled");
        assert_eq!(Source::User.tool_word(), "user");
        assert_eq!(Source::Project.tool_word(), "workspace");
        assert_eq!(Source::BuiltIn.origin_words(), "bundled");
        assert_eq!(Source::User.origin_words(), "your skills");
        assert_eq!(Source::Project.origin_words(), "this workspace");
        assert!(Source::Project.precedence() > Source::User.precedence());
        assert!(Source::User.precedence() > Source::BuiltIn.precedence());
    }

    pub(crate) fn demo_skill(name: &str, source: Source) -> Skill {
        Skill {
            name: name.to_owned(),
            description: format!("The {name} skill"),
            when: String::new(),
            apps: Vec::new(),
            tools: Vec::new(),
            keywords: Vec::new(),
            category: "general".to_owned(),
            fields: BTreeMap::new(),
            model_invocable: true,
            user_invocable: true,
            enabled: true,
            source,
            folder: name.to_owned(),
            body: String::new(),
            body_bytes: 0,
            hash: String::new(),
            raw: String::new(),
            support: BTreeMap::new(),
            linked_files: Vec::new(),
            directory: None,
            skill_folder: None,
        }
    }

    #[test]
    fn catalog_get_finds_by_name() {
        let mut c = Catalog::default();
        assert!(c.get("nope").is_none());
        c.skills.push(demo_skill("demo", Source::BuiltIn));
        assert_eq!(c.get("demo").map(|s| s.folder.as_str()), Some("demo"));
        assert!(!c.is_ambiguous("demo"));
        c.ambiguous.push(("twin".to_owned(), 2));
        assert!(c.is_ambiguous("twin"));
    }
}
