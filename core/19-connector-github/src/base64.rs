//! A small standard base64 codec.
//!
//! GitHub returns file contents base64 encoded, wrapped with
//! newlines, and the Contents API takes file contents base64
//! encoded on the way in. That is all this codec has to
//! handle, so the crate does not need a dependency for it.

/// Encode bytes as standard base64, with padding and no
/// line wrapping.
pub(crate) fn encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let first = u32::from(chunk[0]) << 16;
        let second = u32::from(*chunk.get(1).unwrap_or(&0)) << 8;
        let third = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = first | second | third;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(n >> 6) as usize & 63] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[n as usize & 63] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Decode standard base64, ignoring whitespace.
/// Returns None when the input holds a character outside the
/// base64 alphabet or the padding is misplaced.
pub(crate) fn decode(input: &str) -> Option<Vec<u8>> {
    let mut values: Vec<u8> = Vec::new();
    let mut padding = 0usize;
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' => values.push(byte - b'A'),
            b'a'..=b'z' => values.push(byte - b'a' + 26),
            b'0'..=b'9' => values.push(byte - b'0' + 52),
            b'+' => values.push(62),
            b'/' => values.push(63),
            b'=' => {
                padding += 1;
                values.push(0);
            }
            b' ' | b'\n' | b'\r' | b'\t' => {}
            _ => return None,
        }
    }
    if values.is_empty() || !values.len().is_multiple_of(4) || padding > 2 {
        return None;
    }
    let mut out = Vec::with_capacity(values.len() / 4 * 3);
    for chunk in values.chunks(4) {
        let n = ((chunk[0] as u32) << 18)
            | ((chunk[1] as u32) << 12)
            | ((chunk[2] as u32) << 6)
            | chunk[3] as u32;
        out.push((n >> 16) as u8);
        out.push((n >> 8) as u8);
        out.push(n as u8);
    }
    out.truncate(out.len() - padding);
    Some(out)
}
