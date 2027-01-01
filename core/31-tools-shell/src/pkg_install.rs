//! pkg_install: install one or more packages into
//! the Linux environment.
//!
//! Since part B (0.36.142) the tool runs the real
//! backend behind this family's seam: when the shell
//! wired an environment config in, the install goes
//! to the environment core's own routine (resolve the
//! dependency closure, download, verify each .deb
//! against the index, extract), and its progress
//! values flow to the config's progress sink as they
//! change, the study's tool-context callback, so the
//! run surface can show the phase, the current
//! package, the completed list, and the byte counts
//! while the install runs. The order of checks is
//! the original's: the environment must be ready
//! first (its core packages' files on disk, else the
//! plain not-ready answer), then the names, then the
//! install, then the proof: every requested package
//! in the marker and none of them broken after the
//! reinstall.
//!
//! With no environment configured the tool keeps the
//! template road: an install command the shell fills
//! per call, and with no backend at all the
//! environment-not-ready sentence.
//!
//! The PackageInstall approval ask class that guards
//! this tool in the original landed in part C
//! (0.36.143): the loop stamps the non-waivable
//! PackageInstall marker on every pkg_install call,
//! so the install asks at every rung, Full access
//! included, and the ask card is fed by the install
//! closure through this family's preview
//! (`pkg_preview`, behind the loop's ask-detail
//! hook). This module only runs once the answer is
//! yes.

use serde_json::Value;

use crate::config::ShellToolsConfig;
use crate::pkg;
use crate::runner::CommandRunner;
use crate::tools::ShellToolOutcome;

/// The package names from the call: the packages array,
/// or the single package string the original also read.
pub fn package_names(arguments: &Value) -> Vec<String> {
    if let Some(rows) = arguments.get("packages").and_then(Value::as_array) {
        return rows
            .iter()
            .filter_map(|row| row.as_str().map(|name| name.trim().to_owned()))
            .filter(|name| !name.is_empty())
            .collect();
    }
    arguments
        .get("package")
        .and_then(Value::as_str)
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .into_iter()
        .collect()
}

/// Run pkg_install.
pub fn run(
    config: &ShellToolsConfig,
    runner: &dyn CommandRunner,
    arguments: &Value,
) -> ShellToolOutcome {
    let packages = package_names(arguments);
    if let Some(manager) = pkg::linux_env_manager(config) {
        return run_backend(config, &manager, &packages);
    }
    if config.pkg_install_command.is_empty() {
        return pkg::backend_missing();
    }
    if packages.is_empty() {
        return ShellToolOutcome::error("Missing package name(s) to install.");
    }
    if let Some(bad) = packages.iter().find(|name| !pkg::valid_package_name(name)) {
        return ShellToolOutcome::refused(format!("Invalid package name: {bad}"));
    }
    let command = pkg::fill_packages(&config.pkg_install_command, &packages);
    let outcome = pkg::run_template(config, runner, &command, "Package installation failed");
    if outcome.is_error {
        if outcome.text.starts_with("exit code") || outcome.text.contains("exit code:") {
            return ShellToolOutcome::error(format!(
                "Package installation failed: {}",
                outcome.text
            ));
        }
        return outcome;
    }
    ShellToolOutcome::ok(format!("Successfully installed: {}.", packages.join(", ")))
}

/// The real backend road: readiness, names, the
/// core's install with the progress sink wired, and
/// the after-proof, in the original's order.
fn run_backend(
    config: &ShellToolsConfig,
    manager: &pa_linux_env::LinuxEnvManager,
    packages: &[String],
) -> ShellToolOutcome {
    // Readiness first: until the core packages'
    // files are on disk the tool answers with the
    // plain not-ready sentence, which raises the
    // EnvironmentRequest through the shell, exactly
    // as the original's tool does.
    if !manager.status().missing_core.is_empty() {
        return pkg::backend_missing();
    }
    if packages.is_empty() {
        return ShellToolOutcome::error("Missing package name(s) to install.");
    }
    if let Some(bad) = packages.iter().find(|name| !pkg::valid_package_name(name)) {
        return ShellToolOutcome::refused(format!("Invalid package name: {bad}"));
    }
    let prefix = manager.prefix();
    let previously = pa_linux_env::store::read_marker(&prefix);
    let sink = config.pkg_progress.clone();
    let progress = move |status: &pa_linux_env::InstallStatus| {
        if let Some(sink) = &sink {
            sink.emit(status);
        }
    };
    if let Err(error) = manager.install(packages, &progress) {
        let message = format!("Package installation failed: {error}");
        let mut outcome = ShellToolOutcome::error(message.clone());
        outcome
            .notices
            .push(pa_linux_env::diag::install_failed_line(&message));
        return outcome;
    }
    // The after-proof: a package counts as installed
    // only when the marker carries it and its files
    // are on disk. A requested name the reinstall
    // left broken is a failure with the next step
    // named, the original's sentence.
    let installed = pa_linux_env::store::read_marker(&prefix);
    let broken = pa_linux_env::status::broken_packages(&prefix, true);
    let broken_requested: Vec<&String> = packages
        .iter()
        .filter(|name| broken.contains(*name))
        .collect();
    if !broken_requested.is_empty() {
        let names = broken_requested
            .iter()
            .map(|n| n.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let verb = if broken_requested.len() == 1 {
            "is"
        } else {
            "are"
        };
        return ShellToolOutcome::error(format!(
            "Package installation failed: {names} {verb} marked installed, but files are \
             still missing after the reinstall. Check the Linux environment in Settings, \
             or report this."
        ));
    }
    let missing: Vec<&String> = packages
        .iter()
        .filter(|name| !installed.contains(*name))
        .collect();
    if !missing.is_empty() {
        let names = missing
            .iter()
            .map(|n| n.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return ShellToolOutcome::error(format!(
            "Package installation failed: {names} did not finish installing."
        ));
    }
    let newly: Vec<&str> = packages
        .iter()
        .filter(|name| !previously.contains(*name))
        .map(|n| n.as_str())
        .collect();
    let reused: Vec<&str> = packages
        .iter()
        .filter(|name| previously.contains(*name))
        .map(|n| n.as_str())
        .collect();
    let mut parts: Vec<String> = Vec::new();
    if !newly.is_empty() {
        parts.push(format!("Successfully installed: {}.", newly.join(", ")));
    }
    if !reused.is_empty() {
        parts.push(format!(
            "Already installed, files checked on disk: {}.",
            reused.join(", ")
        ));
    }
    let mut outcome = ShellToolOutcome::ok(parts.join(" "));
    outcome
        .notices
        .push(pa_linux_env::diag::install_finished_line(
            newly.len(),
            reused.len(),
        ));
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{canned, test_config, FakeRunner, TempRoot};
    use serde_json::json;

    #[test]
    fn no_backend_answers_not_ready() {
        let temp = TempRoot::new();
        let config = test_config(&temp.root);
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"packages": ["jq"]}));
        assert!(out.is_error);
        assert_eq!(out.text, pkg::ENV_NOT_READY);
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn backend_install_reports_the_names() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.pkg_install_command = "pkg install -y {packages}".to_owned();
        let runner = FakeRunner::new(vec![canned(0, "done", "")]);
        let out = run(&config, &runner, &json!({"packages": ["jq", "ripgrep"]}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.text, "Successfully installed: jq, ripgrep.");
        assert_eq!(runner.calls()[0], "pkg install -y 'jq' 'ripgrep'");
    }

    #[test]
    fn invalid_names_refuse_before_running() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.pkg_install_command = "pkg install -y {packages}".to_owned();
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({"packages": ["jq; rm"]}));
        assert_eq!(out.proof, "refused");
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn backend_not_ready_until_the_core_is_on_disk() {
        let temp = TempRoot::new();
        let mut config = test_config(&temp.root);
        config.linux_env = Some(pa_linux_env::LinuxEnvConfig {
            files_root: temp.root.join("files"),
            ..pa_linux_env::LinuxEnvConfig::default()
        });
        let runner = FakeRunner::new(vec![]);
        let out = run(&config, &runner, &json!({ "packages": ["jq"] }));
        assert!(out.is_error);
        assert_eq!(out.text, pkg::ENV_NOT_READY);
        assert!(runner.calls().is_empty());
    }

    #[test]
    fn backend_installs_through_the_core_and_reports_progress() {
        // A fake Termux repository on a loopback
        // server: the five core packages plus jq,
        // each a tiny real .deb. The tool must drive
        // the core's own routine and carry its
        // progress values to the sink.
        let temp = TempRoot::new();
        let port = fake_repo::serve();
        let mut config = test_config(&temp.root);
        let mut env = pa_linux_env::LinuxEnvConfig {
            files_root: temp.root.join("files"),
            ..pa_linux_env::LinuxEnvConfig::default()
        };
        env.official_hosts = vec![format!("http://127.0.0.1:{port}/termux-main")];
        env.mirror_hosts = vec![format!("http://127.0.0.1:{port}")];
        config.linux_env = Some(env);
        let seen: std::sync::Arc<std::sync::Mutex<Vec<String>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen_in = seen.clone();
        config.pkg_progress = Some(crate::progress::PkgProgressSink::new(
            move |status: &pa_linux_env::InstallStatus| {
                seen_in.lock().unwrap().push(format!("{:?}", status.phase));
            },
        ));
        // Provision the core set through the manager
        // (the doors' job in the app), then install
        // through the tool.
        let manager = pkg::linux_env_manager(&config).expect("manager");
        manager
            .install(
                &[
                    "bash".to_owned(),
                    "busybox".to_owned(),
                    "ca-certificates".to_owned(),
                    "termux-exec".to_owned(),
                    "git".to_owned(),
                ],
                &|_| {},
            )
            .expect("core install");
        let runner = FakeRunner::new(vec![]);
        let out = run(
            &config,
            &runner,
            &json!({ "packages": ["jq"], "reason": "needed for the job" }),
        );
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.text, "Successfully installed: jq.");
        assert!(runner.calls().is_empty());
        let phases = seen.lock().unwrap();
        assert!(phases.iter().any(|p| p == "Downloading"), "{phases:?}");
        assert!(phases.iter().any(|p| p == "Configuring"), "{phases:?}");
        drop(phases);
        // A second install of the same package reads
        // as already installed, files checked on disk.
        let out = run(&config, &runner, &json!({ "packages": ["jq"] }));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.text, "Already installed, files checked on disk: jq.");
    }

    /// A tiny loopback Termux repository: an index
    /// and six one-file .debs, built once per call.
    mod fake_repo {
        use sha2::{Digest, Sha256};
        use std::io::{Read, Write};

        /// One package in the fake repo.
        struct FakePkg {
            name: &'static str,
            file: &'static str,
            deb: Vec<u8>,
        }

        fn sha256_hex(bytes: &[u8]) -> String {
            let mut hasher = Sha256::new();
            hasher.update(bytes);
            hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        }

        fn tar_gz(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
            let mut out = Vec::new();
            {
                let encoder = flate2::write::GzEncoder::new(&mut out, flate2::Compression::fast());
                let mut tar = tar::Builder::new(encoder);
                for (path, bytes, exec) in entries {
                    let mut header = tar::Header::new_gnu();
                    header.set_size(bytes.len() as u64);
                    header.set_mode(if *exec { 0o755 } else { 0o644 });
                    header.set_cksum();
                    tar.append_data(&mut header, path, *bytes).unwrap();
                }
                tar.into_inner().unwrap().finish().unwrap();
            }
            out
        }

        fn build_deb(name: &str, file: &str) -> Vec<u8> {
            let control = format!("Package: {name}\nVersion: 1.0\nArchitecture: arm64\n");
            let control_tar = tar_gz(&[("./control", control.as_bytes(), false)]);
            let payload: &[u8] = if name == "ca-certificates" {
                b"fake cert bundle"
            } else {
                b"\x7fELFfake"
            };
            let data_tar = tar_gz(&[(file, payload, true)]);
            let mut deb = Vec::new();
            deb.extend_from_slice(b"!<arch>\n");
            for (member, bytes) in [
                ("debian-binary", b"2.0\n".as_slice()),
                ("control.tar.gz", control_tar.as_slice()),
                ("data.tar.gz", data_tar.as_slice()),
            ] {
                let header = format!(
                    "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
                    format!("{member}/"),
                    0,
                    0,
                    0,
                    "100644",
                    bytes.len()
                );
                deb.extend_from_slice(header.as_bytes());
                deb.extend_from_slice(bytes);
                if bytes.len() % 2 == 1 {
                    deb.push(b'\n');
                }
            }
            deb
        }

        fn packages() -> Vec<FakePkg> {
            [
                ("bash", "./bin/bash"),
                ("busybox", "./bin/busybox"),
                ("ca-certificates", "./etc/tls/cert.pem"),
                ("termux-exec", "./lib/libtermux-exec-ld-preload.so"),
                ("git", "./bin/git"),
                ("jq", "./bin/jq"),
            ]
            .iter()
            .map(|(name, file)| FakePkg {
                name,
                file,
                deb: build_deb(name, file),
            })
            .collect()
        }

        fn index(pkgs: &[FakePkg]) -> String {
            let mut out = String::new();
            for pkg in pkgs {
                out.push_str(&format!(
                    "Package: {}\nVersion: 1.0\nArchitecture: arm64\n\
                     Filename: pool/main/x/{}/{}_1.0_arm64.deb\nSize: {}\nSHA256: {}\n\n",
                    pkg.name,
                    pkg.name,
                    pkg.name,
                    pkg.deb.len(),
                    sha256_hex(&pkg.deb)
                ));
            }
            out
        }

        /// Start the server on an ephemeral port and
        /// return the port. The thread serves until
        /// the test process exits.
        pub fn serve() -> u16 {
            let pkgs = packages();
            let index = index(&pkgs);
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else { continue };
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let head_end = loop {
                        match stream.read(&mut chunk) {
                            Ok(0) => break None,
                            Ok(n) => {
                                buf.extend_from_slice(&chunk[..n]);
                                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                    break Some(pos);
                                }
                            }
                            Err(_) => break None,
                        }
                    };
                    let Some(_) = head_end else { continue };
                    let request = String::from_utf8_lossy(&buf).into_owned();
                    let mut parts = request.split_whitespace();
                    let method = parts.next().unwrap_or("");
                    let path = parts.next().unwrap_or("");
                    let (status, body): (&str, Vec<u8>) = if method == "HEAD" {
                        ("200 OK", Vec::new())
                    } else if path.contains("Packages") {
                        ("200 OK", index.clone().into_bytes())
                    } else if path.ends_with(".deb") {
                        match pkgs.iter().find(|p| path.contains(&format!("/{}", p.name))) {
                            Some(pkg) => ("200 OK", pkg.deb.clone()),
                            None => ("404 Not Found", Vec::new()),
                        }
                    } else {
                        ("404 Not Found", Vec::new())
                    };
                    let response = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(response.as_bytes());
                    let _ = stream.write_all(&body);
                }
            });
            port
        }
    }
}
