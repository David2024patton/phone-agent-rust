//! A passive FTP client over std TCP, ported from the
//! original's FtpTransferFiles: EPSV first with a PASV
//! fallback, binary type, MLST with a list fallback,
//! and an atomic publish that stores to a temporary
//! remote name and renames it over the target. FTP sends
//! passwords and files unencrypted; the family text
//! says so wherever FTP is offered.
//!
//! The control stream sits behind a RefCell so the
//! client can speak the TransferFiles contract, whose
//! methods take a shared reference like the original's
//! interface.

use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::files::{TransferEntry, TransferFiles};
use crate::paths;
use crate::profile::SyncProfile;

pub struct FtpTransferFiles {
    control: RefCell<TcpStream>,
    last_code: RefCell<u16>,
    host: String,
    timeout: Duration,
    base: String,
    max_entries: usize,
    max_file_bytes: u64,
}

impl FtpTransferFiles {
    pub fn connect(
        profile: &SyncProfile,
        timeout_ms: u64,
        max_entries: usize,
        max_file_bytes: u64,
    ) -> Result<Self, String> {
        profile.validate(true)?;
        let timeout = Duration::from_millis(timeout_ms.max(1));
        let addr = (profile.host.as_str(), profile.port)
            .to_socket_addrs()
            .map_err(|_| "FTP connection failed.".to_owned())?
            .next()
            .ok_or("FTP connection failed.")?;
        let stream = TcpStream::connect_timeout(&addr, timeout)
            .map_err(|_| "FTP connection failed.".to_owned())?;
        stream.set_read_timeout(Some(timeout)).ok();
        stream.set_write_timeout(Some(timeout)).ok();
        let client = Self {
            control: RefCell::new(stream),
            last_code: RefCell::new(0),
            host: profile.host.clone(),
            timeout,
            base: String::new(),
            max_entries,
            max_file_bytes,
        };
        client.expect(&[220])?;
        client.command(&format!("USER {}", profile.username), &[331, 230])?;
        if *client.last_code.borrow() == 331 {
            client.command(&format!("PASS {}", profile.password), &[230])?;
        }
        client.command("TYPE I", &[200])?;
        let pwd = client.command("PWD", &[257])?;
        let mut client = client;
        client.base = parse_pwd(&pwd).trim_end_matches('/').to_owned();
        if profile.remote_folder != "/" {
            client
                .command(&format!("CWD {}", profile.remote_folder), &[250])
                .map_err(|_| {
                    "Remote folder unavailable. Create it on the server first.".to_owned()
                })?;
            client.base = profile.remote_folder.trim_end_matches('/').to_owned();
        }
        Ok(client)
    }

    fn read_reply(&self) -> Result<(u16, String), String> {
        let mut stream = self.control.borrow_mut();
        let mut line = String::new();
        let mut byte = [0u8; 1];
        loop {
            let n = stream
                .read(&mut byte)
                .map_err(|_| "FTP reply failed.".to_owned())?;
            if n == 0 {
                return Err("FTP reply failed.".to_owned());
            }
            line.push(byte[0] as char);
            if line.ends_with("\r\n") {
                break;
            }
            if line.len() > 8192 {
                return Err("FTP reply is too long.".to_owned());
            }
        }
        // Multi line replies: keep reading until the
        // "code space" terminator line arrives.
        let code: u16 = line.get(0..3).and_then(|s| s.parse().ok()).unwrap_or(0);
        if line.as_bytes().get(3) == Some(&b'-') {
            let terminator = format!("{code} ");
            let mut full = line.clone();
            loop {
                let mut next = String::new();
                loop {
                    let n = stream
                        .read(&mut byte)
                        .map_err(|_| "FTP reply failed.".to_owned())?;
                    if n == 0 {
                        return Err("FTP reply failed.".to_owned());
                    }
                    next.push(byte[0] as char);
                    if next.ends_with("\r\n") {
                        break;
                    }
                }
                full.push_str(&next);
                if next.starts_with(&terminator) {
                    break;
                }
            }
            return Ok((code, full.trim_end().to_owned()));
        }
        Ok((code, line.trim_end().to_owned()))
    }

    fn expect(&self, ok: &[u16]) -> Result<String, String> {
        let (code, text) = self.read_reply()?;
        *self.last_code.borrow_mut() = code;
        if ok.contains(&code) {
            Ok(text)
        } else {
            Err(format!("FTP refused the request (reply {code})."))
        }
    }

    fn command(&self, cmd: &str, ok: &[u16]) -> Result<String, String> {
        {
            let mut stream = self.control.borrow_mut();
            stream
                .write_all(format!("{cmd}\r\n").as_bytes())
                .map_err(|_| "FTP command failed.".to_owned())?;
        }
        self.expect(ok)
    }

    fn data_stream(&self) -> Result<TcpStream, String> {
        if let Ok(reply) = self.command("EPSV", &[229]) {
            if let Some(port) = parse_epsv(&reply) {
                let stream = TcpStream::connect((self.host.as_str(), port))
                    .map_err(|_| "FTP data connection failed.".to_owned())?;
                stream.set_read_timeout(Some(self.timeout)).ok();
                return Ok(stream);
            }
        }
        let reply = self.command("PASV", &[227])?;
        let (host, port) = parse_pasv(&reply).ok_or("FTP data connection failed.")?;
        let stream = TcpStream::connect((host.as_str(), port))
            .map_err(|_| "FTP data connection failed.".to_owned())?;
        stream.set_read_timeout(Some(self.timeout)).ok();
        Ok(stream)
    }

    fn transfer(&self, cmd: &str) -> Result<Vec<u8>, String> {
        let mut data = self.data_stream()?;
        self.command(cmd, &[150, 125])?;
        let mut bytes = Vec::new();
        data.read_to_end(&mut bytes)
            .map_err(|_| "FTP transfer failed.".to_owned())?;
        self.expect(&[226])?;
        Ok(bytes)
    }

    fn absolute(&self, path: &str) -> Result<String, String> {
        Ok(format!("{}/{}", self.base, paths::relative(path)?))
    }
}

fn parse_pwd(reply: &str) -> String {
    let start = match reply.find('"') {
        Some(i) => i + 1,
        None => return "/".to_owned(),
    };
    let rest = &reply[start..];
    match rest.find('"') {
        Some(end) => rest[..end].replace("\"\"", "\""),
        None => "/".to_owned(),
    }
}
fn parse_epsv(reply: &str) -> Option<u16> {
    let inner = reply.split('(').nth(1)?.split(')').next()?;
    inner.split('|').nth(3)?.parse().ok()
}
fn parse_pasv(reply: &str) -> Option<(String, u16)> {
    let inner = reply.split('(').nth(1)?.split(')').next()?;
    let nums: Vec<u16> = inner
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    if nums.len() != 6 {
        return None;
    }
    Some((
        format!("{}.{}.{}.{}", nums[0], nums[1], nums[2], nums[3]),
        nums[4] * 256 + nums[5],
    ))
}

/// Parse one Unix LIST line or one MLSD facts line into
/// an entry under `parent`. None for lines that are not
/// ordinary files or folders.
fn parse_listing_line(line: &str, parent: &str) -> Option<TransferEntry> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.is_empty() || line.starts_with("total ") {
        return None;
    }
    if line.contains("type=") {
        // MLSD facts form: "type=file;size=12; name"
        let (facts, name) = line.rsplit_once(' ')?;
        let name = name.trim();
        if name.is_empty() || name == "." || name == ".." {
            return None;
        }
        let is_dir = facts.contains("type=dir");
        let is_file = facts.contains("type=file");
        if !is_dir && !is_file {
            return None;
        }
        let size: u64 = facts
            .split(';')
            .find_map(|f| f.strip_prefix("size="))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        return Some(TransferEntry {
            path: join(parent, name),
            directory: is_dir,
            size,
            modified_ms: 0,
        });
    }
    // Unix form: perms links owner group size Mon day time name
    let mut parts = line.split_whitespace();
    let perms = parts.next()?;
    let is_dir = perms.starts_with('d');
    if !is_dir && !perms.starts_with('-') {
        return None;
    }
    let _links = parts.next()?;
    let _owner = parts.next()?;
    let _group = parts.next()?;
    let size: u64 = parts.next()?.parse().ok()?;
    let _mon = parts.next()?;
    let _day = parts.next()?;
    let _time = parts.next()?;
    let name = parts.collect::<Vec<_>>().join(" ");
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    Some(TransferEntry {
        path: join(parent, &name),
        directory: is_dir,
        size,
        modified_ms: 0,
    })
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    }
}

impl TransferFiles for FtpTransferFiles {
    fn stat(&self, path: &str) -> Result<Option<TransferEntry>, String> {
        if path.is_empty() {
            return Ok(Some(TransferEntry {
                path: String::new(),
                directory: true,
                size: 0,
                modified_ms: 0,
            }));
        }
        let abs = self.absolute(path)?;
        match self.command(&format!("MLST {abs}"), &[250]) {
            Ok(reply) => {
                for line in reply.lines() {
                    if let Some(entry) = parse_listing_line(
                        line.trim(),
                        path.rsplit_once('/').map(|(p, _)| p).unwrap_or(""),
                    ) {
                        let mut entry = entry;
                        entry.path = path.to_owned();
                        return Ok(Some(entry));
                    }
                }
                Ok(None)
            }
            Err(_) => {
                if *self.last_code.borrow() == 550 {
                    return Ok(None);
                }
                // Fall back to listing the parent.
                let parent = path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
                let name = path.rsplit_once('/').map(|(_, n)| n).unwrap_or(path);
                Ok(self
                    .list(parent)?
                    .into_iter()
                    .find(|e| e.path == path || e.path.ends_with(&format!("/{name}"))))
            }
        }
    }

    fn list(&self, path: &str) -> Result<Vec<TransferEntry>, String> {
        let abs = self.absolute(path)?;
        let bytes = match self.transfer(&format!("MLSD {abs}")) {
            Ok(b) => b,
            Err(_) => self.transfer(&format!("LIST {abs}"))?,
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut out: Vec<TransferEntry> = text
            .lines()
            .filter_map(|l| parse_listing_line(l, path))
            .collect();
        if out.len() > self.max_entries {
            return Err("Remote folder has too many entries.".to_owned());
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let abs = self.absolute(path)?;
        let bytes = self.transfer(&format!("RETR {abs}"))?;
        crate::files::copy_capped(&bytes, self.max_file_bytes)
    }

    fn mkdir(&self, path: &str) -> Result<(), String> {
        if path.is_empty() {
            return Ok(());
        }
        let mut current = String::new();
        for part in path.split('/') {
            current = join(&current, part);
            match self.stat(&current)? {
                Some(e) if e.directory => {}
                Some(_) => return Err("A remote folder conflicts with a file.".to_owned()),
                None => {
                    self.command(&format!("MKD {}", self.absolute(&current)?), &[257])?;
                }
            }
        }
        Ok(())
    }

    fn write_atomic(
        &self,
        path: &str,
        bytes: &[u8],
        before_commit: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        let parent = path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        self.mkdir(parent)?;
        let temp_name = format!(".harness-sync-{}", std::process::id());
        let temp_path = join(parent, &temp_name);
        let abs_temp = self.absolute(&temp_path)?;
        let result = (|| -> Result<(), String> {
            let mut data = self.data_stream()?;
            self.command(&format!("STOR {abs_temp}"), &[150, 125])?;
            let capped = crate::files::copy_capped(bytes, self.max_file_bytes)?;
            data.write_all(&capped)
                .map_err(|_| "Remote upload failed.".to_owned())?;
            drop(data);
            self.expect(&[226])?;
            before_commit()?;
            self.command(&format!("RNFR {abs_temp}"), &[350])?;
            self.command(&format!("RNTO {}", self.absolute(path)?), &[250])
                .map_err(|_| {
                    "Remote server could not publish the file. Existing file was kept.".to_owned()
                })?;
            Ok(())
        })();
        if result.is_err() {
            let _ = self.command(&format!("DELE {abs_temp}"), &[250]);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_passive_replies() {
        assert_eq!(
            parse_epsv("229 Entering Extended Passive Mode (|||2123|)"),
            Some(2123)
        );
        assert_eq!(
            parse_pasv("227 Entering Passive Mode (192,0,2,10,8,1)"),
            Some(("192.0.2.10".into(), 2049))
        );
        assert_eq!(parse_pwd("257 \"/srv\" is the current directory"), "/srv");
    }
    #[test]
    fn parses_unix_and_mlsd_listings() {
        let e = parse_listing_line("-rw-r--r-- 1 user group 12 Jan 02 2026 a.txt", "docs").unwrap();
        assert_eq!(
            (e.path.as_str(), e.size, e.directory),
            ("docs/a.txt", 12, false)
        );
        let e = parse_listing_line("type=dir;size=0; sub", "").unwrap();
        assert!(e.directory);
        assert!(parse_listing_line("lrwxrwxrwx 1 u g 3 Jan 02 2026 link", "").is_none());
    }
}
