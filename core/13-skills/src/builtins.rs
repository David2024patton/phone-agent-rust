//! The built-in playbooks: shipped as data, not code.
//!
//! Each playbook lives in `playbooks/<name>/SKILL.md` next to
//! this crate and is compiled in with `include_str!`, the same
//! pattern pa-pals uses for its built-in data. Editing a
//! built-in playbook is editing that markdown file; no code
//! changes. Built-ins are parsed on every read: a bad file
//! lands in the catalog refusals with a plain words reason,
//! never a panic. The built-in data test keeps a bad file from
//! shipping.

/// The embedded table: (folder name, SKILL.md text).
pub const BUILTINS: &[(&str, &str)] = &[
    (
        "app-settings",
        include_str!("../playbooks/app-settings/SKILL.md"),
    ),
    ("app-files", include_str!("../playbooks/app-files/SKILL.md")),
    (
        "app-calendar",
        include_str!("../playbooks/app-calendar/SKILL.md"),
    ),
    (
        "app-photos",
        include_str!("../playbooks/app-photos/SKILL.md"),
    ),
    (
        "app-chrome",
        include_str!("../playbooks/app-chrome/SKILL.md"),
    ),
    ("app-gmail", include_str!("../playbooks/app-gmail/SKILL.md")),
    (
        "app-messages",
        include_str!("../playbooks/app-messages/SKILL.md"),
    ),
    (
        "app-youtube",
        include_str!("../playbooks/app-youtube/SKILL.md"),
    ),
    ("app-maps", include_str!("../playbooks/app-maps/SKILL.md")),
    (
        "app-whatsapp",
        include_str!("../playbooks/app-whatsapp/SKILL.md"),
    ),
    (
        "capability-router",
        include_str!("../playbooks/capability-router/SKILL.md"),
    ),
    (
        "pro-creation",
        include_str!("../playbooks/pro-creation/SKILL.md"),
    ),
    (
        "android-build",
        include_str!("../playbooks/android-build/SKILL.md"),
    ),
    (
        "android-compose",
        include_str!("../playbooks/android-compose/SKILL.md"),
    ),
    (
        "android-crash",
        include_str!("../playbooks/android-crash/SKILL.md"),
    ),
    (
        "alpha83-environment",
        include_str!("../playbooks/alpha83-environment/SKILL.md"),
    ),
    (
        "architecture-diagram",
        include_str!("../playbooks/architecture-diagram/SKILL.md"),
    ),
    (
        "design-tokens",
        include_str!("../playbooks/design-tokens/SKILL.md"),
    ),
    ("doctor", include_str!("../playbooks/doctor/SKILL.md")),
    ("git", include_str!("../playbooks/git/SKILL.md")),
    ("grill-me", include_str!("../playbooks/grill-me/SKILL.md")),
    ("linux-env", include_str!("../playbooks/linux-env/SKILL.md")),
    ("node-api", include_str!("../playbooks/node-api/SKILL.md")),
    ("plan", include_str!("../playbooks/plan/SKILL.md")),
    (
        "popular-web-designs",
        include_str!("../playbooks/popular-web-designs/SKILL.md"),
    ),
    (
        "react-frontend",
        include_str!("../playbooks/react-frontend/SKILL.md"),
    ),
    ("review", include_str!("../playbooks/review/SKILL.md")),
    (
        "simplify-code",
        include_str!("../playbooks/simplify-code/SKILL.md"),
    ),
    ("sketch", include_str!("../playbooks/sketch/SKILL.md")),
    ("spike", include_str!("../playbooks/spike/SKILL.md")),
    (
        "systematic-debugging",
        include_str!("../playbooks/systematic-debugging/SKILL.md"),
    ),
    (
        "test-driven-development",
        include_str!("../playbooks/test-driven-development/SKILL.md"),
    ),
    (
        "web-design",
        include_str!("../playbooks/web-design/SKILL.md"),
    ),
    ("web-docs", include_str!("../playbooks/web-docs/SKILL.md")),
];

/// The built-in support table: (folder, support key,
/// text) for every support file a built-in playbook
/// carries. Support files cannot ride `include_str!` of
/// SKILL.md alone, so they are tabled here keyed exactly
/// the way folder scans key them.
pub const BUILTIN_SUPPORT: &[(&str, &str, &str)] = &[
    (
        "capability-router",
        "references/decision-points.md",
        include_str!("../playbooks/capability-router/references/decision-points.md"),
    ),
    (
        "android-build",
        "references/gradle-on-device.md",
        include_str!("../playbooks/android-build/references/gradle-on-device.md"),
    ),
    (
        "android-build",
        "references/release.md",
        include_str!("../playbooks/android-build/references/release.md"),
    ),
    (
        "android-build",
        "scripts/build-apk.sh",
        include_str!("../playbooks/android-build/scripts/build-apk.sh"),
    ),
    (
        "android-build",
        "templates/hello-java/AndroidManifest.xml",
        include_str!("../playbooks/android-build/templates/hello-java/AndroidManifest.xml"),
    ),
    (
        "android-build",
        "templates/hello-java/gitignore.txt",
        include_str!("../playbooks/android-build/templates/hello-java/gitignore.txt"),
    ),
    (
        "android-build",
        "templates/hello-java/res/values/strings.xml",
        include_str!("../playbooks/android-build/templates/hello-java/res/values/strings.xml"),
    ),
    (
        "android-build",
        "templates/hello-java/src/com/example/hello/MainActivity.java",
        include_str!("../playbooks/android-build/templates/hello-java/src/com/example/hello/MainActivity.java"),
    ),
    (
        "popular-web-designs",
        "references/catalog.md",
        include_str!("../playbooks/popular-web-designs/references/catalog.md"),
    ),
];
