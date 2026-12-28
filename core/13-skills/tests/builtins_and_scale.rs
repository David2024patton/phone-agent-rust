//! Cross-module checks: the shipped playbooks are clean, and
//! matching still works when the catalog holds fifty skills.
//!
//! The bundle count pinned here is the
//! skills_bundled_expected_count setting's default in
//! core/01-config (34): the ten per-app playbooks, the
//! capability router, and the 22 development skills ported
//! in 0.36.94 for KG36 (24 in the original, minus asstest
//! and browser, which do not apply here; the reasons are in
//! docs/DRIFT-0.36.94.md).

use std::collections::BTreeMap;

use pa_skills::{builtin_skills, match_triggers, Skill, Source};

/// The whole bundled set, sorted: every name unique across
/// the bundle, which the sorted-list equality below proves
/// together with the count.
const EXPECTED_NAMES: &[&str] = &[
    "alpha83-environment",
    "android-build",
    "android-compose",
    "android-crash",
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
    "architecture-diagram",
    "capability-router",
    "design-tokens",
    "doctor",
    "git",
    "grill-me",
    "linux-env",
    "node-api",
    "plan",
    "popular-web-designs",
    "pro-creation",
    "react-frontend",
    "review",
    "simplify-code",
    "sketch",
    "spike",
    "systematic-debugging",
    "test-driven-development",
    "web-design",
    "web-docs",
];

#[test]
fn all_thirty_four_builtins_parse_and_match_their_folders() {
    // The real body cap is the skill_body_max_bytes setting
    // default, 32768.
    let catalog = builtin_skills(32768);
    assert!(catalog.refusals.is_empty(), "{:?}", catalog.refusals);
    assert_eq!(catalog.skills.len(), EXPECTED_NAMES.len());
    let mut names: Vec<&str> = catalog.skills.iter().map(|s| s.name.as_str()).collect();
    names.sort();
    names.dedup();
    // Dedup before the compare: a duplicated name would
    // shrink the list and fail here, so uniqueness across
    // the whole bundle is pinned, not just the set.
    assert_eq!(names, EXPECTED_NAMES);
    for skill in &catalog.skills {
        assert_eq!(skill.folder, skill.name);
        assert_eq!(skill.source, Source::BuiltIn);
        assert!(
            skill.body_bytes < 32768,
            "{} body {}",
            skill.name,
            skill.body_bytes
        );
        assert!(!skill.body.is_empty(), "{}", skill.name);
        // The app playbooks name their app; the capability
        // router is not an app playbook and names none.
        if skill.name.starts_with("app-") {
            assert!(!skill.apps.is_empty(), "{}", skill.name);
        }
        // No em dash and no old product name anywhere in a
        // bundled skill's text or support files (the name
        // scrub law, and the campaign's no-em-dash rule for
        // ported content).
        for text in std::iter::once(&skill.raw).chain(skill.support.values()) {
            assert!(!text.contains('\u{2014}'), "{} has an em dash", skill.name);
            assert!(
                !text.contains("AndroidHarness"),
                "{} names the old product",
                skill.name
            );
            assert!(
                !text.contains("Sanuu7"),
                "{} names the old referer",
                skill.name
            );
        }
    }
    // The router playbook carries its reference file as a
    // support file through the built-in support table.
    let router = catalog
        .skills
        .iter()
        .find(|s| s.name == "capability-router")
        .unwrap();
    assert_eq!(
        router.linked_files,
        vec!["references/decision-points.md".to_owned()]
    );
    assert!(router
        .support
        .get("references/decision-points.md")
        .map(|text| text.contains("Decision points"))
        .unwrap_or(false));
    // The ported android-build skill carries its whole
    // support set (references, script, and the hello-java
    // template tree) through the same table.
    let build = catalog
        .skills
        .iter()
        .find(|s| s.name == "android-build")
        .unwrap();
    assert_eq!(
        build.linked_files,
        vec![
            "references/gradle-on-device.md".to_owned(),
            "references/release.md".to_owned(),
            "scripts/build-apk.sh".to_owned(),
            "templates/hello-java/AndroidManifest.xml".to_owned(),
            "templates/hello-java/gitignore.txt".to_owned(),
            "templates/hello-java/res/values/strings.xml".to_owned(),
            "templates/hello-java/src/com/example/hello/MainActivity.java".to_owned(),
        ]
    );
    assert!(build
        .support
        .get("scripts/build-apk.sh")
        .map(|text| text.contains("aapt2"))
        .unwrap_or(false));
    // The ported popular-web-designs skill carries its
    // brand catalog.
    let designs = catalog
        .skills
        .iter()
        .find(|s| s.name == "popular-web-designs")
        .unwrap();
    assert_eq!(
        designs.linked_files,
        vec!["references/catalog.md".to_owned()]
    );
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
        category: "general".to_owned(),
        fields: BTreeMap::new(),
        model_invocable: true,
        user_invocable: true,
        enabled: true,
        source: Source::User,
        folder: name,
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
fn the_fiftieth_skill_still_matches_by_app_and_keyword() {
    let skills: Vec<Skill> = (0..50).map(generated).collect();

    let by_app = match_triggers(&skills, Some("com.example.last"), "");
    assert_eq!(by_app.len(), 1);
    assert_eq!(by_app[0].name, "skill-49");

    let by_word = match_triggers(&skills, None, "please run the zzlastword job");
    assert_eq!(by_word.len(), 1);
    assert_eq!(by_word[0].name, "skill-49");
}
