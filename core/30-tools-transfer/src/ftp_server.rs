//! The passive FTP share server, ported from the
//! original's FtpShareServer: passive mode only, no
//! anonymous login, no active data connections, no
//! shell commands, no symbolic links, a bounded client
//! count, three login attempts per session, and writes
//! staged atomically through LocalTransferFiles when
//! the share is not read only.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::files::{LocalTransferFiles, TransferFiles};
use crate::paths;

pub struct ShareState {
    pub port: u16,
    pub lan: bool,
    pub read_only: bool,
    pub clients: usize,
}

struct Inner {
    files: LocalTransferFiles,
    username: String,
    password: String,
    read_only: bool,
    max_file_bytes: u64,
    clients: AtomicUsize,
    stopped: AtomicBool,
}

/// The options one share starts with, bundled so the
/// start call stays readable.
pub struct ShareOptions {
    pub username: String,
    pub password: String,
    pub read_only: bool,
    pub port: u16,
    pub lan: bool,
    pub max_clients: usize,
    pub max_file_bytes: u64,
}

pub struct ShareServer {
    inner: Arc<Inner>,
    listener_port: u16,
    lan: bool,
}

impl ShareServer {
    pub fn start(files: LocalTransferFiles, options: ShareOptions) -> Result<Self, String> {
        let ShareOptions {
            username,
            password,
            read_only,
            port,
            lan,
            max_clients,
            max_file_bytes,
        } = options;
        if username.is_empty()
            || username.len() > 100
            || username
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err("Enter a username without spaces.".to_owned());
        }
        if !(8..=256).contains(&password.len()) || password.chars().any(|c| c.is_control()) {
            return Err("Use a password with at least 8 characters.".to_owned());
        }
        if port != 0 && !(1024..=65535).contains(&port) {
            return Err("Use a port from 1024 to 65535.".to_owned());
        }
        let host = if lan { "0.0.0.0" } else { "127.0.0.1" };
        let listener = TcpListener::bind((host, port))
            .map_err(|_| "Could not start FTP sharing. Choose a different port.".to_owned())?;
        let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
        listener
            .set_nonblocking(true)
            .map_err(|_| "Could not start FTP sharing.".to_owned())?;
        let inner = Arc::new(Inner {
            files,
            username: username.to_owned(),
            password: password.to_owned(),
            read_only,
            max_file_bytes,
            clients: AtomicUsize::new(0),
            stopped: AtomicBool::new(false),
        });
        let worker = inner.clone();
        std::thread::spawn(move || loop {
            if worker.stopped.load(Ordering::SeqCst) {
                break;
            }
            match listener.accept() {
                Ok((stream, peer)) => {
                    if lan && !(peer.ip().is_loopback() || is_site_local(peer.ip())) {
                        continue;
                    }
                    if worker.clients.load(Ordering::SeqCst) >= max_clients {
                        continue;
                    }
                    worker.clients.fetch_add(1, Ordering::SeqCst);
                    let session_inner = worker.clone();
                    std::thread::spawn(move || {
                        let _ = Session::new(session_inner.clone(), stream).serve();
                        session_inner.clients.fetch_sub(1, Ordering::SeqCst);
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(_) => break,
            }
        });
        Ok(Self {
            inner,
            listener_port: actual_port,
            lan,
        })
    }

    pub fn port(&self) -> u16 {
        self.listener_port
    }
    pub fn state(&self) -> ShareState {
        ShareState {
            port: self.listener_port,
            lan: self.lan,
            read_only: self.inner.read_only,
            clients: self.inner.clients.load(Ordering::SeqCst),
        }
    }
    pub fn stop(&self) {
        self.inner.stopped.store(true, Ordering::SeqCst);
    }
}

fn is_site_local(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => v4.is_private(),
        std::net::IpAddr::V6(v6) => v6.is_unique_local(),
    }
}

fn equal(a: &str, b: &str) -> bool {
    // Constant time compare over bytes, like the
    // original's MessageDigest.isEqual.
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn stamp(modified_ms: i64) -> String {
    // UTC yyyyMMddHHmmss from epoch millis, computed
    // without a date library (civil-from-days).
    let secs = modified_ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}{m:02}{d:02}{:02}{:02}{:02}",
        day_secs / 3600,
        (day_secs % 3600) / 60,
        day_secs % 60
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

struct Session {
    inner: Arc<Inner>,
    stream: TcpStream,
    buffer: Vec<u8>,
    logged_in: bool,
    user_accepted: bool,
    attempts: u32,
    cwd: String,
    passive: Option<TcpListener>,
    rename_from: Option<String>,
}

impl Session {
    fn new(inner: Arc<Inner>, stream: TcpStream) -> Self {
        stream.set_read_timeout(Some(Duration::from_secs(60))).ok();
        Self {
            inner,
            stream,
            buffer: Vec::new(),
            logged_in: false,
            user_accepted: false,
            attempts: 0,
            cwd: String::new(),
            passive: None,
            rename_from: None,
        }
    }

    fn reply(&mut self, code: u16, text: &str) -> std::io::Result<()> {
        self.stream
            .write_all(format!("{code} {text}\r\n").as_bytes())
    }
    fn lines(&mut self, values: &[&str]) -> std::io::Result<()> {
        for v in values {
            self.stream.write_all(format!("{v}\r\n").as_bytes())?;
        }
        Ok(())
    }
    fn line(&mut self) -> std::io::Result<Option<String>> {
        let mut byte = [0u8; 1];
        loop {
            if let Some(pos) = self.buffer.windows(2).position(|w| w == b"\r\n") {
                let out = String::from_utf8_lossy(&self.buffer[..pos]).into_owned();
                self.buffer.drain(..pos + 2);
                return Ok(Some(out));
            }
            if self.buffer.len() > 8192 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "FTP command is too long",
                ));
            }
            let n = self.stream.read(&mut byte)?;
            if n == 0 {
                return Ok(None);
            }
            if byte[0] == b'\n' && self.buffer.last() == Some(&b'\r') {
                continue;
            }
            self.buffer.push(byte[0]);
        }
    }
    fn path(&self, value: &str) -> Result<String, String> {
        paths::ftp(&self.cwd, value)
    }
    fn writable(&self) -> Result<(), String> {
        if self.inner.read_only {
            return Err("This share is read only.".to_owned());
        }
        Ok(())
    }

    fn serve(&mut self) -> std::io::Result<()> {
        self.reply(220, "Alpha83 FTP ready")?;
        loop {
            if self.inner.stopped.load(Ordering::SeqCst) {
                return Ok(());
            }
            let request = match self.line()? {
                Some(r) => r,
                None => return Ok(()),
            };
            let (command, argument) = match request.split_once(' ') {
                Some((c, a)) => (c.to_ascii_uppercase(), a.to_owned()),
                None => (request.to_ascii_uppercase(), String::new()),
            };
            if command != "RNTO" && command != "RNFR" {
                self.rename_from = None;
            }
            let result = self.dispatch(&command, &argument);
            match result {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(_) => {
                    self.reply(
                        550,
                        "Operation unavailable; check the path, permissions and active tasks",
                    )?;
                }
            }
        }
    }

    /// Returns Ok(true) when the session should close.
    fn dispatch(&mut self, command: &str, argument: &str) -> Result<bool, String> {
        match command {
            "QUIT" => {
                self.reply(221, "Goodbye").map_err(err)?;
                return Ok(true);
            }
            "USER" => {
                self.logged_in = false;
                self.user_accepted = equal(argument, &self.inner.username);
                self.reply(331, "Password required").map_err(err)?;
                return Ok(false);
            }
            "PASS" => {
                self.logged_in = self.user_accepted && equal(argument, &self.inner.password);
                if self.logged_in {
                    self.reply(230, "Logged in").map_err(err)?;
                } else {
                    self.reply(530, "Login failed").map_err(err)?;
                    self.attempts += 1;
                    if self.attempts >= 3 {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
            "FEAT" => {
                self.lines(&[
                    "211-Features",
                    " UTF8",
                    " EPSV",
                    " MLST type*;size*;modify*;",
                    " SIZE",
                    " MDTM",
                    "211 End",
                ])
                .map_err(err)?;
                return Ok(false);
            }
            "SYST" => {
                self.reply(215, "UNIX Type: L8").map_err(err)?;
                return Ok(false);
            }
            "OPTS" => {
                self.reply(200, "Options accepted").map_err(err)?;
                return Ok(false);
            }
            "NOOP" => {
                self.reply(200, "OK").map_err(err)?;
                return Ok(false);
            }
            _ => {}
        }
        if !self.logged_in {
            self.reply(530, "Log in first").map_err(err)?;
            return Ok(false);
        }
        let inner = self.inner.clone();
        let files = &inner.files;
        match command {
            "PWD" | "XPWD" => {
                let shown = format!("/{}", self.cwd).replace('"', "\"\"");
                self.reply(257, &format!("\"{shown}\" is the current directory"))
                    .map_err(err)?;
            }
            "TYPE" => {
                if ["I", "A", "L 8"].contains(&argument.to_ascii_uppercase().as_str()) {
                    self.reply(200, "Type set").map_err(err)?;
                } else {
                    self.reply(504, "Unsupported type").map_err(err)?;
                }
            }
            "CWD" | "XCWD" | "CDUP" => {
                let target = self.path(if command == "CDUP" { ".." } else { argument })?;
                match files.stat(&target)? {
                    Some(e) if e.directory => {}
                    _ => return Err("Folder unavailable.".into()),
                }
                self.cwd = target;
                self.reply(250, "Directory changed").map_err(err)?;
            }
            "EPSV" | "PASV" => self.open_passive(command)?,
            "PORT" | "EPRT" => {
                self.reply(502, "Use passive mode").map_err(err)?;
            }
            "LIST" | "NLST" | "MLSD" => self.listing(command, argument)?,
            "MLST" => {
                let target = self.path(argument)?;
                let entry = files.stat(&target)?.ok_or("File unavailable.")?;
                let text = format!(" {}", facts_line(&entry, &format!("/{target}")));
                self.lines(&["250-Listing", &text, "250 End"])
                    .map_err(err)?;
            }
            "SIZE" => {
                let entry = files
                    .stat(&self.path(argument)?)?
                    .ok_or("File unavailable.")?;
                if entry.directory {
                    return Err("File unavailable.".into());
                }
                self.reply(213, &entry.size.to_string()).map_err(err)?;
            }
            "MDTM" => {
                let entry = files
                    .stat(&self.path(argument)?)?
                    .ok_or("File unavailable.")?;
                self.reply(213, &stamp(entry.modified_ms)).map_err(err)?;
            }
            "RETR" => {
                let target = self.path(argument)?;
                match files.stat(&target)? {
                    Some(e) if !e.directory && e.size <= self.inner.max_file_bytes => {}
                    _ => return Err("File unavailable or larger than 512 MB.".into()),
                }
                let bytes = files.read(&target)?;
                self.data(|stream| {
                    stream
                        .write_all(&bytes)
                        .map_err(|_| "Transfer interrupted.".to_owned())
                })?;
            }
            "STOR" => {
                self.writable()?;
                let target = self.path(argument)?;
                if target.is_empty() {
                    return Err("Choose a file.".into());
                }
                let _ = files.file(&target)?;
                let mut holder: Option<Vec<u8>> = None;
                self.data(|stream| {
                    let mut bytes = Vec::new();
                    stream
                        .read_to_end(&mut bytes)
                        .map_err(|_| "Transfer interrupted.".to_owned())?;
                    holder = Some(bytes);
                    Ok(())
                })?;
                let bytes = holder.unwrap_or_default();
                files.write_atomic(&target, &bytes, &|| Ok(()))?;
            }
            "MKD" | "XMKD" => {
                self.writable()?;
                files.mkdir(&self.path(argument)?)?;
                self.reply(257, "Directory created").map_err(err)?;
            }
            "DELE" => {
                self.writable()?;
                let target = self.path(argument)?;
                match files.stat(&target)? {
                    Some(e) if !e.directory => {}
                    _ => return Err("File unavailable.".into()),
                }
                std::fs::remove_file(files.file(&target)?)
                    .map_err(|_| "Could not delete the file.".to_owned())?;
                self.reply(250, "File deleted").map_err(err)?;
            }
            "RMD" | "XRMD" => {
                self.writable()?;
                let target = self.path(argument)?;
                if target.is_empty() {
                    return Err("Choose a folder.".into());
                }
                match files.stat(&target)? {
                    Some(e) if e.directory => {}
                    _ => return Err("Folder unavailable.".into()),
                }
                std::fs::remove_dir(files.file(&target)?)
                    .map_err(|_| "Folder is not empty.".to_owned())?;
                self.reply(250, "Directory removed").map_err(err)?;
            }
            "RNFR" => {
                self.writable()?;
                let target = self.path(argument)?;
                if target.is_empty() || files.stat(&target)?.is_none() {
                    return Err("File unavailable.".into());
                }
                self.rename_from = Some(target);
                self.reply(350, "Send RNTO").map_err(err)?;
            }
            "RNTO" => {
                self.writable()?;
                let from = self.rename_from.take().ok_or("Send RNFR first.")?;
                let target = self.path(argument)?;
                if target.is_empty() {
                    return Err("Choose a file.".into());
                }
                let a = files.file(&from)?;
                let b: PathBuf = files.file(&target)?;
                if b.exists() && !(a.is_file() && b.is_file()) {
                    return Err("Destination already exists.".into());
                }
                std::fs::rename(&a, &b).map_err(|_| "Could not rename.".to_owned())?;
                self.reply(250, "Renamed").map_err(err)?;
            }
            _ => {
                self.reply(502, "Command not supported").map_err(err)?;
            }
        }
        Ok(false)
    }

    fn open_passive(&mut self, command: &str) -> Result<(), String> {
        let local = self.stream.local_addr().map_err(err)?;
        let listener = TcpListener::bind((local.ip(), 0)).map_err(err)?;
        listener.set_nonblocking(false).map_err(err)?;
        let port = listener.local_addr().map_err(err)?.port();
        self.passive = Some(listener);
        if command == "EPSV" {
            self.reply(229, &format!("Entering Extended Passive Mode (|||{port}|)"))
                .map_err(err)?;
        } else {
            match local.ip() {
                std::net::IpAddr::V4(v4) => {
                    let octets = v4.octets();
                    let text = format!(
                        "Entering Passive Mode ({},{},{},{},{},{})",
                        octets[0],
                        octets[1],
                        octets[2],
                        octets[3],
                        port / 256,
                        port % 256
                    );
                    self.reply(227, &text).map_err(err)?;
                }
                _ => return Err("Use EPSV for IPv6.".into()),
            }
        }
        Ok(())
    }

    fn data(
        &mut self,
        action: impl FnOnce(&mut TcpStream) -> Result<(), String>,
    ) -> Result<(), String> {
        let listener = match self.passive.take() {
            Some(l) => l,
            None => {
                self.reply(425, "Use PASV or EPSV first").map_err(err)?;
                return Ok(());
            }
        };
        self.reply(150, "Opening data connection").map_err(err)?;
        let result = (|| -> Result<(), String> {
            let (mut stream, peer) = listener.accept().map_err(err)?;
            if peer.ip() != self.stream.peer_addr().map_err(err)?.ip() {
                return Err("Data connection must use the same peer.".into());
            }
            stream.set_read_timeout(Some(Duration::from_secs(15))).ok();
            action(&mut stream)?;
            Ok(())
        })();
        match result {
            Ok(()) => self.reply(226, "Transfer complete").map_err(err)?,
            Err(_) => self
                .reply(426, "Transfer interrupted; changes were not published")
                .map_err(err)?,
        }
        Ok(())
    }

    fn listing(&mut self, command: &str, argument: &str) -> Result<(), String> {
        let target = self.path(if argument.starts_with('-') {
            ""
        } else {
            argument
        })?;
        let entry = self.inner.files.stat(&target)?.ok_or("File unavailable.")?;
        let entries = if entry.directory {
            self.inner.files.list(&target)?
        } else {
            vec![entry]
        };
        let mut text = String::new();
        for e in &entries {
            let name = e.path.rsplit('/').next().unwrap_or(&e.path);
            let line = match command {
                "NLST" => name.to_owned(),
                "MLSD" => facts_line(e, name),
                _ => {
                    let date = stamp(e.modified_ms);
                    let shown = if date.len() >= 8 {
                        format!(
                            "{} {} {}",
                            month_name(&date[4..6]),
                            &date[6..8],
                            &date[0..4]
                        )
                    } else {
                        String::new()
                    };
                    format!(
                        "{} 1 user group {} {} {}",
                        if e.directory {
                            "drwxr-xr-x"
                        } else {
                            "-rw-r--r--"
                        },
                        e.size,
                        shown,
                        name
                    )
                }
            };
            text.push_str(&line);
            text.push_str("\r\n");
        }
        self.data(|stream| {
            stream
                .write_all(text.as_bytes())
                .map_err(|_| "Transfer interrupted.".to_owned())
        })?;
        Ok(())
    }
}

fn month_name(mm: &str) -> &'static str {
    match mm {
        "01" => "Jan",
        "02" => "Feb",
        "03" => "Mar",
        "04" => "Apr",
        "05" => "May",
        "06" => "Jun",
        "07" => "Jul",
        "08" => "Aug",
        "09" => "Sep",
        "10" => "Oct",
        "11" => "Nov",
        _ => "Dec",
    }
}

fn facts_line(e: &crate::files::TransferEntry, shown_path: &str) -> String {
    format!(
        "type={};size={};modify={}; {}",
        if e.directory { "dir" } else { "file" },
        e.size,
        stamp(e.modified_ms),
        shown_path
    )
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stamp_and_civil_math() {
        assert_eq!(stamp(0), "19700101000000");
        assert_eq!(stamp(1_700_000_000_000), "20231114221320");
    }
    #[test]
    fn equal_is_exact() {
        assert!(equal("secret99", "secret99"));
        assert!(!equal("secret99", "secret98"));
        assert!(!equal("secret99", "secret9"));
    }
    #[test]
    fn short_password_refused() {
        let dir = crate::files::tempfile_dir::Dir::new();
        let files =
            LocalTransferFiles::new(dir.path(), &crate::config::TransferConfig::default()).unwrap();
        assert!(ShareServer::start(
            files,
            ShareOptions {
                username: "user".into(),
                password: "short".into(),
                read_only: true,
                port: 0,
                lan: false,
                max_clients: 4,
                max_file_bytes: 1024,
            }
        )
        .is_err());
    }
}
