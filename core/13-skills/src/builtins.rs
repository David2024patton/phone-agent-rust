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
];

/// The built-in support table: (folder, support key,
/// text) for every support file a built-in playbook
/// carries. Support files cannot ride `include_str!` of
/// SKILL.md alone, so they are tabled here keyed exactly
/// the way folder scans key them.
pub const BUILTIN_SUPPORT: &[(&str, &str, &str)] = &[(
    "capability-router",
    "references/decision-points.md",
    include_str!("../playbooks/capability-router/references/decision-points.md"),
)];
