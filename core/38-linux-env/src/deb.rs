//! The .deb container: an ar archive holding
//! debian-binary, control.tar.*, and the data.tar.*
//! member this crate unpacks. The ar reader is
//! hand-rolled: the format is a fixed 60-byte header
//! per member, and hand-rolling keeps the member
//! bytes in memory (a .deb is tens of MB at most) with
//! no extra dependency.
//!
//! Member names in a .deb are short (debian-binary,
//! control.tar.xz, data.tar.xz); the GNU long-name
//! string table is still honored so an unusual member
//! name can never be misread.

/// Read the data.tar.* member out of a .deb's bytes.
/// Returns the member name (its suffix names the
/// compression) and the member bytes.
pub fn read_data_member(deb: &[u8]) -> Result<(String, Vec<u8>), String> {
    if deb.len() < 8 || &deb[0..8] != b"!<arch>\n" {
        return Err("Not a .deb (ar) archive".to_owned());
    }
    let mut offset = 8usize;
    let mut string_table: Vec<u8> = Vec::new();
    while offset + 60 <= deb.len() {
        let header = &deb[offset..offset + 60];
        if &header[58..60] != b"`\n" {
            return Err("Corrupt .deb: a member header is malformed".to_owned());
        }
        let raw_name = String::from_utf8_lossy(&header[0..16]).trim().to_owned();
        let size: usize = String::from_utf8_lossy(&header[48..58])
            .trim()
            .parse()
            .map_err(|_| "Corrupt .deb: a member size is not a number".to_owned())?;
        let data_start = offset + 60;
        let data_end = data_start + size;
        if data_end > deb.len() {
            return Err("Corrupt .deb: a member runs past the file".to_owned());
        }
        let data = &deb[data_start..data_end];
        if raw_name == "//" {
            string_table = data.to_vec();
        } else {
            let name = resolve_name(&raw_name, &string_table);
            if name.starts_with("data.tar") {
                return Ok((name, data.to_vec()));
            }
        }
        offset = data_start + size + (size % 2);
    }
    Err("No data archive in the .deb".to_owned())
}

/// Resolve one member name: GNU long names ride the
/// string table as "/<offset>", and short names often
/// carry a trailing slash.
fn resolve_name(raw: &str, string_table: &[u8]) -> String {
    if let Some(offset_text) = raw.strip_prefix('/') {
        if let Ok(offset) = offset_text.trim().parse::<usize>() {
            let tail = &string_table[offset.min(string_table.len())..];
            let end = tail
                .iter()
                .position(|b| *b == b'\n' || *b == 0)
                .unwrap_or(tail.len());
            let name = String::from_utf8_lossy(&tail[..end]).into_owned();
            return name.trim_end_matches('/').to_owned();
        }
    }
    raw.trim_end_matches('/').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(name: &str, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut header = format!("{name:<16}").into_bytes();
        header.extend(format!("{:<12}", 0).bytes());
        header.extend(format!("{:<6}", 0).bytes());
        header.extend(format!("{:<6}", 0).bytes());
        header.extend(format!("{:<8}", 0o100644).bytes());
        header.extend(format!("{:<10}", data.len()).bytes());
        header.extend(b"`\n");
        out.extend(header);
        out.extend(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
        out
    }

    #[test]
    fn reads_the_data_member() {
        let mut deb = b"!<arch>\n".to_vec();
        deb.extend(member("debian-binary", b"2.0\n"));
        deb.extend(member("control.tar.xz", b"ctrl"));
        deb.extend(member("data.tar.xz", b"payload!"));
        let (name, data) = read_data_member(&deb).unwrap();
        assert_eq!(name, "data.tar.xz");
        assert_eq!(data, b"payload!");
    }

    #[test]
    fn rejects_non_debs_and_missing_data() {
        assert!(read_data_member(b"nope").is_err());
        let mut deb = b"!<arch>\n".to_vec();
        deb.extend(member("debian-binary", b"2.0\n"));
        assert!(read_data_member(&deb).is_err());
    }
}
