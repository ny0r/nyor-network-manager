use reqwest::{blocking::Client, redirect::Policy, Url};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
        mpsc::{channel, Receiver},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Default)]
pub struct Control {
    pub paused: AtomicBool,
    pub stop: AtomicBool,
    pub bytes: AtomicU64,
    pub size: AtomicU64,
    pub cap: AtomicU32,
}
pub struct Job {
    pub ctrl: Arc<Control>,
    pub result: Receiver<String>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.ctrl.stop.store(true, Relaxed)
    }
}
impl Job {
    pub fn start(input: String, cap: u32) -> Self {
        let ctrl = Arc::new(Control::default());
        ctrl.cap.store(cap, Relaxed);
        let c = ctrl.clone();
        let (tx, result) = channel();
        thread::spawn(move || {
            let message = fetch(&input, &c).unwrap_or_else(|e| format!("Stopped · {e}"));
            let _ = tx.send(message);
        });
        Self { ctrl, result }
    }
}
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn parse(input: &str) -> Result<Url> {
    let url = Url::parse(input.trim())?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.host_str().is_none()
    {
        return Err("Use a direct HTTPS link without credentials".into());
    }
    Ok(url)
}
fn fetch(input: &str, c: &Control) -> Result<String> {
    let url = parse(input)?;
    let ext = nyor::policy::extension(url.path())
        .ok_or("File type unavailable during security review")?;
    wait(c, 0)?;
    let mut r = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(3600))
        .connect_timeout(Duration::from_secs(12))
        .build()?
        .get(url)
        .send()
        .map_err(|e| e.without_url())?;
    if r.status() != reqwest::StatusCode::OK {
        return Err(format!("HTTP {} · Direct links only", r.status()).into());
    }
    let size = r.content_length();
    if size.is_some_and(|n| n > nyor::policy::MAX_BYTES) {
        return Err("File exceeds 2 GiB".into());
    }
    let mut header = Vec::with_capacity(512);
    (&mut r)
        .take(512)
        .read_to_end(&mut header)
        .map_err(|_| "Could not read file header")?;
    if !nyor::policy::matches_header(&ext, &header) {
        return Err("File header does not match the requested format".into());
    }
    let mut body = header.as_slice().chain(r);
    c.size.store(size.unwrap_or(0), Relaxed);
    let dir = dirs::download_dir().ok_or("Downloads folder unavailable")?;
    let name = format!(
        "NYOR-{}.{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
        ext
    );
    let part = dir.join(format!("{name}.part"));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&part)?;
    let res = (|| -> Result<String> {
        let mut zone = part.as_os_str().to_os_string();
        zone.push(":Zone.Identifier");
        File::create(zone)?.write_all(b"[ZoneTransfer]\r\nZoneId=3\r\n")?;
        let mut buf = [0; 16384];
        loop {
            wait(c, 0)?;
            let n = body.read(&mut buf).map_err(|_| "Transfer interrupted")?;
            if !nyor::policy::check_size(c.bytes.load(Relaxed), n as u64) {
                return Err("File exceeds 2 GiB".into());
            }
            if n == 0 {
                break;
            }
            wait(c, n)?;
            file.write_all(&buf[..n])?;
            c.bytes.fetch_add(n as u64, Relaxed);
        }
        file.sync_all()?;
        drop(file);
        wait(c, 0)?;
        if size.is_some_and(|len| len != c.bytes.load(Relaxed)) {
            return Err("Incomplete download".into());
        }
        // NTFS hard links preserve the origin stream and never overwrite an existing file.
        fs::hard_link(&part, dir.join(&name))?;
        Ok(format!("Saved in Downloads · {name}"))
    })();
    fs::remove_file(&part)?;
    res
}
fn wait(c: &Control, n: usize) -> Result<()> {
    let start = Instant::now();
    loop {
        if c.stop.load(Relaxed) {
            return Err("Cancelled".into());
        }
        if c.paused.load(Relaxed) {
            thread::sleep(Duration::from_millis(40));
            continue;
        }
        let left = nyor::cost(n, c.cap.load(Relaxed)).saturating_sub(start.elapsed());
        if left.is_zero() {
            return Ok(());
        }
        thread::sleep(left.min(Duration::from_millis(25)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_links() {
        assert!(parse("http://example.com").is_err());
        assert!(parse("https://me:pass@example.com").is_err());
        assert!(parse("https://example.com/doc.pdf").is_ok())
    }
    #[test]
    fn cancellation() {
        let c = Control::default();
        c.paused.store(true, Relaxed);
        c.stop.store(true, Relaxed);
        assert!(wait(&c, 123).is_err())
    }
}
