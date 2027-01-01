//! The package backend seam: the package tools run
//! through configured command templates (the shell
//! fills them from the named settings). An empty
//! template means no package backend is provisioned,
//! and the tools answer with the original's plain
//! environment-not-ready sentence, the same answer the
//! original gives before its Linux environment is
//! installed.
//!
//! Since 0.36.140 (environment series part A) the
//! real Linux environment backend (core/38-linux-env)
//! sits behind this seam for pkg_search and pkg_list
//! when the shell hands its config in, and env_status
//! reports the real prefix state. pkg_install stays
//! on the template seam in part A; wiring it to the
//! backend is part B's job.

use crate::config::ShellToolsConfig;
use crate::diag;
use crate::runner::{shell_quote, CommandRunner};
use crate::tools::ShellToolOutcome;

/// The original's pkg_install sentence for a missing
/// environment.
pub const ENV_NOT_READY: &str =
    "Linux environment is not ready or not installed. The environment must be installed first.";

/// True when a package name is safe to hand a package
/// manager: the original's SSH side validation shape.
pub fn valid_package_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '_' | '.' | '-'))
}

/// The not-configured outcome, with its diag line.
pub fn backend_missing() -> ShellToolOutcome {
    let mut outcome = ShellToolOutcome::error(ENV_NOT_READY);
    outcome.notices.push(diag::pkg_backend_missing_line());
    outcome
}

/// Build the Linux environment manager when the shell
/// handed an environment config in and it is enabled.
/// The manager is built per call, so its index cache
/// lives for one tool call; a process-wide shared
/// manager is part B's wiring concern.
pub fn linux_env_manager(config: &ShellToolsConfig) -> Option<pa_linux_env::LinuxEnvManager> {
    let env = config.linux_env.as_ref().filter(|env| env.enabled)?;
    let fetcher = std::sync::Arc::new(pa_linux_env::UreqFetcher::new(
        env.connect_timeout_ms,
        env.read_timeout_ms,
    ));
    Some(pa_linux_env::LinuxEnvManager::new(env.clone(), fetcher))
}

/// Shape search matches the original PkgTools way:
/// a "Found N package(s):" head (N after the 25 cap
/// the caller applies), then per match a bullet with
/// name, version, size in KB and an [installed] mark
/// when the marker carries it, with the description
/// on the next line indented. No matches reads as
/// the original's plain sentence.
pub fn search_output(
    query: &str,
    matches: &[pa_linux_env::PkgMeta],
    installed: &std::collections::BTreeSet<String>,
) -> String {
    if matches.is_empty() {
        return format!("No packages found matching '{query}'.");
    }
    let mut out = format!("Found {} package(s):\n", matches.len());
    for meta in matches {
        let status = if installed.contains(&meta.name) {
            "[installed]"
        } else {
            ""
        };
        let size_kb = meta.size.div_ceil(1024);
        out.push_str(&format!(
            "• {} ({}) - {} KB {}\n",
            meta.name, meta.version, size_kb, status
        ));
        if !meta.description.trim().is_empty() {
            out.push_str(&format!("  {}\n", meta.description));
        }
    }
    out.trim_end().to_owned()
}

/// Shape the installed list the original PkgTools
/// way: the plain sentence when nothing is marked,
/// else the count head and the sorted names joined.
pub fn list_output(installed: &[String]) -> String {
    if installed.is_empty() {
        return "No packages currently installed.".to_owned();
    }
    let mut sorted = installed.to_vec();
    sorted.sort();
    format!(
        "Installed packages ({}):\n{}",
        sorted.len(),
        sorted.join(", ")
    )
}

/// Run one configured template through the runner and
/// shape the result: success carries the output text, a
/// failure carries it as an error with its exit line.
pub fn run_template(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    template: &str,
    failure_prefix: &str,
) -> ShellToolOutcome {
    let res = runner.run(
        template,
        &config.root,
        config.pkg_timeout_ms,
        config.pkg_max_output_chars,
    );
    let mut text = res.stdout.trim_end().to_owned();
    if !res.stderr.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(res.stderr.trim_end());
    }
    if res.timed_out {
        return ShellToolOutcome::error(format!(
            "{failure_prefix}: killed after {} ms timeout",
            config.pkg_timeout_ms
        ));
    }
    if res.exit_code != 0 {
        if text.is_empty() {
            text = format!("exit code: {}", res.exit_code);
        } else {
            text.push_str(&format!("\nexit code: {}", res.exit_code));
        }
        return ShellToolOutcome::error(text);
    }
    ShellToolOutcome::ok(if text.is_empty() {
        "(no output)".to_owned()
    } else {
        text
    })
}

/// Substitute the {packages} placeholder with the
/// quoted, space joined package names.
pub fn fill_packages(template: &str, packages: &[String]) -> String {
    let joined = packages
        .iter()
        .map(|name| shell_quote(name))
        .collect::<Vec<String>>()
        .join(" ");
    template.replace("{packages}", &joined)
}

/// Substitute the {query} placeholder with the quoted
/// query.
pub fn fill_query(template: &str, query: &str) -> String {
    template.replace("{query}", &shell_quote(query))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_name_validation() {
        assert!(valid_package_name("ripgrep"));
        assert!(valid_package_name("openjdk-17"));
        assert!(valid_package_name("libstdc++"));
        assert!(!valid_package_name(""));
        assert!(!valid_package_name("-rf"));
        assert!(!valid_package_name("jq; rm"));
        assert!(!valid_package_name("a b"));
    }

    #[test]
    fn templates_fill_quoted_values() {
        assert_eq!(
            fill_packages(
                "pkg install -y {packages}",
                &["jq".to_owned(), "rip grep".to_owned()]
            ),
            "pkg install -y 'jq' 'rip grep'"
        );
        assert_eq!(fill_query("pkg search {query}", "jq"), "pkg search 'jq'");
    }

    fn meta(name: &str, version: &str, size: u64, description: &str) -> pa_linux_env::PkgMeta {
        pa_linux_env::PkgMeta {
            name: name.to_owned(),
            version: version.to_owned(),
            depends: vec![],
            filename: format!("pool/{name}.deb"),
            size,
            sha256: String::new(),
            description: description.to_owned(),
            installed_size_kb: 0,
        }
    }

    #[test]
    fn search_output_matches_the_original_shape() {
        let matches = vec![
            meta("jq", "1.7.1", 400_000, "JSON processor"),
            meta("jql", "7.0.0", 1_500_000, ""),
        ];
        let mut installed = std::collections::BTreeSet::new();
        installed.insert("jq".to_owned());
        let out = search_output("jq", &matches, &installed);
        assert_eq!(
            out,
            "Found 2 package(s):\n• jq (1.7.1) - 391 KB [installed]\n  JSON processor\n• jql (7.0.0) - 1465 KB "
                .trim_end()
        );
        assert_eq!(
            search_output("zzz", &[], &installed),
            "No packages found matching 'zzz'."
        );
    }

    #[test]
    fn list_output_matches_the_original_shape() {
        assert_eq!(list_output(&[]), "No packages currently installed.");
        assert_eq!(
            list_output(&["git".to_owned(), "bash".to_owned()]),
            "Installed packages (2):\nbash, git"
        );
    }
}
