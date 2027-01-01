//! Plain values the shell passes in for the Linux
//! environment.
//!
//! This crate is transport free and config free: it
//! never reads 01-config itself. The shell reads the
//! named settings there and hands this struct in, so
//! the defaults here mirror the 01-config defaults for
//! the same values (linux_env_official_hosts and its
//! siblings).

use std::path::PathBuf;

/// The settings the Linux environment runs under.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LinuxEnvConfig {
    /// Master switch for the whole environment: the
    /// `linux_env_enabled` setting. When off, the
    /// provisioning doors explain that the environment
    /// is turned off and no install or repair runs.
    pub enabled: bool,
    /// The app's private files folder. The environment
    /// tree lives at <files_root>/linux, the original's
    /// filesDir/linux.
    pub files_root: PathBuf,
    /// Where package downloads land while an install
    /// runs. Recreated on every use: a storage cleaner
    /// may wipe it between runs.
    pub temp_root: PathBuf,
    /// The app's package name, used only to name this
    /// build's deployed shell-tier copy of the prefix.
    pub package_name: String,
    /// The Termux architecture name for this process
    /// (aarch64, x86_64, arm, i686): the index under
    /// the repository is per architecture.
    pub abi: String,
    /// Termux's own repository hosts, base URLs in the
    /// order they are tried. The package index is only
    /// ever read from these hosts.
    pub official_hosts: Vec<String>,
    /// Public mirrors of the repository, base URLs.
    /// Ranked by a live latency probe before a
    /// download; they serve package files only, and
    /// every file is verified against the index
    /// checksum before it is used.
    pub mirror_hosts: Vec<String>,
    /// The core package set: the smallest set that
    /// makes the environment usable.
    pub core_packages: Vec<String>,
    /// The packages the full set adds on top of the
    /// core set.
    pub full_extra_packages: Vec<String>,
    /// The root the deployed shell-tier copies live
    /// under. This build's deployed prefix is
    /// <tmp_root>/<package name>/linux; extracted
    /// scripts have their shebangs rewritten to it.
    pub tmp_root: String,
    /// The commit identity name written into the
    /// prefix's etc/gitconfig, from the same settings
    /// the GitHub provisioning uses, so the app has
    /// one git identity everywhere.
    pub git_user_name: String,
    /// The commit identity email, same source.
    pub git_user_email: String,
    /// Hosts one package download tries before the
    /// install reports a failure: the original's 4.
    pub max_download_hosts: usize,
    /// Packages downloaded at once: the original's 4.
    /// Round trips, not bandwidth, set the pace far
    /// from a server, so downloads run ahead of the
    /// installer, which still unpacks in order.
    pub parallel_downloads: usize,
    /// Installed-Size (KB) above which a package must
    /// leave real files: the original's 256. Real
    /// metapackages ship only a copyright link and
    /// list a few KB at most.
    pub min_payload_kb: u64,
    /// How long one mirror latency probe may take, in
    /// milliseconds: the original's 4 seconds.
    pub probe_timeout_ms: u64,
    /// How long a mirror ranking is kept before it is
    /// probed again, in milliseconds: the original's
    /// six hours.
    pub rank_ttl_ms: u64,
    /// How long connecting to a repository host may
    /// take, in milliseconds: the original's 20
    /// seconds.
    pub connect_timeout_ms: u64,
    /// How long reading from a repository host may
    /// take, in milliseconds: the original's 60
    /// seconds.
    pub read_timeout_ms: u64,
}

impl LinuxEnvConfig {
    /// The environment tree: <files_root>/linux.
    pub fn prefix(&self) -> PathBuf {
        self.files_root.join("linux")
    }

    /// This build's deployed shell-tier prefix, the
    /// path extracted scripts are rewritten to point
    /// at: <tmp_root>/<package name>/linux.
    pub fn deployed_prefix(&self) -> String {
        format!(
            "{}/{}/linux",
            self.tmp_root.trim_end_matches('/'),
            self.package_name
        )
    }

    /// The full package set: the core list plus the
    /// full additions, each name once, core first.
    pub fn full_packages(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for name in self.core_packages.iter().chain(&self.full_extra_packages) {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
        out
    }

    /// The Termux architecture name for this device,
    /// the port of the original's abiName over
    /// SUPPORTED_ABIS: the device's own primary ABI
    /// (the ro.product.cpu.abi system property, which
    /// is what SUPPORTED_ABIS[0] reports), mapped to
    /// the Termux name. Part A read the architecture
    /// this library was compiled for instead, which
    /// agrees on a native device and disagrees exactly
    /// where part B's road proves it: a device running
    /// the ARM build under translation (the x86_64
    /// emulator) installed ARM packages whose binaries
    /// its own linker then refused to load. Off
    /// Android (host tests) the build architecture is
    /// the only answer there is.
    pub fn current_abi() -> String {
        if let Some(abi) = device_abi() {
            return abi;
        }
        match std::env::consts::ARCH {
            "aarch64" => "aarch64",
            "x86_64" => "x86_64",
            "arm" => "arm",
            "x86" => "i686",
            _ => "aarch64",
        }
        .to_owned()
    }
}

/// The device's primary ABI as a Termux name, read
/// from the Android system property the platform
/// itself reports (ro.product.cpu.abi). None off
/// Android, or when the property holds a name this
/// mapping does not know.
#[cfg(target_os = "android")]
fn device_abi() -> Option<String> {
    let name = std::ffi::CString::new("ro.product.cpu.abi").ok()?;
    // PROP_VALUE_MAX is 92, NUL included.
    let mut buf = [0u8; 92];
    let len = unsafe {
        libc::__system_property_get(name.as_ptr(), buf.as_mut_ptr() as *mut libc::c_char)
    };
    if len <= 0 {
        return None;
    }
    let text = std::str::from_utf8(&buf[..len as usize]).ok()?;
    let mapped = match text {
        "arm64-v8a" => "aarch64",
        "x86_64" => "x86_64",
        "armeabi-v7a" | "armeabi" => "arm",
        "x86" => "i686",
        _ => return None,
    };
    Some(mapped.to_owned())
}

/// Off Android there is no device property to read.
#[cfg(not(target_os = "android"))]
fn device_abi() -> Option<String> {
    None
}

impl Default for LinuxEnvConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            files_root: PathBuf::from("files"),
            temp_root: PathBuf::from("env-tmp"),
            package_name: "net.itak.phoneagent".to_owned(),
            abi: Self::current_abi(),
            official_hosts: vec![
                "https://packages-cf.termux.dev/apt/termux-main".to_owned(),
                "https://packages.termux.dev/apt/termux-main".to_owned(),
            ],
            mirror_hosts: Vec::new(),
            core_packages: ["bash", "busybox", "ca-certificates", "termux-exec", "git"]
                .iter()
                .map(|name| name.to_string())
                .collect(),
            full_extra_packages: ["gh", "python", "python-pip", "nodejs", "npm"]
                .iter()
                .map(|name| name.to_string())
                .collect(),
            tmp_root: "/data/local/tmp/alpha83".to_owned(),
            git_user_name: "Android Harness".to_owned(),
            git_user_email: "harness@android.local".to_owned(),
            max_download_hosts: 4,
            parallel_downloads: 4,
            min_payload_kb: 256,
            probe_timeout_ms: 4_000,
            rank_ttl_ms: 6 * 60 * 60 * 1000,
            connect_timeout_ms: 20_000,
            read_timeout_ms: 60_000,
        }
    }
}

/// Split a comma separated settings list into trimmed,
/// non-empty values: the shape the host and package
/// settings arrive in from 01-config.
pub fn split_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_the_original() {
        let config = LinuxEnvConfig::default();
        assert_eq!(config.max_download_hosts, 4);
        assert_eq!(config.parallel_downloads, 4);
        assert_eq!(config.min_payload_kb, 256);
        assert_eq!(
            config.core_packages,
            ["bash", "busybox", "ca-certificates", "termux-exec", "git"]
        );
        assert_eq!(config.prefix(), PathBuf::from("files").join("linux"));
        assert_eq!(
            config.deployed_prefix(),
            "/data/local/tmp/alpha83/net.itak.phoneagent/linux"
        );
    }

    #[test]
    fn full_set_is_core_plus_extras_once_each() {
        let mut config = LinuxEnvConfig::default();
        config.full_extra_packages.push("git".to_owned());
        let full = config.full_packages();
        assert_eq!(full.iter().filter(|name| *name == "git").count(), 1);
        assert_eq!(full.len(), 10);
        assert_eq!(full[0], "bash");
        assert_eq!(full[9], "npm");
    }

    #[test]
    fn split_list_trims_and_drops_blanks() {
        assert_eq!(
            split_list("https://a, https://b ,,https://c"),
            ["https://a", "https://b", "https://c"]
        );
        assert!(split_list("").is_empty());
    }
}
