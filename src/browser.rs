//! The embedded browser (WebView2).
//!
//! The wiki sometimes wants to see a real browser before it hands out files,
//! occasionally with a check that a person has to confirm. This runs as a
//! second process of the same program with its own window. The window stays
//! hidden while everything loads by itself and appears as soon as the site
//! shows a check page. The check itself is never touched by the program.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const TITLE_CHECK: &str = "Tarkov Wiki Board – the wiki wants to check your browser";

#[derive(Serialize, Deserialize)]
struct Job {
    id: u64,
    url: String,
    out: PathBuf,
    /// How often the site has refused it.
    #[serde(default)]
    tries: u8,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Say {
    Done { id: u64 },
    Fail { id: u64, why: String },
    Show,
    Hide,
    /// The person closed the check window.
    Cancel,
}

type Waiters = Arc<Mutex<HashMap<u64, Sender<Result<(), String>>>>>;

struct Running {
    child: Child,
    stdin: ChildStdin,
}

pub struct Browser {
    dir: PathBuf,
    run: Mutex<Option<Running>>,
    wait: Waiters,
    next: AtomicU64,
    /// A check window is open right now.
    pub visible: Arc<AtomicBool>,
    /// The check window was closed; nothing is requested until resumed.
    pub paused: Arc<AtomicBool>,
    pub wake: Arc<Mutex<Option<Box<dyn Fn() + Send>>>>,
}

impl Browser {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            run: Mutex::new(None),
            wait: Default::default(),
            next: AtomicU64::new(1),
            visible: Default::default(),
            paused: Default::default(),
            wake: Default::default(),
        }
    }

    fn start(&self) -> Result<Running, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let exe = std::env::var_os("TWB_EXE").map(PathBuf::from).map(Ok).unwrap_or_else(std::env::current_exe).map_err(|e| e.to_string())?;
        let mut child = Command::new(exe)
            .arg("--browser")
            .arg(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("browser window could not start: {e}"))?;
        let stdin = child.stdin.take().ok_or("no channel to the browser window")?;
        let stdout = child.stdout.take().ok_or("no channel to the browser window")?;
        let (wait, visible, paused, wake) = (self.wait.clone(), self.visible.clone(), self.paused.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let fail_all = |why: &str| {
                if let Ok(mut w) = wait.lock() {
                    w.drain().for_each(|(_, s)| drop(s.send(Err(why.to_owned()))));
                }
            };
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let Ok(say) = serde_json::from_str::<Say>(&line) else { continue };
                let answer = |id: u64, r: Result<(), String>| {
                    if let Some(s) = wait.lock().ok().and_then(|mut w| w.remove(&id)) {
                        let _ = s.send(r);
                    }
                };
                match say {
                    Say::Done { id } => answer(id, Ok(())),
                    Say::Fail { id, why } => answer(id, Err(why)),
                    Say::Show => visible.store(true, Ordering::Relaxed),
                    Say::Hide => visible.store(false, Ordering::Relaxed),
                    Say::Cancel => {
                        visible.store(false, Ordering::Relaxed);
                        paused.store(true, Ordering::Relaxed);
                        fail_all("paused");
                    }
                }
                if let Some(f) = wake.lock().ok().as_ref().and_then(|w| w.as_ref()) {
                    f();
                }
            }
            visible.store(false, Ordering::Relaxed);
            fail_all("the browser window ended");
        });
        Ok(Running { child, stdin })
    }

    pub fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        if self.paused.load(Ordering::Relaxed) {
            return Err("paused".into());
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let out = self.dir.join(format!("get-{}-{id}.bin", std::process::id()));
        let (tx, rx) = channel();
        {
            let mut run = self.run.lock().map_err(|_| "browser window unavailable")?;
            if run.as_mut().is_none_or(|r| !matches!(r.child.try_wait(), Ok(None))) {
                *run = Some(self.start()?);
            }
            self.wait.lock().map_err(|_| "browser window unavailable")?.insert(id, tx);
            let mut line = serde_json::to_string(&Job { id, url: url.to_owned(), out: out.clone(), tries: 0 }).map_err(|e| e.to_string())?;
            line.push('\n');
            let sent = run.as_mut().map(|r| r.stdin.write_all(line.as_bytes()).and_then(|_| r.stdin.flush()));
            if !matches!(sent, Some(Ok(()))) {
                *run = None;
                self.wait.lock().map_err(|_| "browser window unavailable")?.remove(&id);
                return Err("the browser window ended".into());
            }
        }
        // Long, because a person may have to confirm something first.
        let r = rx.recv_timeout(Duration::from_secs(900)).unwrap_or_else(|_| Err("no answer from the browser window".into()));
        let data = r.and_then(|_| std::fs::read(&out).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&out);
        data
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if let Some(mut r) = self.run.lock().ok().and_then(|mut r| r.take()) {
            // Closing the channel ends the process; only a stuck one is stopped.
            drop(r.stdin);
            for _ in 0..20 {
                if !matches!(r.child.try_wait(), Ok(None)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = r.child.kill();
        }
    }
}

/// Asked once a page is complete, to notice pages that could not be reached.
#[cfg(windows)]
const PAGE: &str = "({ page: location.href })";

/// Reports every answer of the site for an address in `wanted`, together with
/// the file exactly as it was received.
#[cfg(windows)]
fn listen(view: &wry::WebView, wanted: std::rc::Rc<std::cell::RefCell<std::collections::HashSet<String>>>, tell: impl Fn(Got) + Clone + 'static) -> windows::core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{take_pwstr, WebResourceResponseReceivedEventHandler, WebResourceResponseViewGetContentCompletedHandler};
    use windows::core::{w, Interface, PWSTR};
    use wry::WebViewExtWindows;

    let core: ICoreWebView2_2 = view.webview().cast()?;
    let handler = WebResourceResponseReceivedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        // SAFETY: calls into WebView2 on its own thread; every text it hands
        // out is freed by `take_pwstr`.
        unsafe {
            let mut uri = PWSTR::null();
            args.Request()?.Uri(&mut uri)?;
            let url = take_pwstr(uri);
            if !wanted.borrow().contains(&url) {
                return Ok(());
            }
            let answer = args.Response()?;
            let mut status = 0;
            answer.StatusCode(&mut status)?;
            let mut ct = PWSTR::null();
            let html = answer.Headers()?.GetHeader(w!("content-type"), &mut ct).is_ok() && take_pwstr(ct).contains("text/html");
            if status != 200 || html {
                tell(Got { url, status, html, data: None });
                return Ok(());
            }
            let tell = tell.clone();
            answer.GetContent(&WebResourceResponseViewGetContentCompletedHandler::create(Box::new(move |r, stream| {
                let mut data = r.ok().and(stream).map(|s| {
                    let (mut all, mut buf) = (vec![], vec![0u8; 1 << 16]);
                    loop {
                        let mut n = 0u32;
                        let r = s.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n));
                        all.extend_from_slice(&buf[..n as usize]);
                        if r.is_err() || n == 0 {
                            return all;
                        }
                    }
                });
                data = data.filter(|d| !d.is_empty());
                tell(Got { url: url.clone(), status, html, data });
                Ok(())
            })))
        }
    }));
    let mut token = 0;
    // SAFETY: `handler` is kept alive by WebView2 itself.
    unsafe { core.add_WebResourceResponseReceived(&handler, &mut token) }
}

/// Answer of the site for one address.
#[cfg(windows)]
struct Got {
    url: String,
    status: i32,
    html: bool,
    data: Option<Vec<u8>>,
}

#[cfg(windows)]
pub fn helper(dir: PathBuf) -> ! {
    use std::cell::RefCell;
    use std::collections::{HashSet, VecDeque};
    use std::rc::Rc;
    use std::time::Instant;
    use tao::dpi::{LogicalSize, PhysicalPosition};
    use tao::event::{Event, StartCause, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::WindowBuilder;
    use wry::{WebContext, WebViewBuilder};

    #[derive(Deserialize)]
    struct Msg {
        page: Option<String>,
        bad: Option<u64>,
    }
    enum Ev {
        Job(Job),
        Msg(String),
        Got(Got),
        Loaded,
        Quit,
    }
    fn say(s: &Say) {
        if let Ok(l) = serde_json::to_string(s) {
            let mut o = std::io::stdout().lock();
            if writeln!(o, "{l}").and_then(|_| o.flush()).is_err() {
                std::process::exit(0);
            }
        }
    }
    fn fail(j: &Job, why: &str) {
        say(&Say::Fail { id: j.id, why: why.into() });
    }
    fn store(j: &Job, data: Option<Vec<u8>>) {
        match data.map(|d| std::fs::write(&j.out, d)) {
            Some(Ok(())) => say(&Say::Done { id: j.id }),
            Some(Err(_)) => fail(j, "the file could not be stored"),
            None => fail(j, "connection lost"),
        }
    }
    fn now_plus(s: u64) -> Instant {
        Instant::now() + Duration::from_secs(s)
    }
    fn picture(u: &str) -> bool {
        let path = u.split('?').next().unwrap_or(u).to_ascii_lowercase();
        path.contains("/images/") || [".png", ".jpg", ".jpeg", ".webp", ".gif"].iter().any(|e| path.ends_with(e))
    }

    let quiet = std::env::var_os("TWB_QUIET").is_some();
    // Record of what happens here, only when asked for.
    let log = std::env::var_os("TWB_LOG");
    let began = Instant::now();
    let note = move |t: String| {
        if let Some(f) = log.as_ref().and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()) {
            let _ = writeln!(&f, "{:7} {t}", began.elapsed().as_millis());
        }
    };
    let el = EventLoopBuilder::<Ev>::with_user_event().build();
    let mut wb = WindowBuilder::new()
        .with_title(TITLE_CHECK)
        .with_inner_size(LogicalSize::new(560.0, 640.0))
        .with_visible(false);
    if let Ok(p) = std::env::var("TWB_POS") {
        if let Some((x, y)) = p.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
            wb = wb.with_position(PhysicalPosition::<i32>::new(x, y));
        }
    }
    let Ok(window) = wb.build(&el) else { std::process::exit(2) };
    let mut web = WebContext::new(Some(dir));
    let (reports, loaded, answers, files, jobs) = (el.create_proxy(), el.create_proxy(), el.create_proxy(), el.create_proxy(), el.create_proxy());
    let view = WebViewBuilder::new_with_web_context(&mut web)
        .with_ipc_handler(move |r| drop(reports.send_event(Ev::Msg(r.into_body()))))
        .with_on_page_load_handler(move |e, _| {
            if matches!(e, wry::PageLoadEvent::Finished) {
                let _ = loaded.send_event(Ev::Loaded);
            }
        })
        .with_url("about:blank")
        .build(&window);
    let Ok(view) = view else { std::process::exit(3) };
    let wanted: Rc<RefCell<HashSet<String>>> = Default::default();
    if listen(&view, wanted.clone(), move |g| drop(files.send_event(Ev::Got(g)))).is_err() {
        std::process::exit(4);
    }
    std::thread::spawn(move || {
        for l in std::io::stdin().lines().map_while(Result::ok) {
            if let Ok(mut j) = serde_json::from_str::<Job>(&l) {
                // Written the way the browser reports it.
                j.url = url::Url::parse(&j.url).map(|u| u.to_string()).unwrap_or(j.url);
                let _ = jobs.send_event(Ev::Job(j));
            }
        }
        let _ = jobs.send_event(Ev::Quit);
    });

    const AT_ONCE: usize = 6;
    const LIMIT: Duration = Duration::from_secs(45);
    let mut queue: VecDeque<Job> = VecDeque::new();
    // Pictures being loaded side by side in an empty page, with their deadline.
    let mut busy: Vec<(Job, Instant)> = vec![];
    // File whose address is opened as a page of its own, and until when.
    let mut page: Option<(Job, Instant)> = None;
    let mut check_since: Option<Instant> = None;
    // The empty page is open, or since when it is on its way.
    let (mut blank, mut coming) = (false, Some(Instant::now()));
    // Pictures accepted and refused there. Where most are refused, every file
    // is opened on its own from the start.
    let (mut good, mut bad) = (0, 0);
    // Since when a file has been waiting to be opened on its own.
    let mut waiting: Option<Instant> = None;
    let mut shown = false;

    el.run(move |ev, _, flow| {
        let mut hide = false;
        match ev {
            Event::UserEvent(Ev::Quit) => std::process::exit(0),
            Event::UserEvent(Ev::Job(j)) => queue.push_back(j),
            Event::UserEvent(Ev::Loaded) => {
                let to = answers.clone();
                let _ = view.evaluate_script_with_callback(PAGE, move |r| drop(to.send_event(Ev::Msg(r))));
                return;
            }
            Event::UserEvent(Ev::Msg(m)) => {
                note(m.chars().take(300).collect());
                let Ok(m) = serde_json::from_str::<Msg>(&m) else { return };
                if let Some(i) = m.bad.and_then(|id| busy.iter().position(|b| b.0.id == id)) {
                    // Refused or no connection. Opening the address itself
                    // tells which.
                    let (mut j, _) = busy.swap_remove(i);
                    if j.tries >= 3 {
                        fail(&j, "the wiki does not hand out this file");
                    } else {
                        j.tries += 1;
                        bad += 1;
                        queue.push_front(j);
                    }
                } else if page.is_none() && m.page.as_deref() == Some("about:blank") {
                    (blank, coming) = (true, None);
                } else if m.page.is_some_and(|p| p.starts_with("chrome-error")) {
                    if let Some((j, _)) = page.take() {
                        fail(&j, "no connection to the wiki");
                    }
                    (check_since, hide) = (None, true);
                }
            }
            Event::UserEvent(Ev::Got(g)) => {
                note(format!("{} {}{} {}", g.status, if g.html { "html " } else { "" }, g.data.as_ref().map_or(0, |d| d.len()), g.url));
                let why = match g.status {
                    404 | 410 => Some("not found on the wiki".to_owned()),
                    429 => Some("the wiki asks to slow down, please try again in a moment".to_owned()),
                    200 | 403 | 503 => None,
                    c => Some(format!("the wiki answered with error {c}")),
                };
                let check = why.is_none() && (g.html || g.status != 200);
                if page.as_ref().is_some_and(|p| p.0.url == g.url) {
                    if check {
                        // A check page. It is left alone; once passed, the site
                        // itself continues to the file.
                        check_since.get_or_insert_with(Instant::now);
                    } else if let Some((j, _)) = page.take() {
                        match why {
                            Some(w) => fail(&j, &w),
                            None => store(&j, g.data),
                        }
                        (check_since, hide) = (None, true);
                    }
                } else if let Some(i) = busy.iter().position(|b| b.0.url == g.url) {
                    let (j, _) = busy.swap_remove(i);
                    if let Some(w) = why {
                        fail(&j, &w);
                    } else if !check {
                        good += 1;
                        store(&j, g.data);
                    } else {
                        // Followed by the picture's own error report.
                        busy.push((j, now_plus(5)));
                    }
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                window.set_visible(false);
                shown = false;
                queue.clear();
                busy.clear();
                (page, check_since) = (None, None);
                let _ = view.load_url("about:blank");
                (blank, coming) = (false, Some(Instant::now()));
                say(&Say::Cancel);
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {}
            _ => return,
        }
        if hide && shown {
            window.set_visible(false);
            shown = false;
            say(&Say::Hide);
        }
        // Checks that pass by themselves take a moment; the window appears only
        // if this one does not.
        if !shown && check_since.is_some_and(|t| t.elapsed() >= Duration::from_secs(4)) {
            window.set_visible(true);
            if !quiet {
                window.set_focus();
            }
            shown = true;
            say(&Say::Show);
        }
        let now = Instant::now();
        busy.retain(|(j, end)| {
            if *end <= now {
                fail(j, "no connection to the wiki");
            }
            *end > now
        });
        if check_since.is_none() && page.as_ref().is_some_and(|p| p.1 <= now) {
            if let Some((j, _)) = page.take() {
                fail(&j, "no connection to the wiki");
            }
        }
        if page.is_none() {
            let alone = |j: &Job| j.tries > 0 || (bad > 8 && bad > good) || !picture(&j.url);
            let (one, many) = (queue.iter().position(alone), queue.iter().any(|j| !alone(j)));
            waiting = one.map(|_| waiting.unwrap_or(now));
            if one.is_some() && (!many || waiting.is_some_and(|t| now - t > Duration::from_millis(700))) {
                if let Some(j) = one.filter(|_| busy.is_empty()).and_then(|i| queue.remove(i)) {
                    note(format!("open {}", j.url));
                    (blank, coming, waiting) = (false, None, None);
                    let _ = view.load_url(&j.url);
                    page = Some((j, now + LIMIT));
                }
            } else if !blank {
                if many && coming.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
                    coming = Some(now);
                    let _ = view.load_url("about:blank");
                }
            } else {
                while busy.len() < AT_ONCE {
                    let Some(j) = queue.iter().position(|j| !alone(j)).and_then(|i| queue.remove(i)) else { break };
                    let url = serde_json::to_string(&j.url).unwrap_or_default();
                    let _ = view.evaluate_script(&format!(
                        "(() => {{ const i = new Image(); i.onerror = () => window.ipc.postMessage('{{\"bad\":{}}}'); i.src = {url}; }})()",
                        j.id
                    ));
                    busy.push((j, now + LIMIT));
                }
            }
        }
        let mut w = wanted.borrow_mut();
        w.clear();
        w.extend(busy.iter().map(|b| &b.0).chain(page.as_ref().map(|p| &p.0)).map(|j| j.url.clone()));
        let next = busy.iter().map(|b| b.1);
        let next = next.chain(if check_since.is_none() { page.as_ref().map(|p| p.1) } else { None });
        let next = next.chain(coming.filter(|_| !queue.is_empty()).map(|t| t + Duration::from_secs(10)));
        let next = next.chain(check_since.filter(|_| !shown).map(|t| t + Duration::from_secs(4))).min();
        *flow = next.map(ControlFlow::WaitUntil).unwrap_or(ControlFlow::Wait);
    })
}

#[cfg(not(windows))]
pub fn helper(_: PathBuf) -> ! {
    std::process::exit(1)
}
