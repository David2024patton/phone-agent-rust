//! Sync and SSH connection profiles, ported from the
//! original's SyncProfile and SshConnection validate
//! rules. A profile's Debug and Display never print a
//! password, key, or passphrase.

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SyncProtocol {
    Ftp,
    Sftp,
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SyncProfile {
    pub id: String,
    pub name: String,
    pub protocol: SyncProtocol,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(skip_serializing)]
    pub password: String,
    pub remote_folder: String,
    pub fingerprint: String,
    #[serde(skip_serializing)]
    pub private_key: String,
    #[serde(skip_serializing)]
    pub passphrase: String,
}

impl std::fmt::Debug for SyncProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "SyncProfile(id={}, protocol={:?})",
            self.id, self.protocol
        )
    }
}

pub const MAX_PROFILES: usize = 30;

impl SyncProfile {
    pub fn validate(&self, pin: bool) -> Result<(), String> {
        if !(self.id.len() <= 100
            && !self.id.is_empty()
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
            && self.name.len() <= 100)
        {
            return Err("Enter a short connection name.".to_owned());
        }
        if self.host.is_empty()
            || self.host.len() > 253
            || self
                .host
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || "/\\@?#".contains(c))
        {
            return Err("Enter a host without a URL or path.".to_owned());
        }
        if self.port == 0 {
            return Err("Enter a port from 1 to 65535.".to_owned());
        }
        if self.username.is_empty()
            || self.username.len() > 256
            || self.username.chars().any(|c| c.is_control())
        {
            return Err("Enter a username.".to_owned());
        }
        if self.password.len() > 8192
            || self
                .password
                .chars()
                .any(|c| c == '\r' || c == '\n' || c == '\0')
        {
            return Err("Enter a valid password.".to_owned());
        }
        if !self.remote_folder.starts_with('/') || self.remote_folder.len() > 2048 {
            return Err("Enter an absolute remote folder, starting with /.".to_owned());
        }
        crate::paths::relative(self.remote_folder.trim_start_matches('/'))?;
        if self.protocol == SyncProtocol::Sftp {
            validate_fingerprint(&self.fingerprint, pin)?;
            if self.password.is_empty() && self.private_key.is_empty() {
                return Err("Enter a password or a private key.".to_owned());
            }
        }
        Ok(())
    }

    /// Parse one profile from the settings JSON shape.
    /// Secrets ride the JSON in, never out.
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text)
            .map_err(|_| "The saved sync connection did not parse.".to_owned())
    }
}

/// The host key pin rule: an SFTP profile that will be
/// used must carry a SHA256: fingerprint, compared in
/// constant time at connect by the backend.
pub fn validate_fingerprint(fingerprint: &str, pin: bool) -> Result<(), String> {
    if !pin {
        return Ok(());
    }
    if !fingerprint.starts_with("SHA256:") || fingerprint.len() < 16 || fingerprint.len() > 128 {
        return Err("Save the server SHA256: host key fingerprint first.".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ftp_profile() -> SyncProfile {
        SyncProfile {
            id: "p1".into(),
            name: "box".into(),
            protocol: SyncProtocol::Ftp,
            host: "192.0.2.10".into(),
            port: 21,
            username: "u".into(),
            password: "p".into(),
            remote_folder: "/srv".into(),
            fingerprint: String::new(),
            private_key: String::new(),
            passphrase: String::new(),
        }
    }
    #[test]
    fn valid_ftp_profile_passes() {
        assert!(ftp_profile().validate(true).is_ok());
    }
    #[test]
    fn bad_host_and_relative_folder_fail() {
        let mut p = ftp_profile();
        p.host = "https://x".into();
        assert!(p.validate(true).is_err());
        let mut p = ftp_profile();
        p.remote_folder = "srv".into();
        assert!(p.validate(true).is_err());
    }
    #[test]
    fn sftp_needs_pin_and_a_secret() {
        let mut p = ftp_profile();
        p.protocol = SyncProtocol::Sftp;
        p.port = 22;
        assert!(p.validate(true).is_err());
        p.fingerprint = "SHA256:abc123abc123abc123".into();
        assert!(p.validate(true).is_ok());
        p.password.clear();
        assert!(p.validate(true).is_err());
    }
    #[test]
    fn debug_never_prints_secrets() {
        let mut p = ftp_profile();
        p.password = "hunter2secret".into();
        assert!(!format!("{p:?}").contains("hunter2secret"));
    }
}
