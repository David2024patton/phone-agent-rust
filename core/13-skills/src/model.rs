//! The data shapes every other file in this crate works with.

/// Where a skill came from. Built-ins ship with the app and are
/// trusted. User skills come from a folder on disk and load only
/// when the owner has approved their exact current text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    BuiltIn,
    User,
}

impl Source {
    /// Short machine word for logs and storage.
    pub fn as_str(&self) -> &'static str {
        match self {
            Source::BuiltIn => "built_in",
            Source::User => "user",
        }
    }

    /// Plain words for the owner.
    pub fn words(&self) -> &'static str {
        match self {
            Source::BuiltIn => "Built in",
            Source::User => "Added by you",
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
    pub source: Source,
    pub folder: String,
    pub body: String,
    pub body_bytes: u64,
    pub hash: String,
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
}

impl Catalog {
    /// Find a loaded skill by its exact name.
    pub fn get(&self, name: &str) -> Option<&Skill> {
        self.skills.iter().find(|s| s.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_words_are_stable() {
        assert_eq!(Source::BuiltIn.as_str(), "built_in");
        assert_eq!(Source::User.as_str(), "user");
        assert_eq!(Source::BuiltIn.words(), "Built in");
        assert_eq!(Source::User.words(), "Added by you");
    }

    #[test]
    fn catalog_get_finds_by_name() {
        let mut c = Catalog::default();
        assert!(c.get("nope").is_none());
        c.skills.push(Skill {
            name: "demo".into(),
            description: "d".into(),
            when: String::new(),
            apps: Vec::new(),
            tools: Vec::new(),
            keywords: Vec::new(),
            source: Source::BuiltIn,
            folder: "demo".into(),
            body: String::new(),
            body_bytes: 0,
            hash: String::new(),
        });
        assert_eq!(c.get("demo").map(|s| s.folder.as_str()), Some("demo"));
    }
}
