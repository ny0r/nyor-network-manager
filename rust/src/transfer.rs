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

/// URLs never leave memory except for the requested HTTPS transfer.
pub struct Item {
    pub label: String,
    link: String,
}
#[derive(Default)]
pub struct Queue {
    pub waiting: std::collections::VecDeque<Item>,
    pub active: Option<String>,
    pub held: bool,
}
impl Queue {
    pub fn add(&mut self, input: &str) -> Result<()> {
        if self.waiting.len() >= 20 {
            return Err("Queue full · 20 waiting files".into());
        }
        if input.len() > 8192 {
            return Err("Link too long".into());
        }
        let mut url = parse(input)?;
        url.set_fragment(None);
        let ext = nyor::policy::extension(url.path()).ok_or("Unsupported file type")?;
        let link = url.to_string();
        if self.waiting.iter().any(|v| v.link == link) {
            return Err("Already queued".into());
        }
        let label = format!(
            "{}   ·   {}",
            url.host_str().unwrap_or_default(),
            ext.to_ascii_uppercase()
        );
        self.waiting.push_back(Item { label, link });
        Ok(())
    }
    pub fn take_next(&mut self) -> Option<String> {
        if self.held || self.active.is_some() {
            return None;
        }
        let item = self.waiting.pop_front()?;
        self.active = Some(item.label);
        Some(item.link)
    }
    pub fn finish(&mut self) {
        self.active = None
    }
}
#[cfg(test)]
mod queue_tests {
    use super::*;
    #[test]
    fn sequence() {
        let mut q = Queue::default();
        q.add("https://example.com/test.pdf?key=private").unwrap();
        assert!(!q.waiting[0].label.contains("private"));
        assert!(q
            .add("https://example.com/test.pdf?key=private#part")
            .is_err());
        q.add("https://example.com/x.jpg").unwrap();
        q.waiting.swap(0, 1);
        q.held = true;
        assert!(q.take_next().is_none());
        q.held = false;
        assert!(q.take_next().unwrap().ends_with("jpg"));
        assert!(q.take_next().is_none());
        q.finish();
        assert!(q.take_next().unwrap().ends_with("private"));
        q.finish();
        assert!(q.take_next().is_none());
    }
    #[test]
    fn guards() {
        let mut q = Queue::default();
        for s in [
            "http://example.com/f.png",
            "https://x:y@example.com/f.pdf",
            "https://example.com/z.exe",
        ] {
            assert!(q.add(s).is_err())
        }
        for n in 0..20 {
            q.add(&format!("https://example.com/{n}.png")).unwrap()
        }
        assert!(q.add("https://example.com/21.png").is_err());
    }
}
