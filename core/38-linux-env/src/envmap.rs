//! The process environment map: the port of the
//! original's processEnv, minus the pieces that
//! belong to other parts (the Android build
//! toolchain's Java home and the shell tier's shim
//! file are part B's; the GitHub token rewrite in
//! the gitconfig is the GitHub provisioning's own
//! concern, and its files live under its own prefix
//! until part B reconciles the two).
//!
//! Everything here is rooted at the files prefix:
//! PATH, the library path, HOME, TMPDIR, the
//! termux-exec preload when its library exists, the
//! git re-rooting (exec path, templates, the
//! generated global config, and the system config /
//! attributes decisions), and the TLS bundle
//! variables. Part B's execution road consumes this
//! map; part A builds and tests it.

use std::path::{Path, PathBuf};

use crate::config::LinuxEnvConfig;

/// The global gitconfig body this build writes into
/// the prefix: every repository marked safe (plain
/// shell git inside a checkout owned by another uid
/// otherwise stops with "detected dubious ownership"),
/// a commit identity so fresh clones can commit, and
/// main as the default branch. The same shape the
/// GitHub provisioning writes, without its token
/// rewrite.
pub fn gitconfig_body(name: &str, email: &str) -> String {
    format!("[safe]\n\tdirectory = *\n[user]\n\tname = {name}\n\temail = {email}\n[init]\n\tdefaultBranch = main\n")
}

/// Ensure the prefix's etc/gitconfig holds this
/// build's body, rewriting it when it drifted, and
/// return its path. The port of the original's
/// gitGlobalConfig.
pub fn ensure_gitconfig(config: &LinuxEnvConfig) -> PathBuf {
    let path = config.prefix().join("etc/gitconfig");
    let desired = gitconfig_body(&config.git_user_name, &config.git_user_email);
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    if current != desired {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, desired);
    }
    path
}

/// True when a path names a readable regular file:
/// the probe the git system-config decisions run on.
fn readable_file(path: &Path) -> bool {
    path.is_file() && std::fs::File::open(path).is_ok()
}

/// git's system config decision: the Termux-built
/// git resolves its system config into the old
/// Termux prefix, where another app's private file
/// reads as permission denied and git exits before
/// running. A readable candidate is named
/// explicitly; anything else switches the system
/// scope off. The port of gitSystemConfigEnvOf.
pub fn git_system_config_env() -> Vec<(String, String)> {
    let termux = Path::new("/data/data/com.termux/files/usr/etc/gitconfig");
    let system = Path::new("/etc/gitconfig");
    let candidate = if termux.is_file() { termux } else { system };
    if readable_file(candidate) {
        vec![
            ("GIT_CONFIG_NOSYSTEM".to_owned(), "0".to_owned()),
            (
                "GIT_CONFIG_SYSTEM".to_owned(),
                candidate.to_string_lossy().into_owned(),
            ),
        ]
    } else {
        vec![("GIT_CONFIG_NOSYSTEM".to_owned(), "1".to_owned())]
    }
}

/// git's system attributes decision, the twin of the
/// config one: an unreadable system gitattributes
/// costs warning lines on every git call, so it is
/// switched off unless a readable file exists. The
/// port of gitSystemAttributesEnvOf.
pub fn git_system_attributes_env() -> Vec<(String, String)> {
    let termux = Path::new("/data/data/com.termux/files/usr/etc/gitattributes");
    let system = Path::new("/etc/gitattributes");
    let candidate = if termux.is_file() { termux } else { system };
    if readable_file(candidate) {
        Vec::new()
    } else {
        vec![("GIT_ATTR_NOSYSTEM".to_owned(), "1".to_owned())]
    }
}

/// The TLS bundle variables: every TLS consumer is
/// pointed at the installed ca-certificates bundle.
/// When the bundle file is absent but the tls folder
/// exists, the bundle path inside it is still named
/// (the original's behavior); with no tls folder at
/// all, the system anchors directory is the hint.
/// The port of tlsEnvVars plus NetTls.envVars.
pub fn tls_env_vars(prefix: &Path) -> Vec<(String, String)> {
    let bundle = prefix.join("etc/tls/cacert.pem");
    let path = if bundle.is_file() || prefix.join("etc/tls").is_dir() {
        bundle.to_string_lossy().into_owned()
    } else {
        "/system/etc/security/cacerts".to_owned()
    };
    [
        "SSL_CERT_FILE",
        "CURL_CA_BUNDLE",
        "REQUESTS_CA_BUNDLE",
        "GIT_SSL_CAINFO",
        "NODE_EXTRA_CA_CERTS",
    ]
    .iter()
    .map(|name| (name.to_string(), path.clone()))
    .collect()
}

/// Append one name/value pair to an environment map
/// being built.
fn push(out: &mut Vec<(String, String)>, name: &str, value: String) {
    out.push((name.to_owned(), value));
}

/// Build the environment for a process that runs
/// inside the environment. Ensures the gitconfig as
/// a side effect, like the original.
pub fn process_env(config: &LinuxEnvConfig) -> Vec<(String, String)> {
    let prefix = config.prefix();
    let p = prefix.to_string_lossy().into_owned();
    let mut out: Vec<(String, String)> = Vec::new();
    push(
        &mut out,
        "PATH",
        format!("{p}/bin:{p}/bin/applets:/system/bin:/system/xbin:/vendor/bin"),
    );
    push(&mut out, "LD_LIBRARY_PATH", format!("{p}/lib"));
    push(&mut out, "HOME", format!("{p}/home"));
    push(&mut out, "TMPDIR", format!("{p}/tmp"));
    push(&mut out, "PREFIX", p.clone());
    push(
        &mut out,
        "npm_config_cache",
        config
            .files_root
            .join("cache/npm")
            .to_string_lossy()
            .into_owned(),
    );
    push(
        &mut out,
        "PIP_CACHE_DIR",
        config
            .files_root
            .join("cache/pip")
            .to_string_lossy()
            .into_owned(),
    );
    let preload = prefix.join("lib/libtermux-exec-ld-preload.so");
    if preload.exists() {
        push(
            &mut out,
            "LD_PRELOAD",
            preload.to_string_lossy().into_owned(),
        );
        push(&mut out, "TERMUX__PREFIX", p.clone());
        let data_dir = config
            .files_root
            .parent()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default();
        push(&mut out, "TERMUX_APP__DATA_DIR", data_dir);
        push(
            &mut out,
            "TERMUX_APP__LEGACY_DATA_DIR",
            format!("/data/data/{}", config.package_name),
        );
    }
    push(&mut out, "TERM", "xterm-256color".to_owned());
    push(&mut out, "LANG", "C.UTF-8".to_owned());
    let templates = prefix.join("share/git-core/templates");
    push(
        &mut out,
        "GIT_TEMPLATE_DIR",
        if templates.is_dir() {
            templates.to_string_lossy().into_owned()
        } else {
            String::new()
        },
    );
    push(
        &mut out,
        "GIT_EXEC_PATH",
        prefix
            .join("libexec/git-core")
            .to_string_lossy()
            .into_owned(),
    );
    let gitconfig = ensure_gitconfig(config);
    push(
        &mut out,
        "GIT_CONFIG_GLOBAL",
        gitconfig.to_string_lossy().into_owned(),
    );
    out.extend(git_system_config_env());
    out.extend(git_system_attributes_env());
    out.extend(tls_env_vars(&prefix));
    let openssl_conf = prefix.join("etc/tls/openssl.cnf");
    if openssl_conf.is_file() {
        push(
            &mut out,
            "OPENSSL_CONF",
            openssl_conf.to_string_lossy().into_owned(),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config(tag: &str) -> LinuxEnvConfig {
        let root =
            std::env::temp_dir().join(format!("pa-linux-env-envmap-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        LinuxEnvConfig {
            files_root: root,
            ..LinuxEnvConfig::default()
        }
    }

    #[test]
    fn env_map_roots_everything_at_the_prefix() {
        let config = temp_config("roots");
        let prefix = config.prefix();
        std::fs::create_dir_all(prefix.join("lib")).unwrap();
        std::fs::create_dir_all(prefix.join("etc/tls")).unwrap();
        std::fs::write(prefix.join("lib/libtermux-exec-ld-preload.so"), b"so").unwrap();
        std::fs::write(prefix.join("etc/tls/cacert.pem"), b"pem").unwrap();
        let env = process_env(&config);
        let get = |name: &str| env.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
        let p = prefix.to_string_lossy().into_owned();
        assert_eq!(
            get("PATH"),
            Some(format!(
                "{p}/bin:{p}/bin/applets:/system/bin:/system/xbin:/vendor/bin"
            ))
        );
        assert_eq!(get("LD_LIBRARY_PATH"), Some(format!("{p}/lib")));
        assert_eq!(get("HOME"), Some(format!("{p}/home")));
        assert_eq!(get("GIT_EXEC_PATH"), Some(format!("{p}/libexec/git-core")));
        assert_eq!(get("GIT_CONFIG_GLOBAL"), Some(format!("{p}/etc/gitconfig")));
        // The system-config decision depends on the
        // host this test runs on: a readable system
        // gitconfig is named explicitly, an unreadable
        // or absent one switches the scope off.
        match get("GIT_CONFIG_NOSYSTEM").as_deref() {
            Some("1") => assert_eq!(get("GIT_CONFIG_SYSTEM"), None),
            Some("0") => {
                let system = get("GIT_CONFIG_SYSTEM").expect("system path named");
                assert!(std::path::Path::new(&system).is_file());
            }
            other => panic!("unexpected GIT_CONFIG_NOSYSTEM: {other:?}"),
        }
        match get("GIT_ATTR_NOSYSTEM").as_deref() {
            Some("1") | None => {}
            other => panic!("unexpected GIT_ATTR_NOSYSTEM: {other:?}"),
        }
        assert_eq!(
            get("SSL_CERT_FILE"),
            Some(format!("{p}/etc/tls/cacert.pem"))
        );
        assert_eq!(
            get("NODE_EXTRA_CA_CERTS"),
            Some(format!("{p}/etc/tls/cacert.pem"))
        );
        assert!(get("LD_PRELOAD").is_some());
        assert_eq!(get("GIT_TEMPLATE_DIR"), Some(String::new()));
        // The gitconfig was written with the safe
        // directory body.
        let body = std::fs::read_to_string(prefix.join("etc/gitconfig")).unwrap();
        assert!(body.contains("directory = *"));
        assert!(body.contains("defaultBranch = main"));
        std::fs::remove_dir_all(&config.files_root).ok();
    }

    #[test]
    fn no_preload_vars_without_the_termux_exec_library() {
        let config = temp_config("nopreload");
        let env = process_env(&config);
        assert!(env.iter().all(|(n, _)| n != "LD_PRELOAD"));
        std::fs::remove_dir_all(&config.files_root).ok();
    }
}
