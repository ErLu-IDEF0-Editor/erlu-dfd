mod dfd_ui;
mod dialogs;
mod menus;

use eframe::egui::{self, Color32, Key, PointerButton, Pos2, Rect, Stroke, Vec2};
use erlu_core::{
    render::{self, Primitive},
    *,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, mpsc},
};

pub type SharedEngine = Arc<Mutex<Engine>>;
// Read-only geometry of real controls; tests still send normal pointer events.
fn ui_target(id: &str, response: &egui::Response, value: Option<&str>) {
    #[cfg(target_arch = "wasm32")]
    crate::web::ui_target(id, response, value);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (id, response, value);
}
enum Pending {
    New,
    Open,
    Loaded(String, String),
    Close,
}
enum FileEvent {
    Opened(String, String),
    Saved(u64, String),
    Error(String),
}
#[derive(Default)]
struct Dialogs {
    startup: bool,
    export: bool,
    all: bool,
    numbers: bool,
    light: bool,
}
pub struct ErluApp {
    pub shared: SharedEngine,
    dialogs: Dialogs,
    dfd_ui: dfd_ui::Editor,
    pending: Option<Pending>,
    file_name: String,
    status: String,
    tx: mpsc::Sender<FileEvent>,
    rx: mpsc::Receiver<FileEvent>,
    language: String,
    allow_close: bool,
    pub ai_enabled: bool,
    pub ai_origin: String,
    pub ai_token: String,
    #[cfg(target_arch = "wasm32")]
    pub web_events: crate::web::WebEvents,
    last_revision: u64,
    document_generation: u64,
    last_dirty: bool,
    has_document: bool,
}
impl ErluApp {
    pub fn new(cc: &eframe::CreationContext<'_>, shared: SharedEngine, startup: bool) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "erlu".into(),
            egui::FontData::from_static(render::DISPLAY_FONT).into(),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "erlu".into());
        fonts.font_data.insert(
            "cjk".into(),
            egui::FontData::from_static(render::CJK_FONT).into(),
        );
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("erlu".into());
        fonts.font_data.insert(
            "hangul".into(),
            egui::FontData::from_static(render::HANGUL_FONT).into(),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .extend(["cjk".into(), "hangul".into()]);
        }
        cc.egui_ctx.set_fonts(fonts);
        let (tx, rx) = mpsc::channel();
        let language = cc
            .storage
            .and_then(|s| s.get_string("language"))
            .filter(|lang| localization::supported(lang))
            .unwrap_or_else(default_language);
        let theme = cc
            .storage
            .and_then(|s| s.get_string("theme"))
            .and_then(|s| serde_json::from_str::<Theme>(&s).ok())
            .unwrap_or_default();
        {
            let mut state = shared.lock().unwrap();
            state.view.theme = theme;
            state.view.language = language.clone();
            state.view.grid = cc
                .storage
                .and_then(|s| s.get_string("grid"))
                .and_then(|s| serde_json::from_str::<routing::Grid>(&s).ok())
                .filter(|g| g.spacing.is_finite() && (1.0..=50.0).contains(&g.spacing))
                .unwrap_or_default();
        }
        let document_generation = shared.lock().unwrap().document_generation;
        Self {
            shared,
            dialogs: Dialogs {
                startup,
                light: true,
                ..Default::default()
            },
            pending: None,
            dfd_ui: dfd_ui::Editor::default(),
            file_name: String::new(),
            status: String::new(),
            tx,
            rx,
            language,
            allow_close: false,
            ai_enabled: false,
            ai_origin: String::new(),
            ai_token: String::new(),
            #[cfg(target_arch = "wasm32")]
            web_events: crate::web::WebEvents::default(),
            document_generation,
            last_revision: 0,
            last_dirty: false,
            has_document: !startup,
        }
    }
    pub fn set_file_name(&mut self, name: String) {
        self.file_name = name;
    }
    pub fn tr(&self, s: &str) -> String {
        localization::translate(&self.language, s)
    }
    fn ui_text(&self, s: &str) -> String {
        localization::display_text(&self.tr(s))
    }
    fn execute(&mut self, c: Command) -> Option<Response> {
        let result = {
            let mut state = self.shared.lock().unwrap();
            let result = state.dispatch(c, None);
            if self.document_generation != state.document_generation {
                self.document_generation = state.document_generation;
                self.file_name.clear();
                self.dfd_ui = dfd_ui::Editor::default();
            }
            result
        };
        match result {
            Ok(r) => {
                self.status.clear();
                Some(r)
            }
            Err(e) => {
                self.status = e.to_string();
                None
            }
        }
    }
    fn execute_at(&mut self, c: Command, revision: u64) -> Option<Response> {
        let result = self.shared.lock().unwrap().dispatch(c, Some(revision));
        match result {
            Ok(r) => Some(r),
            Err(e) => {
                self.status = e.to_string();
                None
            }
        }
    }
    fn select(&mut self, ids: Vec<Id>) {
        self.execute(Command::SelectionSet { ids });
    }
    fn request(&mut self, p: Pending) {
        if self.shared.lock().unwrap().dirty() {
            self.pending = Some(p);
        } else {
            self.perform(p);
        }
    }
    fn perform(&mut self, p: Pending) {
        match p {
            Pending::New => {
                if self
                    .execute(Command::DfdNew {
                        title: self.tr("Untitled"),
                        discard: true,
                    })
                    .is_some()
                {
                    self.dfd_ui = dfd_ui::Editor::default();
                    self.file_name.clear();
                    self.dialogs.startup = false;
                    self.has_document = true;
                }
            }
            Pending::Open => self.open_file(),
            Pending::Loaded(content, name) => {
                if self
                    .execute(Command::DocumentOpen {
                        json: content,
                        discard: true,
                    })
                    .is_some()
                {
                    self.file_name = name;
                    self.dfd_ui = dfd_ui::Editor::default();
                    self.dialogs.startup = false;
                    self.has_document = true;
                }
            }
            Pending::Close => self.allow_close = true,
        }
    }
    fn open_file(&mut self) {
        let tx = self.tx.clone();
        let ctx_name = self.tr("Open…");
        let extension = "dfd";
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_title(ctx_name)
                .add_filter("erlu", &[extension, "json"])
                .pick_file()
            {
                match std::fs::read_to_string(&path) {
                    Ok(text) => {
                        let _ = tx.send(FileEvent::Opened(text, path.to_string_lossy().into()));
                    }
                    Err(e) => {
                        let _ = tx.send(FileEvent::Error(e.to_string()));
                    }
                }
            }
        });
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(file) = rfd::AsyncFileDialog::new()
                .set_title(ctx_name)
                .add_filter("erlu", &[extension, "json"])
                .pick_file()
                .await
            {
                match String::from_utf8(file.read().await) {
                    Ok(text) => {
                        let _ = tx.send(FileEvent::Opened(text, file.file_name()));
                    }
                    Err(e) => {
                        let _ = tx.send(FileEvent::Error(e.to_string()));
                    }
                }
            }
        });
    }
    fn save(&mut self, save_as: bool) {
        let engine = self.shared.lock().unwrap();
        let revision = engine.revision;
        let text = engine.serialize_document();
        let extension = "dfd";
        drop(engine);
        let tx = self.tx.clone();
        let unnamed = self.file_name.is_empty();
        let name = if unnamed {
            format!("diagram.{extension}")
        } else {
            self.file_name.clone()
        };
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            let path = if save_as || unnamed {
                rfd::FileDialog::new()
                    .set_file_name(&name)
                    .add_filter("erlu", &[extension])
                    .save_file()
            } else {
                Some(std::path::PathBuf::from(name))
            };
            if let Some(path) = path {
                match crate::atomic_write(&path, text.as_bytes()) {
                    Ok(()) => {
                        let _ = tx.send(FileEvent::Saved(revision, path.to_string_lossy().into()));
                    }
                    Err(e) => {
                        let _ = tx.send(FileEvent::Error(e.to_string()));
                    }
                }
            }
        });
        #[cfg(target_arch = "wasm32")]
        {
            let _ = save_as;
            match crate::web::download(&name, text.as_bytes(), "application/json") {
                Ok(()) => {
                    let _ = tx.send(FileEvent::Saved(revision, name));
                }
                Err(e) => {
                    let _ = tx.send(FileEvent::Error(format!("{e:?}")));
                }
            }
        }
    }
    fn export(&mut self, kind: &str) {
        let cmd = match kind {
            "pdf" => Command::ExportPdf {
                all: self.dialogs.all,
                number_pages: self.dialogs.numbers,
                light: self.dialogs.light,
            },
            "svg" => Command::ExportSvg {
                diagram: None,
                light: true,
            },
            _ => Command::ExportMarkdown {},
        };
        let Some(result) = self.execute(cmd) else {
            return;
        };
        let bytes = if kind == "pdf" {
            serde_json::from_value::<Vec<u8>>(result.result["bytes"].clone()).unwrap()
        } else {
            result.result["text"].as_str().unwrap().as_bytes().to_vec()
        };
        let name = format!("diagram.{kind}");
        let tx = self.tx.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let kind = kind.to_string();
            std::thread::spawn(move || {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(name)
                    .add_filter(&kind, &[&kind])
                    .save_file()
                    && let Err(e) = crate::atomic_write(&path, &bytes)
                {
                    let _ = tx.send(FileEvent::Error(e.to_string()));
                }
            });
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mime = if kind == "pdf" {
                "application/pdf"
            } else {
                "text/plain;charset=utf-8"
            };
            if let Err(e) = crate::web::download(&name, &bytes, mime) {
                let _ = tx.send(FileEvent::Error(format!("{e:?}")));
            }
        }
    }
}
impl eframe::App for ErluApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(target_arch = "wasm32")]
        crate::web::ui_frame();
        for file in ctx.input(|i| i.raw.dropped_files.clone()) {
            #[cfg(target_arch = "wasm32")]
            let name = file
                .path()
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            #[cfg(not(target_arch = "wasm32"))]
            let name = file.path().to_string_lossy().to_string();
            let tx = self.tx.clone();
            #[cfg(not(target_arch = "wasm32"))]
            std::thread::spawn(move || {
                let result = file
                    .bytes()
                    .and_then(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string()));
                let event = match result {
                    Ok(content) => FileEvent::Opened(content, name),
                    Err(e) => FileEvent::Error(e),
                };
                let _ = tx.send(event);
            });
            #[cfg(target_arch = "wasm32")]
            wasm_bindgen_futures::spawn_local(async move {
                let result = file
                    .bytes_async()
                    .await
                    .and_then(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string()));
                let event = match result {
                    Ok(content) => FileEvent::Opened(content, name),
                    Err(e) => FileEvent::Error(e),
                };
                let _ = tx.send(event);
            });
        }
        while let Ok(event) = self.rx.try_recv() {
            match event {
                FileEvent::Opened(text, name) => self.request(Pending::Loaded(text, name)),
                FileEvent::Saved(revision, name) => {
                    let result = self.shared.lock().unwrap().mark_saved(revision);
                    match result {
                        Ok(()) => {
                            self.file_name = name;
                            if let Some(p) = self.pending.take() {
                                self.perform(p);
                            }
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
                FileEvent::Error(e) => self.status = e,
            }
        }
        #[cfg(target_arch = "wasm32")]
        crate::web::pump(self, &ctx);
        {
            let mut state = self.shared.lock().unwrap();
            state.view.resolved_dark = ui.visuals().dark_mode;
        }
        let s = self.shared.lock().unwrap().clone();
        self.language = s.view.language.clone();
        if self.document_generation != s.document_generation {
            self.document_generation = s.document_generation;
            self.file_name.clear();
            self.dfd_ui = dfd_ui::Editor::default();
            self.has_document = true;
        }
        if s.revision > 0 {
            self.dialogs.startup = false;
        }
        match s.view.theme {
            Theme::Dark => ctx.set_visuals(egui::Visuals::dark()),
            Theme::Light => ctx.set_visuals(egui::Visuals::light()),
            Theme::System => ctx.set_theme(egui::ThemePreference::System),
        }
        if s.revision != self.last_revision || s.dirty() != self.last_dirty {
            self.last_revision = s.revision;
            self.last_dirty = s.dirty();
            #[cfg(target_arch = "wasm32")]
            crate::web::checkpoint(&s);
        }
        if self.has_modal() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.pending = None;
            self.dialogs.export = false;
            self.dialogs.startup = false;
            #[cfg(not(target_arch = "wasm32"))]
            if !self.has_document {
                self.allow_close = true;
            }
        } else if !self.has_modal() {
            self.dfd_keyboard(&ctx, &s);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && s.dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::Close);
        }
        if self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "{}{} — erlu DFD",
            if s.dirty() { "*" } else { "" },
            if self.file_name.is_empty() {
                self.tr("Untitled")
            } else {
                self.file_name.clone()
            },
        )));
        egui::Panel::top("menu").show(ui, |ui| {
            ui.add_enabled_ui(!self.has_modal(), |ui| self.menu(ui, &s));
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                let dfd = s.dfd_document();
                let root = dfd.root;
                if s.view.diagram != root && ui.button("↑").clicked() {
                    self.execute(Command::NavigateUp {});
                }
                ui.label(dfd.diagram_title(s.view.diagram));
                ui.separator();
                if self.status.is_empty() {
                    ui.label(self.ui_text(
                        "RMB: add DFD element. Choose Data flow to connect two endpoints.",
                    ));
                } else {
                    ui.colored_label(
                        Color32::from_rgb(200, 100, 60),
                        localization::display_text(&self.status),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("{:.0}%", s.view.zoom * 100.));
                });
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            self.dfd_canvas(ui, &s, s.dfd_document());
        });
        self.dialogs(&ctx);
        ctx.request_repaint_after(std::time::Duration::from_millis(150));
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("language", self.language.clone());
        storage.set_string(
            "grid",
            serde_json::to_string(&self.shared.lock().unwrap().view.grid).unwrap(),
        );
        storage.set_string(
            "theme",
            serde_json::to_string(&self.shared.lock().unwrap().view.theme).unwrap(),
        );
    }
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}
fn parse_color(s: &str) -> Color32 {
    if s.len() == 7
        && let Ok(v) = u32::from_str_radix(&s[1..], 16)
    {
        return Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    }
    Color32::TRANSPARENT
}
fn default_language() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|key| std::env::var(key).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    #[cfg(target_arch = "wasm32")]
    let locale = js_sys::Reflect::get(&web_sys::window().unwrap(), &"navigator".into())
        .ok()
        .and_then(|v| js_sys::Reflect::get(&v, &"language".into()).ok())
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    localization::locale_language(&locale).into()
}
