//! The browser window against a local server that behaves like a site with a
//! browser check in front of its files.
#![cfg(windows)]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use twb::net::Net;

/// Serves files only with the cookie that the check page hands out after
/// `delay` ms. With a long delay it stands for a person who has to answer.
fn server(delay: Arc<Mutex<u32>>, png: Vec<u8>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    // Cookies do not distinguish ports, so every server uses its own name.
    let name = format!("passed{}", l.local_addr().unwrap().port());
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (delay, png, name) = (delay.clone(), png.clone(), name.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let mut rd = BufReader::new(s.try_clone().unwrap());
                let (mut first, mut cookie) = (String::new(), false);
                rd.read_line(&mut first).unwrap_or(0);
                loop {
                    let mut h = String::new();
                    if rd.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    cookie |= h.to_ascii_lowercase().starts_with("cookie:") && h.contains(&format!("{name}=1"));
                }
                let (code, ct, body) = if first.contains("gone") {
                    ("404 Not Found", "text/html", b"<h1>gone</h1>".to_vec())
                } else if first.contains("missing") && cookie {
                    ("404 Not Found", "text/plain", b"no".to_vec())
                } else if cookie && first.contains(".png") {
                    ("200 OK", "image/png", png)
                } else if cookie {
                    ("200 OK", "application/json", br#"{"ok":true}"#.to_vec())
                } else {
                    let d = *delay.lock().unwrap();
                    let page = format!("<title>Just a moment</title><h2>Test check page</h2><script>setTimeout(()=>{{document.cookie='{name}=1;path=/';location.reload()}},{d})</script>");
                    ("403 Forbidden", "text/html", page.into_bytes())
                };
                let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(&body);
            });
        }
    });
    base
}

#[test]
fn browser_check() {
    std::env::set_var("TWB_EXE", env!("CARGO_BIN_EXE_tarkov-wiki-board"));
    std::env::set_var("TWB_QUIET", "1");
    std::env::set_var("TWB_POS", "-2189,-1340");
    let dir = std::env::temp_dir().join(format!("twb-check-{}", std::process::id()));
    let png: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();

    // A check that passes by itself: no window appears, the file is complete.
    let delay = Arc::new(Mutex::new(800));
    let base = server(delay.clone(), png.clone());
    let net = Net::new(&dir, false);
    let t = Instant::now();
    assert_eq!(net.image(&format!("{base}/a.png")).unwrap(), png);
    println!("first file after {} ms", t.elapsed().as_millis());
    assert!(!net.browser.visible.load(Ordering::Relaxed));

    // Many at once, now without any further check.
    let t = Instant::now();
    std::thread::scope(|s| {
        for i in 0..20 {
            let (net, base, png) = (&net, &base, &png);
            s.spawn(move || assert_eq!(&net.image(&format!("{base}/{i}.png")).unwrap(), png));
        }
    });
    println!("20 more in {} ms", t.elapsed().as_millis());
    assert_eq!(net.get(&format!("{base}/api")).unwrap(), br#"{"ok":true}"#);
    assert_eq!(net.get(&format!("{base}/missing.png")).unwrap_err(), "not found on the wiki");
    // Addresses opened directly: neither a missing file nor a dead server may
    // be mistaken for a check.
    let other = server(delay.clone(), png.clone());
    assert_eq!(net.get(&format!("{other}/gone.png")).unwrap_err(), "not found on the wiki");
    assert_eq!(net.get("http://127.0.0.1:9/x.png").unwrap_err(), "no connection to the wiki");
    assert!(!net.browser.visible.load(Ordering::Relaxed));
    // From the disk, without asking again.
    assert_eq!(net.image(&format!("{base}/a.png")).unwrap(), png);

    // A check somebody has to answer: the window appears and goes away again.
    let slow = server(Arc::new(Mutex::new(8000)), png.clone());
    std::thread::scope(|s| {
        let job = s.spawn(|| net.get(&format!("{slow}/b.png")));
        let t = Instant::now();
        while !net.browser.visible.load(Ordering::Relaxed) {
            assert!(t.elapsed() < Duration::from_secs(12), "the window did not appear");
            std::thread::sleep(Duration::from_millis(50));
        }
        println!("window visible after {} ms", t.elapsed().as_millis());
        assert_eq!(job.join().unwrap().unwrap(), png);
    });
    std::thread::sleep(Duration::from_millis(300));
    assert!(!net.browser.visible.load(Ordering::Relaxed), "the window stays open");

    // Closing the window pauses instead of asking again and again.
    let never = server(Arc::new(Mutex::new(600_000)), png.clone());
    std::thread::scope(|s| {
        let job = s.spawn(|| net.get(&format!("{never}/c.png")));
        let t = Instant::now();
        while !net.browser.visible.load(Ordering::Relaxed) {
            assert!(t.elapsed() < Duration::from_secs(12));
            std::thread::sleep(Duration::from_millis(50));
        }
        let h = twb::win::find(twb::browser::TITLE_CHECK, false).unwrap();
        // SAFETY: posts a message to the window this test has opened itself.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(h as _, windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE, 0, 0) };
        assert_eq!(job.join().unwrap().unwrap_err(), "paused");
    });
    assert!(net.browser.paused.load(Ordering::Relaxed));
    assert_eq!(net.get(&format!("{never}/d.png")).unwrap_err(), "paused");
    net.browser.paused.store(false, Ordering::Relaxed);
    assert_eq!(net.get(&format!("{base}/again.png")).unwrap(), png);
    drop(net);
    std::thread::sleep(Duration::from_millis(300));
    let _ = std::fs::remove_dir_all(&dir);
}
