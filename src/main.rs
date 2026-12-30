#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use std::path::PathBuf;
use twb::app::{App, TITLE_MAIN};
use twb::{ui, win};

struct Shell {
    app: App,
    handle: Option<isize>,
    /// Frames until the window has found its former place.
    frame: u8,
}

impl eframe::App for Shell {
    fn ui(&mut self, root: &mut egui::Ui, _: &mut eframe::Frame) {
        self.app.frame(root);
        ui::edges(root, true);
        if self.handle.is_none() {
            self.handle = win::find(TITLE_MAIN, true);
        }
        let Some(h) = self.handle else { return };
        if self.frame < 4 {
            self.frame += 1;
            if let Some(r) = &self.app.st.win {
                // Repeated, because a screen with another scale resizes it once.
                win::set(h, r);
                if self.frame == 4 && r.max {
                    root.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                }
            }
            root.ctx().request_repaint();
        } else if ui::remember_place(&mut self.app.st.win, h) {
            self.app.touch();
        }
    }

    fn on_exit(&mut self) {
        self.app.persist(true);
    }
}

/// Holds the data folder for one running program at a time.
fn lock(dir: &std::path::Path) -> Option<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.create(true).write(true).truncate(false);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut o, 0);
    o.open(dir.join("lock")).ok()
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--browser") {
        twb::browser::helper(PathBuf::from(args.get(2).cloned().unwrap_or_default()));
    }
    let exe = std::env::current_exe().ok();
    let beside = exe.as_deref().and_then(|e| e.parent()).map(|d| d.join("data")).unwrap_or_else(|| "data".into());
    let (dir, installed) = win::data_dir(std::env::var_os("TWB_DATA"), beside, std::env::var_os("LOCALAPPDATA"));
    // The setup sees by this name that the installed program is running.
    let _running = installed.then(|| win::announce("TarkovWikiBoardRunning"));
    let _ = std::fs::create_dir_all(&dir);
    let Some(_lock) = lock(&dir) else {
        // Already running: bring that window to the front.
        if let Some(h) = win::find(TITLE_MAIN, false) {
            win::raise(h);
        }
        return Ok(());
    };
    let quiet = std::env::var_os("TWB_QUIET").is_some();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../icon.png")).unwrap_or_default();
    let viewport = egui::ViewportBuilder::default()
        .with_title(TITLE_MAIN)
        .with_decorations(false)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([560.0, 320.0])
        .with_icon(icon)
        .with_active(!quiet);
    let opts = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Wgpu, ..Default::default() };
    eframe::run_native(
        "tarkov-wiki-board",
        opts,
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx, dir, false, true);
            // Titles or addresses of pages can be given at the start.
            for a in &args[1..] {
                let t = twb::wiki::title_from_link(a).unwrap_or_else(|| a.clone());
                app.open_page(&t, None);
            }
            let handle = win::find(TITLE_MAIN, true);
            if let (Some(h), Some(r)) = (handle, &app.st.win) {
                win::set(h, r);
            }
            cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(ui::level(app.st.on_top)));
            Ok(Box::new(Shell { app, handle, frame: 0 }))
        }),
    )
}
