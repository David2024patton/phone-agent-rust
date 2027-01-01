//! The Bash tool: run one shell command with the
//! workspace as its working directory and return its
//! output.
//!
//! Before anything runs, the command is scanned token by
//! token: a ".." step or an absolute path outside the
//! workspace (system folders aside) refuses the call. The
//! scan is a guard rail, not a sandbox; the command still
//! runs as a normal shell process, so the tool is world
//! acting and off by default. Output is read on helper
//! threads while the main thread waits for the command
//! to exit. No clock kills the command (David's ruling,
//! 2026-12-22): it runs until it exits or the run's own
//! stop machinery ends it. That stop machinery is real
//! since KG17: the command spawns in its own process
//! group, the poll loop watches the run cancel latch on
//! every poll, and a landed stop kills the whole group,
//! shell and children together, so the step settles as
//! stopped instead of running to its natural end (the
//! DRIFT-0.36.11 remainder, now closed). When it is still
//! running past the notice threshold in the config, one
//! plain notice line is recorded on the outcome for the
//! shell's diag log, so a long command stays visible.

use std::io::Read as _;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::tools::WorkspaceToolOutcome;

/// Absolute path prefixes a command may name even though
/// they sit outside the workspace: the phone system
/// folders a shell normally needs.
const ALLOWED_OUTSIDE_PREFIXES: &[&str] = &["/system", "/vendor", "/apex", "/bin", "/sbin"];

/// Split a command into tokens on whitespace, shell
/// separators, and quotes, so quoted paths are checked as
/// whole tokens too.
fn tokens(command: &str) -> Vec<String> {
    command
        .split(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    '&' | '|' | ';' | '<' | '>' | '(' | ')' | '\'' | '"' | '`'
                )
        })
        .filter(|token| !token.is_empty())
        .map(|token| token.to_string())
        .collect()
}

/// Lexically normalized parts of a path, for prefix
/// checks. Returns None when a ".." climbs above the
/// filesystem root.
fn normalized_parts(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(name.to_string()),
        }
    }
    parts
}

fn is_inside_workspace(config: &WorkspaceConfig, token: &str) -> bool {
    let token_parts = normalized_parts(token);
    let root_text = config.root.to_string_lossy().into_owned();
    if token_parts == normalized_parts(&root_text)
        || (token_parts.len() > normalized_parts(&root_text).len()
            && token_parts[..normalized_parts(&root_text).len()]
                == normalized_parts(&root_text)[..])
    {
        return true;
    }
    if let Ok(canonical) = config.root.canonicalize() {
        let canonical_text = canonical.to_string_lossy().into_owned();
        let root_parts = normalized_parts(&canonical_text);
        return token_parts.len() >= root_parts.len()
            && token_parts[..root_parts.len()] == root_parts[..];
    }
    false
}

/// Commands that only read their arguments, or run a
/// script they are given: the only commands whose
/// arguments may point into a skill folder. The original's
/// SKILL_READERS set, verbatim.
const SKILL_READERS: &[&str] = &[
    "cat",
    "head",
    "tail",
    "ls",
    "stat",
    "file",
    "wc",
    "sort",
    "diff",
    "cmp",
    "less",
    "more",
    "tree",
    "du",
    "sha1sum",
    "sha256sum",
    "md5sum",
    "grep",
    "egrep",
    "fgrep",
    "rg",
    "xxd",
    "od",
    "readlink",
    "realpath",
    "test",
    "[",
    "find",
    "cp",
    "python",
    "python3",
    "node",
    "bash",
    "sh",
    "perl",
    "ruby",
];

/// The find actions that write: a find carrying any of
/// them loses the skill folder privilege entirely. The
/// original's FIND_ACTIONS set, verbatim.
const FIND_WRITE_ACTIONS: &[&str] = &[
    "-delete", "-exec", "-execdir", "-ok", "-okdir", "-fprint", "-fprint0", "-fprintf", "-fls",
];

/// Interpreters whose -c or -e argument is code: paths
/// embedded in that code are checked as plain outside
/// paths, with no skill privilege, as the original does.
const SCRIPT_INTERPRETERS: &[&str] = &["python", "python3", "node", "perl", "ruby", "sh", "bash"];

/// Resolve a path for containment: canonicalize it when
/// it exists; otherwise canonicalize its nearest existing
/// ancestor and re-append the rest, so a not-yet-created
/// destination is judged by where it would land. A
/// symlink inside a skill folder resolves to its target,
/// so it gains nothing, the original's rule.
fn resolved_path(path: &std::path::Path) -> std::path::PathBuf {
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut current = path;
    loop {
        match current.canonicalize() {
            Ok(canonical) => {
                let mut out = canonical;
                for part in rest.iter().rev() {
                    out.push(part);
                }
                return out;
            }
            Err(_) => match (current.file_name(), current.parent()) {
                (Some(name), Some(parent)) => {
                    rest.push(name.to_os_string());
                    current = parent;
                }
                _ => return path.to_path_buf(),
            },
        }
    }
}

/// Whether an absolute path token lands inside one of the
/// skill folders, decided on resolved paths.
fn inside_skill_folder(config: &WorkspaceConfig, token: &str) -> bool {
    if config.skill_folders.is_empty() {
        return false;
    }
    let resolved = resolved_path(std::path::Path::new(token));
    config.skill_folders.iter().any(|folder| {
        let base = folder.canonicalize().unwrap_or_else(|_| folder.clone());
        resolved == base || resolved.starts_with(&base)
    })
}

/// Split a command into its sub-commands on the shell
/// separators, so each segment's command word can be
/// judged on its own.
fn segments(command: &str) -> Vec<String> {
    command
        .split([';', '&', '|', '\n'])
        .map(|part| part.to_owned())
        .collect()
}

/// The command word of one segment: the first token that
/// is not a VAR=value assignment, reduced to its basename,
/// with the index it sits at.
fn command_word(tokens: &[String]) -> Option<(usize, &str)> {
    for (index, token) in tokens.iter().enumerate() {
        let is_assignment = match token.split_once('=') {
            Some((name, _)) => {
                !name.is_empty()
                    && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && !token.starts_with('-')
            }
            None => false,
        };
        if is_assignment {
            continue;
        }
        let base = token.rsplit('/').next().unwrap_or(token.as_str());
        return Some((index, base));
    }
    None
}

/// The path glued to an option, as in
/// --target-directory=/x or -C/x; None for anything else.
/// The original's optionValue.
fn option_value(token: &str) -> Option<String> {
    if token.starts_with("--") {
        if let Some(eq) = token.find('=') {
            return Some(token[eq + 1..].trim_matches(['\'', '"']).to_owned());
        }
        return None;
    }
    let bytes = token.as_bytes();
    if token.len() > 2
        && bytes[0] == b'-'
        && (bytes[1] as char).is_ascii_alphabetic()
        && bytes[2] == b'/'
    {
        return Some(token[2..].trim_matches(['\'', '"']).to_owned());
    }
    None
}

/// The targets of redirection operators in the raw
/// command: the first token after each `>` or `<`. A
/// target inside a skill folder is always refused,
/// whichever way the data flows, as the original's
/// isRedirection check does.
fn redirect_targets(command: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = command.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'>' || bytes[i] == b'<' {
            let rest = &command[i + 1..];
            let rest = rest.strip_prefix('>').unwrap_or(rest);
            let rest = rest.trim_start();
            if let Some(target) = tokens(rest).into_iter().next() {
                out.push(target);
            }
        }
        i += 1;
    }
    out
}

/// Whether one segment may point into the skill folders
/// at argument position `index` with path `path`: the
/// original's skillAccess plus its command-position rule.
/// Reading and running are fine, changing is not.
fn skill_access(
    config: &WorkspaceConfig,
    tokens: &[String],
    cmd: Option<(usize, &str)>,
    index: usize,
    path: &str,
) -> bool {
    if !inside_skill_folder(config, path) {
        return false;
    }
    let Some((cmd_index, name)) = cmd else {
        return false;
    };
    // Running a skill's own script as the command is
    // allowed: the path sits at the command position.
    if index == cmd_index {
        return true;
    }
    // echo and printf arguments are literal text, not
    // access at all.
    if name == "echo" || name == "printf" {
        return true;
    }
    if !SKILL_READERS.contains(&name) {
        return false;
    }
    if name == "find"
        && tokens
            .iter()
            .any(|t| FIND_WRITE_ACTIONS.contains(&t.as_str()))
    {
        return false;
    }
    if name == "cp" {
        // A -t or --target-directory anywhere takes the
        // privilege away entirely.
        let has_target_flag = tokens.iter().any(|t| {
            t == "-t"
                || t.starts_with("--target-directory")
                || (t.starts_with('-') && !t.starts_with("--") && t[1..].contains('t'))
        });
        if has_target_flag {
            return false;
        }
        // The last operand of cp is where it writes.
        let operands: Vec<usize> = tokens
            .iter()
            .enumerate()
            .skip(cmd_index + 1)
            .filter(|(_, t)| !t.starts_with('-'))
            .map(|(i, _)| i)
            .collect();
        if operands.last() == Some(&index) {
            return false;
        }
    }
    true
}

/// The pre-run escape scan. Returns the refusal text when
/// the command reaches outside the workspace. Skill
/// folders named in the config are the one carve-out: a
/// command may read and run what is inside them through
/// the reader set, but never change them.
fn scan_command(config: &WorkspaceConfig, command: &str) -> Option<String> {
    for token in tokens(command) {
        if token == ".."
            || token.starts_with("../")
            || token.contains("/../")
            || token.ends_with("/..")
        {
            return Some(
                "That command reaches outside the workspace with \"..\", so Bash stopped."
                    .to_string(),
            );
        }
    }
    if !config.skill_folders.is_empty() {
        for target in redirect_targets(command) {
            if target.starts_with('/') && inside_skill_folder(config, &target) {
                return Some(format!(
                    "That command points a redirection at {target}, which is inside a skill folder, so Bash stopped."
                ));
            }
        }
    }
    for segment in segments(command) {
        let toks = tokens(&segment);
        if toks.is_empty() {
            continue;
        }
        let cmd = command_word(&toks);
        // For search and stream-edit commands the first
        // non-option argument is a pattern, not a path.
        let pattern_index = cmd.and_then(|(cmd_index, name)| {
            if ["grep", "egrep", "fgrep", "rg", "sed", "awk"].contains(&name) {
                toks.iter()
                    .enumerate()
                    .skip(cmd_index + 1)
                    .find(|(_, t)| !t.starts_with('-'))
                    .map(|(i, _)| i)
            } else {
                None
            }
        });
        // Code handed to an interpreter with -c or -e:
        // everything after the flag is code text, and
        // paths inside code get no skill privilege, as in
        // the original. (Our tokenizer shatters the quoted
        // code string, so the whole tail counts as code.)
        let embedded_from = cmd.and_then(|(_, name)| {
            if SCRIPT_INTERPRETERS.contains(&name) {
                toks.iter().position(|t| t == "-c" || t == "-e")
            } else {
                None
            }
        });
        for (index, token) in toks.iter().enumerate() {
            // The paths this token carries: itself when it
            // is absolute, plus any option-glued value.
            let mut paths: Vec<&str> = Vec::new();
            if token.starts_with('/') {
                paths.push(token.as_str());
            }
            let glued = option_value(token);
            if let Some(value) = &glued {
                if value.starts_with('/') {
                    paths.push(value.as_str());
                }
            }
            let embedded = embedded_from.is_some_and(|flag| index > flag);
            for path in paths {
                if is_inside_workspace(config, path) {
                    continue;
                }
                let allowed = ALLOWED_OUTSIDE_PREFIXES
                    .iter()
                    .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}/")));
                if allowed {
                    continue;
                }
                if embedded && inside_skill_folder(config, path) {
                    return Some(format!(
                        "That command uses {path}, which is outside the workspace, so Bash stopped."
                    ));
                }
                if Some(index) != pattern_index && skill_access(config, &toks, cmd, index, path) {
                    continue;
                }
                if Some(index) == pattern_index && inside_skill_folder(config, path) {
                    // A pattern that happens to spell a
                    // skill path is literal text.
                    continue;
                }
                return Some(format!(
                    "That command uses {path}, which is outside the workspace, so Bash stopped."
                ));
            }
        }
    }
    None
}

/// Combine stdout and stderr the way result text carries
/// them, cap the result, and add the truncation line when
/// the cap cut it.
fn combined_output(config: &WorkspaceConfig, stdout: &[u8], stderr: &[u8]) -> String {
    let mut text = String::from_utf8_lossy(stdout).into_owned();
    if !stderr.is_empty() {
        text.push_str("\n[stderr]\n");
        text.push_str(&String::from_utf8_lossy(stderr));
    }
    let cap = config.bash_max_output_bytes as usize;
    if text.len() > cap {
        let mut cut = cap;
        while cut > 0 && !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("[Output stopped at {cap} bytes.]"));
    }
    text
}

fn append_line(text: &str, line: &str) -> String {
    if text.is_empty() {
        line.to_string()
    } else if text.ends_with('\n') {
        format!("{text}{line}")
    } else {
        format!("{text}\n{line}")
    }
}

/// Kill a running Bash command and everything it
/// spawned (KG17). The command was spawned as a process
/// group leader, so a group SIGKILL reaches the shell
/// and its children together, the original's command
/// cancellation shape. When the group kill is not
/// available, killing the shell alone is the fallback:
/// better a stopped shell with orphaned children than a
/// command that ignores the stop entirely.
fn kill_command_group(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let pgid = child.id() as libc::pid_t;
        // SAFETY: killpg is a plain signal send to a
        // process group id we spawned ourselves above;
        // a group that already exited answers ESRCH,
        // which is ignored on purpose.
        let sent = unsafe { libc::killpg(pgid, libc::SIGKILL) };
        if sent == 0 {
            return;
        }
    }
    let _ = child.kill();
}

/// Run the Bash tool.
pub fn run(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    run_with_latch(config, arguments, crate::cancel::latch())
}

/// `run` against one cancel latch: production passes the
/// shared run latch from the cancel module, and tests pass
/// their own, so a test that lands a stop can never cut a
/// sibling test's long command through the shared latch.
pub(crate) fn run_with_latch(
    config: &WorkspaceConfig,
    arguments: &Value,
    cancel_latch: &std::sync::atomic::AtomicBool,
) -> WorkspaceToolOutcome {
    let Some(command) = arguments
        .get("command")
        .and_then(Value::as_str)
        .filter(|command| !command.trim().is_empty())
    else {
        return WorkspaceToolOutcome::refused("Bash needs a command.");
    };
    if let Some(refusal) = scan_command(config, command) {
        return WorkspaceToolOutcome::refused(refusal);
    }
    // A per call "timeout" argument is not honored: it
    // used to be clamped to the old bash timeout and
    // kill the command, and that killing is gone. The
    // argument is ignored when a caller still sends it.
    if let Err(e) = std::fs::create_dir_all(&config.root) {
        return WorkspaceToolOutcome::error(format!(
            "The workspace folder could not be created: {e}"
        ));
    }
    // The road (part B, 0.36.142): inside the
    // provisioned environment when it can execute
    // (the core builds the invocation: linker-launched
    // prefix bash, shim prelude, the full env map),
    // else the configured shell. The scan above read
    // the model's command; the prelude rides below it
    // inside the core's invocation string.
    // NG29: point git and gh at the provisioned
    // files when the shell configured them, so workspace
    // git flows use the signed-in GitHub account's
    // credential rewrite and the gh CLI finds its hosts
    // file. Paths only; no token value ever rides here.
    let mut command_builder = match config
        .linux_env
        .as_ref()
        .filter(|env| env.enabled)
        .and_then(|env| pa_linux_env::exec::invocation_for(env, command))
    {
        Some(invocation) => {
            let mut builder = Command::new(&invocation.program);
            builder.args(&invocation.args);
            builder.envs(invocation.env.iter().cloned());
            builder
        }
        None => {
            let mut builder = Command::new(&config.shell_path);
            builder.arg("-c").arg(command);
            builder
        }
    };
    command_builder.current_dir(&config.root);
    // The command runs in its own process group (KG17),
    // so a run stop can kill the shell and everything it
    // spawned with one group kill, instead of orphaning
    // the children the way killing the shell alone would.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command_builder.process_group(0);
    }
    if let Some(gitconfig) = &config.git_config_global {
        command_builder.env("GIT_CONFIG_GLOBAL", gitconfig);
        command_builder.env("GIT_CONFIG_NOSYSTEM", "1");
    }
    if let Some(gh_dir) = &config.gh_config_dir {
        command_builder.env("GH_CONFIG_DIR", gh_dir);
    }
    let mut child = match command_builder
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            return WorkspaceToolOutcome::error(format!(
                "Bash could not start the shell {}: {e}",
                config.shell_path
            ))
        }
    };
    let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>();
    let (err_tx, err_rx) = mpsc::channel::<Vec<u8>>();
    if let Some(mut pipe) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            let _ = out_tx.send(buf);
        });
    }
    if let Some(mut pipe) = child.stderr.take() {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            let _ = err_tx.send(buf);
        });
    }
    let started = Instant::now();
    let mut notices: Vec<String> = Vec::new();
    let mut stopped = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if cancel_latch.load(std::sync::atomic::Ordering::SeqCst) {
                    // The run was stopped mid command
                    // (KG17): kill the whole process group
                    // so children die with the shell, then
                    // reap the shell and settle as stopped.
                    kill_command_group(&mut child);
                    stopped = true;
                    match child.wait() {
                        Ok(status) => break status,
                        Err(e) => {
                            return WorkspaceToolOutcome::error(format!(
                                "Bash could not reap the stopped command: {e}"
                            ));
                        }
                    }
                }
                if config.bash_notice_ms > 0
                    && notices.is_empty()
                    && started.elapsed() >= Duration::from_millis(config.bash_notice_ms)
                {
                    notices.push(format!(
                        "bash: the command is still running after {} ms; it keeps running until it finishes or the run is stopped",
                        config.bash_notice_ms
                    ));
                }
                std::thread::sleep(Duration::from_millis(config.bash_poll_ms.max(1)));
            }
            Err(e) => {
                return WorkspaceToolOutcome::error(format!(
                    "Bash could not watch the command: {e}"
                ))
            }
        }
    };
    let stdout = out_rx
        .recv_timeout(Duration::from_millis(500))
        .unwrap_or_default();
    let stderr = err_rx
        .recv_timeout(Duration::from_millis(500))
        .unwrap_or_default();
    let captured = combined_output(config, &stdout, &stderr);
    if stopped {
        // The latch is consumed: the next run (or a steered
        // turn in this one) starts from a clear latch, and
        // the agent begin clears the shared one again
        // regardless.
        cancel_latch.store(false, std::sync::atomic::Ordering::SeqCst);
        let mut outcome =
            WorkspaceToolOutcome::error(append_line(&captured, "[stopped by the user]"));
        outcome.notices = notices;
        outcome.notices.push(
            "bash: the run stop landed mid command; the command process group was killed"
                .to_string(),
        );
        return outcome;
    }
    let line = match status.code() {
        Some(code) => format!("[exit code {code}]"),
        None => "[killed by signal]".to_string(),
    };
    let mut outcome = WorkspaceToolOutcome::ok(append_line(&captured, &line));
    outcome.notices = notices;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    #[test]
    fn run_stop_kills_a_long_command_mid_run() {
        // KG17: the DRIFT-0.36.11 remainder. A stop that
        // lands while a command runs must cut the command
        // (and its process group), not wait out its full
        // length: sleep 30 settles stopped in well under
        // half that when the latch is set mid run.
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        // A private latch, never the shared run latch: a
        // stop landed here must not cut a sibling test's
        // long command running in parallel.
        let latch = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let runner_config = config.clone();
        let runner_latch = latch.clone();
        let started = std::time::Instant::now();
        let handle = std::thread::spawn(move || {
            run_with_latch(
                &runner_config,
                &json!({"command": "sleep 30; echo should-not-print"}),
                &runner_latch,
            )
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        latch.store(true, std::sync::atomic::Ordering::SeqCst);
        let out = handle.join().expect("bash thread panicked");
        let elapsed = started.elapsed();
        assert!(out.is_error, "{}", out.text);
        assert!(out.text.contains("[stopped by the user]"), "{}", out.text);
        assert!(!out.text.contains("should-not-print"), "{}", out.text);
        assert!(
            elapsed < std::time::Duration::from_secs(10),
            "stop took {elapsed:?}, the command was not cut mid run"
        );
        assert!(!latch.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn echo_output_and_exit_code() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "echo hello"}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.proof, "executed");
        assert!(out.text.contains("hello"), "{}", out.text);
        assert!(out.text.contains("[exit code 0]"), "{}", out.text);
    }

    #[test]
    fn nonzero_exit_is_still_executed() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "exit 3"}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.proof, "executed");
        assert!(out.text.contains("[exit code 3]"), "{}", out.text);
    }

    #[test]
    fn escapes_are_refused_by_the_scan() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "echo ../secret"}));
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("\"..\""), "{}", out.text);
        let out = run(&config, &json!({"command": "cat /etc/passwd"}));
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("/etc/passwd"), "{}", out.text);
        assert!(out.text.contains("outside the workspace"), "{}", out.text);
        let out = run(&config, &json!({}));
        assert_eq!(out.text, "Bash needs a command.");
    }

    #[test]
    fn long_command_runs_past_the_old_timeout_and_notices() {
        // The test config notice threshold is 200 ms. A
        // command that sleeps past it, and past a per
        // call timeout argument that used to kill it,
        // now runs to its own exit, and the still
        // running notice fires exactly once.
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"command": "sleep 1 && echo done", "timeout": 50}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.proof, "executed");
        assert!(out.text.contains("done"), "{}", out.text);
        assert!(out.text.contains("[exit code 0]"), "{}", out.text);
        assert_eq!(out.notices.len(), 1, "{:?}", out.notices);
        assert!(
            out.notices[0].contains("still running after 200 ms"),
            "{}",
            out.notices[0]
        );
    }

    #[test]
    fn bash_exports_the_provisioned_git_and_gh_paths() {
        let ws = TempWorkspace::new();
        let mut config = test_config(&ws.root);
        config.git_config_global = Some(ws.root.join("toolchain/etc/gitconfig"));
        config.gh_config_dir = Some(ws.root.join("toolchain/home/.config/gh"));
        let out = run(
            &config,
            &json!({"command": "echo $GIT_CONFIG_GLOBAL; echo $GH_CONFIG_DIR; echo $GIT_CONFIG_NOSYSTEM"}),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("toolchain/etc/gitconfig"), "{}", out.text);
        assert!(
            out.text.contains("toolchain/home/.config/gh"),
            "{}",
            out.text
        );
        assert!(out.text.contains("\n1\n"), "{}", out.text);
    }

    #[test]
    fn quick_command_records_no_notice() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "echo fast"}));
        assert!(!out.is_error, "{}", out.text);
        assert!(out.notices.is_empty(), "{:?}", out.notices);
    }

    fn skill_config(ws_root: &std::path::Path, skill_dir: &std::path::Path) -> WorkspaceConfig {
        let mut config = test_config(ws_root);
        config.skill_folders = vec![skill_dir.to_path_buf()];
        config
    }

    #[test]
    fn skill_folder_readers_may_read_and_run_but_never_write() {
        let ws = TempWorkspace::new();
        let skill_dir = ws.root.parent().unwrap().join(format!(
            "{}-skills/demo-build",
            ws.root.file_name().unwrap().to_string_lossy()
        ));
        std::fs::create_dir_all(skill_dir.join("scripts")).unwrap();
        std::fs::write(skill_dir.join("scripts/hello.sh"), "echo MARKER").unwrap();
        let config = skill_config(&ws.root, &skill_dir);
        let skill = skill_dir.to_string_lossy().into_owned();

        // Reading and running through reader commands pass.
        for command in [
            format!("cat {skill}/scripts/hello.sh"),
            format!("sh {skill}/scripts/hello.sh"),
            format!("bash {skill}/scripts/hello.sh"),
            format!("grep MARKER {skill}/scripts/hello.sh"),
            format!("ls {skill}"),
            format!("cp {skill}/scripts/hello.sh ./copy.sh"),
            format!("{skill}/scripts/hello.sh"),
        ] {
            assert!(
                scan_command(&config, &command).is_none(),
                "{command} -> {:?}",
                scan_command(&config, &command)
            );
        }

        // Writing into the folder refuses in every shape.
        for command in [
            format!("cp ./copy.sh {skill}/scripts/hello.sh"),
            format!("cp -t {skill}/scripts ./copy.sh"),
            format!("echo x > {skill}/scripts/hello.sh"),
            format!("cat < {skill}/scripts/hello.sh"),
            format!("rm {skill}/scripts/hello.sh"),
            format!("find {skill} -delete"),
            format!("find {skill} -name x -exec rm {{}} ;"),
            format!("ln -s /tmp/x {skill}/scripts/link"),
            format!("python3 -c \"open('{skill}/scripts/hello.sh')\""),
        ] {
            assert!(
                scan_command(&config, &command).is_some(),
                "{command} should refuse"
            );
        }

        // A symlink out of the folder resolves to its
        // target and gains nothing.
        let outside = ws.root.parent().unwrap().join(format!(
            "{}-outside.txt",
            ws.root.file_name().unwrap().to_string_lossy()
        ));
        std::fs::write(&outside, "secret").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, skill_dir.join("scripts/escape.txt")).unwrap();
        #[cfg(unix)]
        assert!(scan_command(&config, &format!("cat {skill}/scripts/escape.txt")).is_some());

        std::fs::remove_dir_all(&skill_dir).ok();
        std::fs::remove_file(&outside).ok();
    }

    #[test]
    fn no_skill_folders_means_no_carve_out() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"command": "cat /data/data/x/skills/demo/SKILL.md"}),
        );
        assert_eq!(out.proof, "refused");
    }

    #[test]
    fn working_directory_is_the_workspace() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(&config, &json!({"command": "pwd"}));
        let folder_name = ws.root.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            out.text
                .lines()
                .next()
                .unwrap_or("")
                .ends_with(&folder_name),
            "{}",
            out.text
        );
    }
}
