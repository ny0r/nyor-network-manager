use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    time::Duration,
};
pub fn fps(header: &str, rows: &str) -> Option<f64> {
    let col = header.split(',').position(|s| {
        matches!(
            s.trim().trim_matches('"'),
            "FrameTime" | "MsBetweenPresents"
        )
    })?;
    let mut sum = 0.;
    let mut count = 0;
    for row in rows.lines().rev().take(120) {
        let Some(ms) = row
            .split(',')
            .nth(col)
            .and_then(|v| v.trim().parse::<f64>().ok())
        else {
            continue;
        };
        if ms.is_finite() && ms > 0. {
            sum += ms;
            count += 1
        }
    }
    (count >= 2).then(|| 1000. * count as f64 / sum)
}
pub fn read(path: &Path) -> Option<f64> {
    let mut f = File::open(path).ok()?;
    let meta = f.metadata().ok()?;
    if !meta.is_file() || meta.modified().ok()?.elapsed().ok()? > Duration::from_secs(5) {
        return None;
    }
    let mut head = [0; 8192];
    let n = f.read(&mut head).ok()?;
    let first = std::str::from_utf8(&head[..n]).ok()?.lines().next()?;
    let offset = meta.len().saturating_sub(65536);
    f.seek(SeekFrom::Start(offset)).ok()?;
    let mut tail = String::new();
    f.take(65536).read_to_string(&mut tail).ok()?;
    let rows = tail.split_once('\n')?.1.rsplit_once('\n')?.0;
    fps(first, rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_time() {
        assert_eq!(fps("Process,FrameTime", "a,10\na,30\na,NaN"), Some(50.));
        assert_eq!(fps("MsBetweenPresents", "0\n-1"), None);
        assert_eq!(fps("other", "10\n10"), None);
    }
    #[test]
    fn partial() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("test.csv");
        std::fs::write(&p, "FrameTime\n20\n20\n1").unwrap();
        assert_eq!(read(&p), Some(50.));
    }
}
