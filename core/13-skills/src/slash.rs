//! The slash name set: the names the chat offers after
//! "/", the original's slashNames(). Enabled, user-
//! invocable winners only, plus the plain suffix of a
//! `plugin:skill` name when exactly one listed skill
//! carries that suffix and the suffix is not itself a
//! listed name. (Our skill names cannot contain ":", so
//! the suffix rule is vacuous today; it is implemented as
//! written so a future plugin source inherits it.)

use crate::model::Skill;

/// The slash names for a stamped catalog (winners with
/// their enabled flags set), sorted for a stable surface.
pub fn slash_names(skills: &[Skill]) -> Vec<String> {
    let names: Vec<&str> = skills
        .iter()
        .filter(|s| s.enabled && s.user_invocable)
        .map(|s| s.name.as_str())
        .collect();
    let mut out: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    // The plain suffix rule: group the colon-carrying
    // names by what follows the first colon; a suffix
    // carried by exactly one and not itself listed joins.
    let mut suffixes: Vec<(&str, usize)> = Vec::new();
    for name in names.iter().filter(|n| n.contains(':')) {
        let suffix = name.split_once(':').map(|(_, rest)| rest).unwrap_or("");
        if let Some(entry) = suffixes.iter_mut().find(|(s, _)| *s == suffix) {
            entry.1 += 1;
        } else {
            suffixes.push((suffix, 1));
        }
    }
    for (suffix, count) in suffixes {
        if count == 1 && !names.contains(&suffix) && !suffix.is_empty() {
            out.push(suffix.to_owned());
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::demo_skill;
    use crate::model::Source;

    #[test]
    fn slash_names_take_enabled_user_invocable_winners() {
        let mut on = demo_skill("alpha", Source::User);
        on.enabled = true;
        let mut off = demo_skill("beta", Source::User);
        off.enabled = false;
        let mut hidden = demo_skill("gamma", Source::User);
        hidden.enabled = true;
        hidden.user_invocable = false;
        let names = slash_names(&[on, off, hidden]);
        assert_eq!(names, vec!["alpha".to_owned()]);
    }

    #[test]
    fn a_user_only_skill_stays_slash_invocable() {
        // disable-model-invocation does not leave the slash
        // list; that is the stated point of the flag.
        let mut user_only = demo_skill("alpha", Source::User);
        user_only.model_invocable = false;
        assert_eq!(slash_names(&[user_only]), vec!["alpha".to_owned()]);
    }
}
