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
    pub retries: AtomicU32,
    pub paused: AtomicBool,
    pub latency_hold: AtomicBool,
    pub stop: AtomicBool,
    pub bytes: AtomicU64,
    pub size: AtomicU64,
    pub cap: AtomicU32,
}
impl Control {
    fn held(&self) -> bool {
        self.paused.load(Relaxed) || self.latency_hold.load(Relaxed)
    }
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
fn validator(headers: &reqwest::header::HeaderMap) -> Option<&str> {
    let tag = headers.get(reqwest::header::ETAG)?.to_str().ok()?;
    let opaque = tag.strip_prefix('"')?.strip_suffix('"')?;
    (opaque.bytes().all(|b| b >= 33 && b != 34 && b < 127)
        && headers.get_all(reqwest::header::ETAG).iter().count() == 1
        && !headers.contains_key(reqwest::header::CONTENT_ENCODING))
    .then_some(tag)
}
fn valid_part(
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
    tag: &str,
    offset: u64,
    total: u64,
    length: Option<u64>,
) -> bool {
    use reqwest::header::CONTENT_RANGE;
    status == reqwest::StatusCode::PARTIAL_CONTENT
        && offset > 0
        && offset < total
        && length == Some(total - offset)
        && validator(headers) == Some(tag)
        && headers.get_all(CONTENT_RANGE).iter().count() == 1
        && headers.get(CONTENT_RANGE).and_then(|v| v.to_str().ok())
            == Some(format!("bytes {offset}-{}/{total}", total - 1).as_str())
}
fn recover(
    client: &Client,
    url: &Url,
    c: &Control,
    tag: Option<&str>,
    size: Option<u64>,
) -> Result<reqwest::blocking::Response> {
    use reqwest::header::{ACCEPT_ENCODING, IF_RANGE, RANGE};
    let offset = c.bytes.load(Relaxed);
    let (Some(tag), Some(total)) = (tag, size) else {
        return Err("Cannot verify partial file · retry from start".into());
    };
    if offset == 0 || offset >= total {
        return Err("Transfer interrupted".into());
    }
    while c.retries.load(Relaxed) < 2 {
        let attempt = c.retries.fetch_add(1, Relaxed) + 1;
        for _ in 0..attempt * 10 {
            ready(c)?;
            thread::sleep(Duration::from_millis(100));
        }
        ready(c)?;
        let Ok(r) = client
            .get(url.clone())
            .header(ACCEPT_ENCODING, "identity")
            .header(RANGE, format!("bytes={offset}-"))
            .header(IF_RANGE, tag)
            .send()
        else {
            continue;
        };
        if !valid_part(
            r.status(),
            r.headers(),
            tag,
            offset,
            total,
            r.content_length(),
        ) {
            return Err("Server did not confirm the same file and range · retry from start".into());
        }
        return Ok(r);
    }
    Err("Recovery attempts exhausted · retry from start".into())
}
fn fetch(input: &str, c: &Control) -> Result<String> {
    let url = parse(input)?;

    ready(c)?;
    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(3600))
        .connect_timeout(Duration::from_secs(12))
        .build()?;
    let dir = dirs::download_dir().ok_or("Downloads folder unavailable")?;
    download(client, url, c, &dir)
}
fn download(client: Client, url: Url, c: &Control, dir: &std::path::Path) -> Result<String> {
    let ext = nyor::policy::extension(url.path())
        .ok_or("File type unavailable during security review")?;
    let mut r = client
        .get(url.clone())
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .send()
        .map_err(|e| e.without_url())?;
    if r.status() != reqwest::StatusCode::OK {
        return Err(format!("HTTP {} · Direct links only", r.status()).into());
    }
    let tag = validator(r.headers()).map(str::to_owned);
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
    let mut body: Box<dyn Read + '_> = Box::new(header.as_slice().chain(r));
    c.size.store(size.unwrap_or(0), Relaxed);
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
        let mut pace = Pace::default();
        loop {
            ready(c)?;
            let received = c.bytes.load(Relaxed);
            let n = match body.read(&mut buf) {
                Ok(0) if size.is_none_or(|len| received == len) => break,
                Ok(n) if n > 0 => n,
                _ => {
                    pace = Pace::default();
                    body = Box::new(recover(&client, &url, c, tag.as_deref(), size)?);
                    continue;
                }
            };
            if size.is_some_and(|len| received + n as u64 > len) {
                return Err("Unexpected extra bytes".into());
            }
            if !nyor::policy::check_size(c.bytes.load(Relaxed), n as u64) {
                return Err("File exceeds 2 GiB".into());
            }

            pace.wait(c, n)?;
            file.write_all(&buf[..n])?;
            c.bytes.fetch_add(n as u64, Relaxed);
        }
        file.sync_all()?;
        drop(file);
        ready(c)?;
        if size.is_some_and(|len| len != c.bytes.load(Relaxed)) {
            return Err("Incomplete download".into());
        }
        // NTFS hard links preserve the origin stream and never overwrite an existing file.
        fs::hard_link(&part, dir.join(&name))?;
        Ok(format!("Saved in Downloads · {name}"))
    })();
    // Best-effort cleanup. A failed removal must not replace the transfer result,
    // or a saved file would be reported as failed and a real error would be hidden.
    let _ = fs::remove_file(&part);
    res
}
fn ready(c: &Control) -> Result<()> {
    loop {
        if c.stop.load(Relaxed) {
            return Err("Cancelled".into());
        }
        if !c.held() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(40));
    }
}

// Carry short scheduler overruns across writes. Never build up a large burst
// allowance while the network is stalled or the user has paused a transfer.
#[derive(Default)]
struct Pace {
    schedule: Option<(u32, Instant)>,
}
impl Pace {
    fn wait(&mut self, c: &Control, n: usize) -> Result<()> {
        loop {
            if c.held() {
                self.schedule = None;
            }
            ready(c)?;
            let cap = c.cap.load(Relaxed);
            if cap == 0 {
                self.schedule = None;
                return Ok(());
            }
            let now = Instant::now();
            let base = self
                .schedule
                .filter(|(rate, t)| {
                    *rate == cap && now.saturating_duration_since(*t) <= Duration::from_millis(30)
                })
                .map_or(now, |(_, t)| t);
            let deadline = base + nyor::cost(n, cap);
            while c.cap.load(Relaxed) == cap && !c.held() {
                if c.stop.load(Relaxed) {
                    return Err("Cancelled".into());
                }
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    self.schedule = Some((cap, deadline));
                    return Ok(());
                }
                thread::sleep(left.min(Duration::from_millis(25)));
            }
            self.schedule = None;
        }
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
        assert!(Pace::default().wait(&c, 123).is_err())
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

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use reqwest::{header::*, StatusCode};
    #[test]
    fn require_same_object_and_exact_range() {
        let mut h = HeaderMap::new();
        h.insert(ETAG, HeaderValue::from_static("\"abc\""));
        h.insert(
            CONTENT_RANGE,
            HeaderValue::from_static("bytes 512-999/1000"),
        );
        let valid = |h: &HeaderMap| {
            valid_part(
                StatusCode::PARTIAL_CONTENT,
                h,
                "\"abc\"",
                512,
                1000,
                Some(488),
            )
        };
        assert!(valid(&h));
        assert!(!valid_part(
            StatusCode::OK,
            &h,
            "\"abc\"",
            512,
            1000,
            Some(488)
        ));
        assert!(!valid_part(
            StatusCode::PARTIAL_CONTENT,
            &h,
            "\"abc\"",
            512,
            1000,
            Some(487)
        ));
        for v in [
            "bytes 511-999/1000",
            "bytes 512-999/*",
            "bytes 512-998/1000",
        ] {
            let mut wrong = h.clone();
            wrong.insert(CONTENT_RANGE, v.parse().unwrap());
            assert!(!valid(&wrong));
        }
        for v in ["W/\"abc\"", "\"other\"", "abc"] {
            h.insert(ETAG, v.parse().unwrap());
            assert!(!valid(&h));
        }
        h.insert(ETAG, HeaderValue::from_static("\"abc\""));
        h.insert(CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        assert!(!valid(&h));
    }
}
#[cfg(test)]
#[test]
fn range_request_roundtrip_on_loopback() {
    // Test-only HTTP fixture. The user-facing parser still rejects HTTP.
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!(
        "http://{}/fixture.txt",
        socket.local_addr().unwrap()
    ))
    .unwrap();
    let worker = thread::spawn(move || {
        use std::io::{BufRead, BufReader};
        let (mut stream, _) = socket.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        let lines: Vec<_> = BufReader::new(&stream)
            .lines()
            .map(|l| l.unwrap().to_lowercase())
            .take_while(|l| !l.is_empty())
            .collect();
        assert!(lines.contains(&"range: bytes=512-".to_owned()));
        assert!(lines.contains(&"if-range: \"abc\"".to_owned()));
        stream.write_all(b"HTTP/1.1 206 Partial Content\r\nETag: \"abc\"\r\nContent-Length: 3\r\nContent-Range: bytes 512-514/515\r\nConnection: close\r\n\r\nend").unwrap();
    });
    let c = Control::default();
    c.bytes.store(512, Relaxed);
    let client = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let r = recover(&client, &url, &c, Some("\"abc\""), Some(515)).unwrap();
    assert_eq!(r.bytes().unwrap().as_ref(), b"end");
    worker.join().unwrap();
    assert_eq!(c.retries.load(Relaxed), 1);
    c.stop.store(true, Relaxed);
    assert!(recover(&client, &url, &c, Some("\"abc\""), Some(515)).is_err());
}

#[cfg(test)]
mod integration {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
    };
    fn fixture(changed: bool) {
        let dir = tempfile::tempdir().unwrap();
        let c = Arc::new(Control::default());
        c.cap
            .store(nyor::limit(nyor::Mode::Auto, true, 20), Relaxed);
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!(
            "http://{}/fixture.txt",
            socket.local_addr().unwrap()
        ))
        .unwrap();
        let ctrl = c.clone();
        let split = if changed { 65536 } else { 4_000_000 };
        let total = 2 * split;
        let worker = thread::spawn(move || {
            let mut started = Instant::now();
            for index in 0..2 {
                let (mut stream, _) = socket.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                stream
                    .set_write_timeout(Some(Duration::from_secs(15)))
                    .unwrap();
                let headers: Vec<_> = BufReader::new(&stream)
                    .lines()
                    .map(|l| l.unwrap().to_lowercase())
                    .take_while(|l| !l.is_empty())
                    .collect();
                if index == 0 {
                    started = Instant::now();
                    write!(stream,"HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nETag: \"original\"\r\nConnection: close\r\n\r\n").unwrap();
                    stream.write_all(&vec![b'a'; split]).unwrap();
                    // Deliberately close the connection with the second half missing.
                    drop(stream);
                    let timeout = Instant::now() + Duration::from_secs(15);
                    while ctrl.retries.load(Relaxed) == 0 {
                        assert!(Instant::now() < timeout);
                        thread::sleep(Duration::from_millis(2));
                    }
                    let speed = split as f64 * 8.0 / started.elapsed().as_secs_f64() / 1e6;
                    assert!(speed <= 20.5, "Cap exceeded: {speed}");
                    println!("Capped local transfer {speed:.2} Mbps");
                    ctrl.cap
                        .store(nyor::limit(nyor::Mode::Auto, false, 20), Relaxed);
                } else {
                    assert!(headers.contains(&format!("range: bytes={split}-")));
                    assert!(headers.contains(&"if-range: \"original\"".to_owned()));
                    let etag = if changed { "different" } else { "original" };
                    started = Instant::now();
                    write!(stream,"HTTP/1.1 206 Partial Content\r\nContent-Length: {split}\r\nContent-Range: bytes {split}-{}/{total}\r\nETag: \"{etag}\"\r\nConnection: close\r\n\r\n",total-1).unwrap();
                    if !changed {
                        stream.write_all(&vec![b'b'; split]).unwrap();
                    }
                }
            }
            started
        });
        let client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap();
        let result = download(client, url, &c, dir.path());
        let finished = Instant::now();
        let files: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        if changed {
            assert!(result.unwrap_err().to_string().contains("same file"));
            assert!(files.is_empty());
            worker.join().unwrap();
            return;
        }
        result.unwrap();
        let start = worker.join().unwrap();
        println!(
            "Uncapped local transfer {:.2} Mbps",
            split as f64 * 8.0 / finished.duration_since(start).as_secs_f64() / 1e6
        );
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].extension().unwrap(), "txt");
        let data = fs::read(&files[0]).unwrap();
        assert_eq!(data.len(), total);
        assert!(data[..split].iter().all(|v| *v == b'a'));
        assert!(data[split..].iter().all(|v| *v == b'b'));
        let mut zone = files[0].as_os_str().to_owned();
        zone.push(":Zone.Identifier");
        assert!(fs::read_to_string(zone).unwrap().contains("ZoneId=3"));
        assert_eq!(c.retries.load(Relaxed), 1);
        assert_eq!(c.cap.load(Relaxed), 0);
    }
    #[test]
    fn interrupted_file_recovers_with_origin() {
        fixture(false)
    }
    #[test]
    fn changed_file_is_removed() {
        fixture(true)
    }
}

#[cfg(test)]
#[test]
fn automatic_release_respects_manual_pause() {
    let c = Arc::new(Control::default());
    c.paused.store(true, Relaxed);
    c.latency_hold.store(true, Relaxed);
    let child = c.clone();
    let (tx, rx) = channel();
    let task = thread::spawn(move || tx.send(ready(&child).is_ok()).unwrap());
    c.latency_hold.store(false, Relaxed);
    assert!(c.held());
    assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
    c.paused.store(false, Relaxed);
    assert!(rx.recv_timeout(Duration::from_secs(3)).unwrap());
    task.join().unwrap();
    c.latency_hold.store(true, Relaxed);
    c.stop.store(true, Relaxed);
    assert!(ready(&c).is_err());
}
