//! Access to the wiki: plain requests first, the embedded browser where the
//! site insists on one, and a copy of everything on disk.

use crate::browser::Browser;
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const AGENT: &str = "wiki-viewer/1.0";
const MAX_BODY: u64 = 200 * 1024 * 1024;

pub struct Net {
    dir: PathBuf,
    offline: bool,
    agent: ureq::Agent,
    pub browser: Browser,
    /// Hosts that answered with a browser check.
    checked: Mutex<HashSet<String>>,
}

fn host(url: &str) -> String {
    url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("").to_owned()
}

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Writes completely or not at all.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", hash(&format!("{:?}", std::thread::current().id())) % 100_000));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

impl Net {
    pub fn new(dir: &Path, offline: bool) -> Arc<Self> {
        let _ = std::fs::create_dir_all(dir.join("cache/pages"));
        let _ = std::fs::create_dir_all(dir.join("cache/images"));
        Arc::new(Self {
            dir: dir.to_owned(),
            offline,
            agent: ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout(Duration::from_secs(90)).build(),
            browser: Browser::new(dir.join("browser")),
            checked: Mutex::new(HashSet::new()),
        })
    }

    pub fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        if self.offline {
            return Err("offline".into());
        }
        let host = host(url);
        let known = self.checked.lock().is_ok_and(|c| c.contains(&host));
        if !known {
            let html = |r: &ureq::Response| r.content_type().contains("html");
            match self.agent.get(url).set("User-Agent", AGENT).call() {
                Ok(r) if !html(&r) => {
                    let mut v = vec![];
                    r.into_reader().take(MAX_BODY).read_to_end(&mut v).map_err(|e| format!("connection lost: {e}"))?;
                    return Ok(v);
                }
                Ok(_) => {}
                Err(ureq::Error::Status(403 | 503, r)) if html(&r) || r.header("cf-mitigated").is_some() => {}
                Err(ureq::Error::Status(404, _)) => return Err("not found on the wiki".into()),
                Err(ureq::Error::Status(429, _)) => return Err("the wiki asks to slow down, please try again in a moment".into()),
                Err(ureq::Error::Status(c, _)) => return Err(format!("the wiki answered with error {c}")),
                Err(_) => return Err("no connection to the wiki".into()),
            }
            if let Ok(mut c) = self.checked.lock() {
                c.insert(host);
            }
        }
        self.browser.get(url)
    }

    fn page_file(&self, title: &str) -> PathBuf {
        let name: String = title.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).take(80).collect();
        self.dir.join(format!("cache/pages/{name}-{:016x}.json", hash(title)))
    }

    /// Fresh page if possible, otherwise the copy from last time.
    /// The flag tells whether it is only the copy.
    pub fn page(&self, title: &str) -> Result<(Vec<u8>, bool), String> {
        let file = self.page_file(title);
        match self.get(&crate::wiki::page_url(title)) {
            Ok(v) => {
                if v.windows(8).take(400).any(|w| w == b"\"parse\":") {
                    let _ = write_atomic(&file, &v);
                }
                Ok((v, false))
            }
            Err(e) => std::fs::read(&file).map(|v| (v, true)).map_err(|_| e),
        }
    }

    /// Any other answer of the wiki, kept under a name of its own.
    pub fn kept(&self, name: &str, url: &str) -> Result<Vec<u8>, String> {
        match self.get(url) {
            Ok(v) => {
                if v.windows(8).take(400).any(|w| w == b"\"query\":") {
                    self.store_page(name, &v);
                }
                Ok(v)
            }
            Err(e) => self.cached_page(name).ok_or(e),
        }
    }

    pub fn cached_page(&self, title: &str) -> Option<Vec<u8>> {
        std::fs::read(self.page_file(title)).ok()
    }

    pub fn store_page(&self, title: &str, data: &[u8]) {
        let _ = write_atomic(&self.page_file(title), data);
    }

    pub fn image_file(&self, url: &str) -> PathBuf {
        self.dir.join(format!("cache/images/{:016x}.img", hash(url)))
    }

    pub fn image(&self, url: &str) -> Result<Vec<u8>, String> {
        let file = self.image_file(url);
        if let Ok(v) = std::fs::read(&file) {
            if !v.is_empty() {
                return Ok(v);
            }
        }
        let v = self.get(url)?;
        let _ = write_atomic(&file, &v);
        Ok(v)
    }
}
