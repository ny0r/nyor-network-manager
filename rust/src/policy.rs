// A format check rejects obvious mismatches. It cannot establish content safety.
pub const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub fn check_size(received: u64, more: u64) -> bool {
    received.checked_add(more).is_some_and(|n| n <= MAX_BYTES)
}
pub fn extension(path: &str) -> Option<String> {
    let (stem, ext) = path.rsplit('/').next()?.rsplit_once('.')?;
    if stem.is_empty() {
        return None;
    }
    let ext = ext.to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "pdf" | "jpg" | "jpeg" | "png" | "mp4" | "mp3" | "webp" | "txt" | "csv"
    )
    .then_some(ext)
}
pub fn matches_header(ext: &str, b: &[u8]) -> bool {
    if b.is_empty()
        || b.starts_with(b"MZ")
        || b.starts_with(b"PK\x03\x04")
        || b.starts_with(b"\x7fELF")
    {
        return false;
    }
    match ext {
        "pdf" => b.starts_with(b"%PDF-"),
        "jpg" | "jpeg" => b.starts_with(&[255, 216, 255]),
        "png" => b.starts_with(b"\x89PNG\r\n\x1a\n"),
        "webp" => b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP"),
        "mp4" => b.get(4..8) == Some(b"ftyp"),
        "mp3" => b.starts_with(b"ID3") || b.len() > 1 && b[0] == 255 && b[1] & 0xe0 == 0xe0,
        "txt" | "csv" => {
            if b.contains(&0) {
                return false;
            }
            let s = match std::str::from_utf8(b) {
                Ok(s) => s,
                Err(e) if e.error_len().is_none() => {
                    std::str::from_utf8(&b[..e.valid_up_to()]).unwrap_or("")
                }
                _ => return false,
            };
            let first = s
                .trim_start_matches('\u{feff}')
                .trim_start()
                .to_ascii_lowercase();
            !s.is_empty()
                && !["<!doctype html", "<html", "<script"]
                    .iter()
                    .any(|v| first.starts_with(v))
        }
        _ => false,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowlist() {
        assert_eq!(extension("/a.B.JpG").as_deref(), Some("jpg"));
        for p in ["/x.pdf.exe", "/a.zip", "/.txt", "/a.", "/a.pdf/next"] {
            assert!(extension(p).is_none());
        }
    }
    #[test]
    fn formats() {
        for (ext, data) in [
            ("pdf", b"%PDF-1.4".as_slice()),
            ("png", b"\x89PNG\r\n\x1a\n"),
            ("jpg", &[255, 216, 255]),
            ("webp", b"RIFFxxxxWEBP"),
            ("mp4", b"xxxxftyp"),
            ("mp3", b"ID3"),
            ("csv", b"name,value"),
            ("txt", b"hello"),
        ] {
            assert!(matches_header(ext, data));
            for bad in [b"MZ".as_slice(), b"PK\x03\x04", b"\x7fELF", b"", b" <HTML>"] {
                assert!(!matches_header(ext, bad));
            }
        }
    }
    #[test]
    fn lengths() {
        assert!(check_size(MAX_BYTES - 1, 1));
        assert!(!check_size(MAX_BYTES, 1));
        assert!(!check_size(u64::MAX, 2));
    }
}
