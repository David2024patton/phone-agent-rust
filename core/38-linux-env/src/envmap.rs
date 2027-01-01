//! The process environment maps: the port of the
//! original's processEnv, minus the pieces that
//! belong to other features (the Android build
//! toolchain's Java home is a different feature).
//!
//! Everything here is rooted at a prefix: PATH, the
//! library path, HOME, TMPDIR, the termux-exec
//! preload when its library exists, the git
//! re-rooting (exec path, templates, the generated
//! global config, and the system config / attributes
//! decisions), the TLS bundle variables, and (since
//! part B) BASH_ENV naming the linker shim file when
//! it exists. Two maps are built: process_env for the
//! app-uid tier over the files prefix, and
//! tmp_process_env for the shell tier over the
//! deployed copy under /data/local/tmp.
//!
//! The gitconfig under the prefix is shared with the
//! NG29 GitHub provisioning since part B reconciled
//! the two prefixes into this one: the provisioning
//! owns the file's body (its token rewrite rides in
//! it), and ensure_gitconfig here only seeds the
//! plain body when the file is missing or empty, so
//! the environment never clobbers a provisioned
//! rewrite. The provisioning pass runs at every app
//! start and on every sign-in change, so drift in
//! the file is healed by its owner.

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

/// Ensure the prefix's etc/gitconfig exists, seeding
/// this build's plain body when the file is missing
/// or empty, and return its path. An existing body
/// is left exactly as it stands: since the NG29
/// prefix reconciliation the GitHub provisioning
/// owns this file (its body is this same plain body
/// plus the credential rewrite when a token is
/// provisioned), and a rewrite here would strip that
/// rewrite on every command the road runs.
pub fn ensure_gitconfig(config: &LinuxEnvConfig) -> PathBuf {
    let path = config.prefix().join("etc/gitconfig");
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    if current.trim().is_empty() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(
            &path,
            gitconfig_body(&config.git_user_name, &config.git_user_email),
        );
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
    // bash sources this for script execution (bash -c
    // loads the shims explicitly through the prelude;
    // this covers the script-file road): the shim
    // file's path, when the file exists.
    let shim = crate::shims::shim_file(config);
    if shim.is_file() {
        push(&mut out, "BASH_ENV", shim.to_string_lossy().into_owned());
    }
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

/// The environment for the shell tier's processes,
/// rooted at the deployed copy under /data/local/tmp
/// instead of the files prefix. The port of the
/// original's tmpProcessEnv, with its derivation
/// rule kept: the deployed copy is staged from the
/// app prefix, and the app uid cannot stat inside
/// the deployed tree (it is shell-owned), so every
/// "does the deployed copy carry X" fact is derived
/// from the app prefix, never probed live. Naming a
/// preload or a bundle the copy does not carry would
/// break every binary on the tier, so the preload
/// entry appears only when the app prefix carries
/// the library, and the TLS variables name the
/// deployed bundle path the deploy installs.
pub fn tmp_process_env(config: &LinuxEnvConfig) -> Vec<(String, String)> {
    let prefix = config.prefix();
    let deployed = config.deployed_prefix();
    let mut out: Vec<(String, String)> = Vec::new();
    push(
        &mut out,
        "PATH",
        format!("{deployed}/bin:{deployed}/bin/applets:/system/bin:/system/xbin:/vendor/bin"),
    );
    push(&mut out, "LD_LIBRARY_PATH", format!("{deployed}/lib"));
    push(&mut out, "HOME", format!("{deployed}/home"));
    push(&mut out, "TMPDIR", format!("{deployed}/tmp"));
    push(&mut out, "PREFIX", deployed.clone());
    push(
        &mut out,
        "npm_config_cache",
        format!(
            "{}/{}/package-cache/npm",
            config.tmp_root.trim_end_matches('/'),
            config.package_name
        ),
    );
    push(
        &mut out,
        "PIP_CACHE_DIR",
        format!(
            "{}/{}/package-cache/pip",
            config.tmp_root.trim_end_matches('/'),
            config.package_name
        ),
    );
    if prefix.join("lib/libtermux-exec-ld-preload.so").exists() {
        push(
            &mut out,
            "LD_PRELOAD",
            format!("{deployed}/lib/libtermux-exec-ld-preload.so"),
        );
    }
    push(&mut out, "TERMUX__PREFIX", deployed.clone());
    push(&mut out, "TERM", "xterm-256color".to_owned());
    push(&mut out, "LANG", "C.UTF-8".to_owned());
    let templates = prefix.join("share/git-core/templates");
    push(
        &mut out,
        "GIT_TEMPLATE_DIR",
        if templates.is_dir() {
            format!("{deployed}/share/git-core/templates")
        } else {
            String::new()
        },
    );
    push(
        &mut out,
        "GIT_EXEC_PATH",
        format!("{deployed}/libexec/git-core"),
    );
    push(
        &mut out,
        "GIT_CONFIG_GLOBAL",
        format!("{deployed}/etc/gitconfig"),
    );
    out.extend(git_system_config_env());
    out.extend(git_system_attributes_env());
    // The deployed copy carries its own CA bundle
    // (the deploy installs the tree, bundle included),
    // so the TLS variables name the deployed path
    // outright: the tls_env_vars fallback shape (the
    // system anchors directory) would break TLS on
    // this tier, the original's bug 1.
    for name in [
        "SSL_CERT_FILE",
        "CURL_CA_BUNDLE",
        "REQUESTS_CA_BUNDLE",
        "GIT_SSL_CAINFO",
        "NODE_EXTRA_CA_CERTS",
    ] {
        push(&mut out, name, format!("{deployed}/etc/tls/cacert.pem"));
    }
    if prefix.join("etc/tls/openssl.cnf").is_file() {
        push(
            &mut out,
            "OPENSSL_CONF",
            format!("{deployed}/etc/tls/openssl.cnf"),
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
    fn a_provisioned_gitconfig_is_never_clobbered() {
        // The NG29 reconciliation: the provisioning's
        // body (plain body plus the credential rewrite)
        // must survive process_env, which runs on every
        // command the road executes.
        let config = temp_config("provisioned");
        let prefix = config.prefix();
        std::fs::create_dir_all(prefix.join("etc")).unwrap();
        let provisioned = format!(
            "{}{}",
            gitconfig_body(&config.git_user_name, &config.git_user_email),
            "[url \"https://x-access-token:tok@github.com/\"]\n\tinsteadOf = https://github.com/\n"
        );
        std::fs::write(prefix.join("etc/gitconfig"), &provisioned).unwrap();
        let _ = process_env(&config);
        let after = std::fs::read_to_string(prefix.join("etc/gitconfig")).unwrap();
        assert_eq!(after, provisioned);
        std::fs::remove_dir_all(&config.files_root).ok();
    }

    #[test]
    fn tmp_map_roots_at_the_deployed_prefix_and_derives_from_the_app_one() {
        let config = temp_config("tmpmap");
        let prefix = config.prefix();
        std::fs::create_dir_all(prefix.join("lib")).unwrap();
        // No preload library in the app prefix: the
        // deployed map must not name one either (a
        // missing LD_PRELOAD target breaks every
        // binary on the tier).
        let env = tmp_process_env(&config);
        let get = |name: &str| env.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
        let deployed = config.deployed_prefix();
        assert_eq!(
            get("PATH"),
            Some(format!(
                "{deployed}/bin:{deployed}/bin/applets:/system/bin:/system/xbin:/vendor/bin"
            ))
        );
        assert_eq!(get("LD_PRELOAD"), None);
        assert_eq!(
            get("SSL_CERT_FILE"),
            Some(format!("{deployed}/etc/tls/cacert.pem"))
        );
        assert_eq!(
            get("GIT_CONFIG_GLOBAL"),
            Some(format!("{deployed}/etc/gitconfig"))
        );
        // With the library present in the app prefix,
        // the deployed copy (staged from this tree)
        // carries it too, and the map names it.
        std::fs::write(prefix.join("lib/libtermux-exec-ld-preload.so"), b"so").unwrap();
        let env = tmp_process_env(&config);
        let get = |name: &str| env.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
        assert_eq!(
            get("LD_PRELOAD"),
            Some(format!("{deployed}/lib/libtermux-exec-ld-preload.so"))
        );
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
