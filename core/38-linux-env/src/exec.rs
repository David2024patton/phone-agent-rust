//! The execution road's front half (part B of the
//! environment series): given a command string, build
//! the process invocation that runs it inside the
//! provisioned environment on the app-uid tier.
//!
//! The outermost process is the prefix's bash,
//! launched through the dynamic linker when the
//! device offers one (app-private files cannot be
//! executed directly on Android 10 and up), with the
//! shim prelude in front of the command so every
//! toolchain binary resolves through its linker shim
//! function, and the manager's environment map over
//! the process (the map carries the termux-exec
//! preload that intercepts the child execs the shims
//! cannot reach). When the device offers no linker,
//! bash executes directly, the pre-API-29 shape this
//! app never ships on (its minimum is 29) but the
//! road keeps for honesty.
//!
//! The invocation is data, not a spawn: each tool
//! family's own runner keeps its spawn loop (its
//! timeout, its cancel machinery, its output caps)
//! and runs this argv with this environment. There is
//! exactly one place that decides how a command enters
//! the environment, and it is here.
//!
//! None means the environment cannot execute: no
//! bash in the prefix (never installed, or broken
//! away). Callers then take their own road exactly as
//! they did before part B, and the tools that must
//! not run outside the environment answer with the
//! environment-not-ready sentence instead.

use std::path::PathBuf;

use crate::config::LinuxEnvConfig;
use crate::envmap;
use crate::shims;

/// One ready-to-spawn process: the program, its
/// arguments, and the environment pairs to set on it
/// (over the caller's inherited environment).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    /// The program to spawn: the dynamic linker when
    /// one is offered, else the prefix's bash itself.
    pub program: String,
    /// The arguments: the bash path first when the
    /// linker leads, then -c and the full command
    /// (shim prelude plus the caller's command).
    pub args: Vec<String>,
    /// The environment map for the process.
    pub env: Vec<(String, String)>,
}

/// True when the environment can execute at all: the
/// prefix's bash is on disk. The proof is the file,
/// never the marker alone (the same rule the status
/// math runs on).
pub fn env_ready(config: &LinuxEnvConfig) -> bool {
    config.prefix().join("bin/bash").is_file()
}

/// The bash path inside the prefix.
pub fn bash_path(config: &LinuxEnvConfig) -> PathBuf {
    config.prefix().join("bin/bash")
}

/// Build the invocation for one command string, or
/// None when the environment cannot execute.
/// Regenerates the shim file when it is stale, as a
/// side effect, like the original's shell builders.
pub fn invocation_for(config: &LinuxEnvConfig, command: &str) -> Option<Invocation> {
    if !env_ready(config) {
        return None;
    }
    let bash = bash_path(config);
    let script = format!("{}{}", shims::shim_prelude(config), command);
    let mut args: Vec<String> = Vec::new();
    let program = match shims::linker_path() {
        Some(linker) => {
            args.push(bash.to_string_lossy().into_owned());
            linker.to_string_lossy().into_owned()
        }
        None => bash.to_string_lossy().into_owned(),
    };
    args.push("-c".to_owned());
    args.push(script);
    Some(Invocation {
        program,
        args,
        env: envmap::process_env(config),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config(tag: &str) -> LinuxEnvConfig {
        let root =
            std::env::temp_dir().join(format!("pa-linux-env-exec-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        LinuxEnvConfig {
            files_root: root,
            ..LinuxEnvConfig::default()
        }
    }

    #[test]
    fn no_bash_means_no_invocation() {
        let config = temp_config("nobash");
        assert!(!env_ready(&config));
        assert!(invocation_for(&config, "git --version").is_none());
        std::fs::remove_dir_all(&config.files_root).ok();
    }

    #[test]
    fn invocation_carries_the_prelude_the_command_and_the_map() {
        let config = temp_config("shape");
        let prefix = config.prefix();
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        std::fs::write(prefix.join("bin/bash"), b"\x7fELFfake").unwrap();
        std::fs::write(prefix.join("bin/git"), b"\x7fELFfake").unwrap();
        let inv = invocation_for(&config, "git --version").expect("invocation");
        // The command rides last, behind -c, with the
        // shim prelude in front of it.
        let script = inv.args.last().unwrap();
        assert!(script.ends_with("git --version"), "{script}");
        assert!(script.contains("alpha83-shims.sh"), "{script}");
        assert_eq!(inv.args[inv.args.len() - 2], "-c");
        // The program is the bash or the linker; either
        // way the bash path is in the argv.
        assert!(
            inv.program.ends_with("bash") || inv.args.iter().any(|a| a.ends_with("bash")),
            "{} {:?}",
            inv.program,
            inv.args
        );
        // The map is the manager's map, BASH_ENV
        // included now that the shim file exists.
        let get = |name: &str| {
            inv.env
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(get("PATH").map(|p| p.contains("/bin:")), Some(true),);
        assert!(get("BASH_ENV").is_some(), "{:?}", inv.env);
        assert!(get("GIT_EXEC_PATH").is_some());
        std::fs::remove_dir_all(&config.files_root).ok();
    }
}
