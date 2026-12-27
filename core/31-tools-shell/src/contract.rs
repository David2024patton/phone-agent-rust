//! The shell tools contract table: one entry per tool,
//! naming the tool, its plain title for the toggle sheet,
//! its class, its model facing description, and its one
//! line plain description for the toggle sheet. This
//! table is the single place the family is listed; every
//! other file reads it. Names and classes follow the
//! original's shell and packages family (MAPPING-LEDGER
//! Part 3); the foreground shell tool itself is the
//! workspace family's Bash and is not repeated here.

/// The tool family name the registry loads this crate under.
pub const TOOL_FAMILY: &str = "shell_tools";

/// One tool in the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    /// The tool name the model calls.
    pub name: &'static str,
    /// Plain title shown on the toggle sheet.
    pub title: &'static str,
    /// The tool class word: read_only, world_acting, or
    /// sensitive.
    pub class: &'static str,
    /// The description the model schema carries.
    pub description: &'static str,
    /// One line plain description for the toggle sheet.
    pub line: &'static str,
}

/// Every tool in the family, in the original's order.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "shell_background",
        title: "Shell background",
        class: "world_acting",
        description: "Start a long-running shell command in the background (e.g. a dev server). It runs as an app child in the workspace folder; its output goes to a log file. Returns a process id. Use bg_list to inspect and bg_kill to stop it.",
        line: "Start a shell command in the background.",
    },
    ToolSpec {
        name: "bg_list",
        title: "Background jobs list",
        class: "read_only",
        description: "List background jobs owned by this chat by default. Use scope=workspace or scope=all to inspect earlier or other chats before starting another server. Includes working directories, ownership, and a tail of each job's log.",
        line: "List background shell jobs.",
    },
    ToolSpec {
        name: "bg_kill",
        title: "Background job kill",
        class: "world_acting",
        description: "Kill a background shell process by its id.",
        line: "Stop a background shell job.",
    },
    ToolSpec {
        name: "pkg_install",
        title: "Package install",
        class: "world_acting",
        description: "Install one or more packages from the Linux toolchain repository (e.g. 'ripgrep', 'jq', 'clang', 'rust', 'tmux', 'curl', 'tree', 'openjdk-17'). Dependencies are resolved and installed automatically. NOTE: Requires explicit user approval before downloading packages.",
        line: "Install packages into the Linux environment.",
    },
    ToolSpec {
        name: "pkg_search",
        title: "Package search",
        class: "read_only",
        description: "Search the Linux toolchain repository for available packages by keyword or tool name.",
        line: "Search the Linux toolchain package repository.",
    },
    ToolSpec {
        name: "pkg_list",
        title: "Package list",
        class: "read_only",
        description: "List the packages installed in the Linux environment.",
        line: "List installed Linux environment packages.",
    },
    ToolSpec {
        name: "read_logcat",
        title: "Read logcat",
        class: "read_only",
        description: "Read recent device log lines (logcat) from this device, newest last, optionally filtered by tag and priority. Use it to see why an app or a background job misbehaved.",
        line: "Read recent device log lines.",
    },
    ToolSpec {
        name: "device_owner_shell",
        title: "Device owner shell",
        class: "sensitive",
        description: "Run a shell command through the device owner route (the original's Dhizuku device owner shell), for device policy level commands. Runs as a sensitive operation, so the user approves it first.",
        line: "Run a shell command through the device owner route.",
    },
    ToolSpec {
        name: "android_sdk_install",
        title: "Android SDK install",
        class: "world_acting",
        description: "Install the Android build toolchain packages (openjdk, d8, apksigner, aapt2, and gradle when asked) plus the android.jar for one supported Android platform, into the Linux environment. NOTE: Requires explicit user approval before downloading packages.",
        line: "Install the Android SDK build toolchain.",
    },
    ToolSpec {
        name: "env_status",
        title: "Environment status",
        class: "read_only",
        description: "Report the state of the on-device environment: the workspace folder, the shell, git, logcat, the package backend, the SDK setup, and how many background jobs are running.",
        line: "Report the on-device environment's state.",
    },
    ToolSpec {
        name: "doctor",
        title: "Doctor",
        class: "read_only",
        description: "Run the environment health checks and report each one plainly: workspace writable, shell runs, git present and identified, background store readable, logcat present. Use it when tools misbehave or before a build task.",
        line: "Check the environment's health, line by line.",
    },
];

/// True when `name` is one of this family's tools.
pub fn is_shell_tool(name: &str) -> bool {
    spec_for(name).is_some()
}

/// The spec for `name`, or None when it is not a shell tool.
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|spec| spec.name == name)
}

/// The class default for a toggle: the safe read class
/// starts on, the world acting and sensitive classes
/// start off.
pub fn class_default_on(class: &str) -> bool {
    matches!(class, "read_only")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_has_eleven_tools_with_unique_names() {
        assert_eq!(TOOL_FAMILY, "shell_tools");
        assert_eq!(TOOL_SPECS.len(), 11);
        for (i, spec) in TOOL_SPECS.iter().enumerate() {
            assert!(is_shell_tool(spec.name));
            assert_eq!(spec_for(spec.name), Some(spec));
            assert!(!spec.description.is_empty(), "{}", spec.name);
            assert!(!spec.line.is_empty(), "{}", spec.name);
            for other in &TOOL_SPECS[i + 1..] {
                assert_ne!(spec.name, other.name);
            }
        }
        assert!(!is_shell_tool("Bash"));
        assert!(!is_shell_tool("shell"));
        assert_eq!(spec_for("nope"), None);
    }

    #[test]
    fn names_match_the_original_remainder() {
        let names: Vec<&str> = TOOL_SPECS.iter().map(|spec| spec.name).collect();
        assert_eq!(
            names,
            [
                "shell_background",
                "bg_list",
                "bg_kill",
                "pkg_install",
                "pkg_search",
                "pkg_list",
                "read_logcat",
                "device_owner_shell",
                "android_sdk_install",
                "env_status",
                "doctor",
            ]
        );
    }

    #[test]
    fn class_defaults_match_the_plan() {
        assert!(class_default_on("read_only"));
        assert!(!class_default_on("world_acting"));
        assert!(!class_default_on("sensitive"));
        let sensitive: Vec<&str> = TOOL_SPECS
            .iter()
            .filter(|spec| spec.class == "sensitive")
            .map(|spec| spec.name)
            .collect();
        assert_eq!(sensitive, ["device_owner_shell"]);
    }
}
