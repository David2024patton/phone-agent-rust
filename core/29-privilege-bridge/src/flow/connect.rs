//! The connect step of the start flow: after
//! pairing, Alpha83 connects to the phone's own
//! wireless debugging over the ADB wire protocol and
//! opens the shell channel the starter command runs
//! on.
//!
//! This module owns two things and nothing else:
//! - The connect plan: this phone, the port the
//!   wireless debugging screen reports (or the named
//!   fallback port), and the named connect timeout.
//! - The ADB wire framing: the 24-byte message
//!   header (command, two arguments, data length,
//!   data checksum, magic) the connect handshake and
//!   the shell channel speak. The framing is plain
//!   and documented; the tests pin it byte for byte.
//!
//! The socket itself is the shell's job. This module
//! never touches the network.

use crate::config::PrivilegeConfig;

/// The ADB command word for the connect handshake.
pub const ADB_CNXN: u32 = 0x4e58_4e43; // "CNXN"
/// The ADB command word for an authentication answer.
pub const ADB_AUTH: u32 = 0x4854_5541; // "AUTH"
/// The ADB command word that opens a stream (the
/// shell channel is one).
pub const ADB_OPEN: u32 = 0x4e45_504f; // "OPEN"
/// The ADB command word that carries stream data.
pub const ADB_WRTE: u32 = 0x4554_5257; // "WRTE"
/// The ADB command word that answers a stream open
/// or a write.
pub const ADB_OKAY: u32 = 0x5941_4b4f; // "OKAY"
/// The ADB command word that closes a stream.
pub const ADB_CLSE: u32 = 0x4553_4c43; // "CLSE"

/// The ADB protocol version this flow speaks.
pub const ADB_VERSION: u32 = 0x0100_0000;
/// The largest payload this flow accepts on the
/// connect handshake.
pub const ADB_MAX_DATA: u32 = 1024 * 1024;
/// The byte length of one ADB message header.
pub const ADB_HEADER_LEN: usize = 24;

/// The plan for one connect attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectPlan {
    /// The host: always this phone.
    pub host: &'static str,
    /// The port to connect to: the port wireless
    /// debugging reports when the shell measured
    /// one, otherwise the named fallback port.
    pub port: u32,
    /// How long the attempt may run, from the named
    /// setting.
    pub timeout_ms: u64,
    /// The banner this flow introduces itself with
    /// on the connect handshake. It names Alpha83
    /// and nothing else.
    pub banner: String,
}

/// Build the connect plan. A reported port of 0
/// means the shell measured none, so the named
/// fallback port is used.
pub fn plan(config: &PrivilegeConfig, reported_port: u32) -> ConnectPlan {
    let port = if reported_port == 0 {
        config.adb_default_port
    } else {
        reported_port
    };
    ConnectPlan {
        host: "127.0.0.1",
        port,
        timeout_ms: config.connect_timeout_ms,
        banner: "host::features=shell_v2,cmd".to_owned(),
    }
}

/// One ADB wire message header, decoded. The data
/// itself rides after the header and is the shell's
/// to move; this module frames it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdbHeader {
    /// The command word (one of the ADB_* constants).
    pub command: u32,
    /// The first argument (a stream id, or the
    /// protocol version on the handshake).
    pub arg0: u32,
    /// The second argument (the peer stream id, or
    /// the max data on the handshake).
    pub arg1: u32,
    /// The length of the data that follows.
    pub data_len: u32,
    /// The data checksum: the plain byte sum of the
    /// data, as the protocol defines it.
    pub data_checksum: u32,
    /// The magic: the command word inverted. A
    /// header whose magic does not match its command
    /// is not an ADB header.
    pub magic: u32,
}

/// The data checksum the protocol defines: the sum
/// of every data byte, wrapping.
pub fn data_checksum(data: &[u8]) -> u32 {
    data.iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)))
}

/// Build the header for one message carrying the
/// given data.
pub fn header_for(command: u32, arg0: u32, arg1: u32, data: &[u8]) -> AdbHeader {
    AdbHeader {
        command,
        arg0,
        arg1,
        data_len: data.len() as u32,
        data_checksum: data_checksum(data),
        magic: !command,
    }
}

/// Encode one header to its 24 wire bytes, little
/// endian, in protocol order.
pub fn encode_header(header: &AdbHeader) -> [u8; ADB_HEADER_LEN] {
    let mut out = [0u8; ADB_HEADER_LEN];
    let words = [
        header.command,
        header.arg0,
        header.arg1,
        header.data_len,
        header.data_checksum,
        header.magic,
    ];
    for (i, word) in words.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    out
}

/// Why a byte run is not an ADB header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdbFrameError {
    /// Fewer than 24 bytes.
    TooShort,
    /// The magic does not match the command word.
    BadMagic,
}

/// Decode one header from the front of a byte run.
pub fn decode_header(bytes: &[u8]) -> Result<AdbHeader, AdbFrameError> {
    if bytes.len() < ADB_HEADER_LEN {
        return Err(AdbFrameError::TooShort);
    }
    let word = |i: usize| -> u32 {
        u32::from_le_bytes([
            bytes[i * 4],
            bytes[i * 4 + 1],
            bytes[i * 4 + 2],
            bytes[i * 4 + 3],
        ])
    };
    let header = AdbHeader {
        command: word(0),
        arg0: word(1),
        arg1: word(2),
        data_len: word(3),
        data_checksum: word(4),
        magic: word(5),
    };
    if header.magic != !header.command {
        return Err(AdbFrameError::BadMagic);
    }
    Ok(header)
}

/// The connect handshake header this flow sends
/// first: CNXN with the protocol version and the
/// max data size.
pub fn connect_handshake_header(banner: &str) -> AdbHeader {
    header_for(ADB_CNXN, ADB_VERSION, ADB_MAX_DATA, banner.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plan_prefers_the_reported_port() {
        let config = PrivilegeConfig::default();
        assert_eq!(plan(&config, 40217).port, 40217);
        assert_eq!(plan(&config, 0).port, config.adb_default_port);
        assert_eq!(plan(&config, 40217).timeout_ms, config.connect_timeout_ms);
        assert_eq!(plan(&config, 40217).host, "127.0.0.1");
    }

    #[test]
    fn the_checksum_is_the_plain_byte_sum() {
        assert_eq!(data_checksum(b""), 0);
        assert_eq!(data_checksum(b"abc"), 97 + 98 + 99);
    }

    #[test]
    fn a_header_round_trips_byte_for_byte() {
        let header = connect_handshake_header("host::features=shell_v2,cmd");
        let bytes = encode_header(&header);
        assert_eq!(bytes.len(), ADB_HEADER_LEN);
        assert_eq!(&bytes[0..4], b"CNXN");
        let back = decode_header(&bytes).expect("own header decodes");
        assert_eq!(back, header);
    }

    #[test]
    fn a_bad_magic_is_refused() {
        let header = connect_handshake_header("host::");
        let mut bytes = encode_header(&header);
        bytes[20] ^= 0xff;
        assert_eq!(decode_header(&bytes), Err(AdbFrameError::BadMagic));
        assert_eq!(decode_header(&bytes[..10]), Err(AdbFrameError::TooShort));
    }
}
