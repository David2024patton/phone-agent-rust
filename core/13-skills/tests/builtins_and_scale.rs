//! Cross-module checks: the shipped playbooks are clean, and
//! matching still works when the catalog holds fifty skills.

use pa_skills::{builtin_skills, match_triggers, Skill, Source};

#[test]
fn all_ten_builtins_parse_and_match_their_folders() {
    let catalog = builtin_skills(2000);
    assert!(catalog.refusals.is_empty(), "{:?}", catalog.refusals);
    let mut names: Vec<&str> = catalog.skills.iter().map(|s| s.name.as_str()).collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "app-calendar",
            "app-chrome",
            "app-files",
            "app-gmail",
            "app-maps",
            "app-messages",
            "app-photos",
            "app-settings",
            "app-whatsapp",
            "app-youtube",
        ]
    );
    for skill in &catalog.skills {
        assert_eq!(skill.folder, skill.name);
        assert_eq!(skill.source, Source::BuiltIn);
        assert!(
            skill.body_bytes < 2000,
            "{} body {}",
            skill.name,
            skill.body_bytes
        );
        assert!(!skill.apps.is_empty(), "{}", skill.name);
        assert!(!skill.body.is_empty(), "{}", skill.name);
    }
}

fn generated(i: usize) -> Skill {
    let name = format!("skill-{i:02}");
    let (apps, keywords) = if i == 49 {
        (
            vec!["com.example.last".to_owned()],
            vec!["zzlastword".to_owned()],
        )
    } else {
        (Vec::new(), Vec::new())
    };
    Skill {
        name: name.clone(),
        description: format!("Generated skill {i}"),
        when: String::new(),
        apps,
        tools: Vec::new(),
        keywords,
        source: Source::User,
        folder: name,
        body: String::new(),
        body_bytes: 0,
        hash: String::new(),
    }
}

#[test]
fn the_fiftieth_skill_still_matches_by_app_and_keyword() {
    let skills: Vec<Skill> = (0..50).map(generated).collect();

    let by_app = match_triggers(&skills, Some("com.example.last"), "");
    assert_eq!(by_app.len(), 1);
    assert_eq!(by_app[0].name, "skill-49");

    let by_word = match_triggers(&skills, None, "please run the zzlastword job");
    assert_eq!(by_word.len(), 1);
    assert_eq!(by_word[0].name, "skill-49");
}
