use super::*;

impl ErluApp {
    pub(super) fn has_modal(&self) -> bool {
        self.dialogs.startup || self.dialogs.export || self.pending.is_some()
    }
    pub(super) fn dialogs(&mut self, ctx: &egui::Context, snapshot: &Engine) {
        self.dfd_windows(ctx, snapshot, snapshot.dfd_document());
        if self.dialogs.startup {
            egui::Window::new(self.ui_text("Welcome"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(self.ui_text("Start a new diagram or open an existing one?"));
                    ui.horizontal(|ui| {
                        if ui.button(self.ui_text("Open…")).clicked() {
                            self.open_file();
                        }
                        let new = ui.button(self.ui_text("New"));
                        ui_target("startup.new", &new, None);
                        if new.clicked() {
                            self.request(Pending::New);
                        }
                        if ui.button(self.ui_text("Cancel")).clicked() {
                            self.dialogs.startup = false;
                            #[cfg(not(target_arch = "wasm32"))]
                            if !self.has_document {
                                self.allow_close = true;
                            }
                        }
                    });
                });
        }
        if self.dialogs.export {
            let mut open = true;
            egui::Window::new(self.ui_text("Export to PDF…"))
                .open(&mut open)
                .show(ctx, |ui| {
                    {
                        let label = self.ui_text("All diagrams");
                        ui.checkbox(&mut self.dialogs.all, label);
                    }
                    {
                        let label = self.ui_text("Page numbers");
                        ui.checkbox(&mut self.dialogs.numbers, label);
                    }
                    {
                        let label = self.ui_text("Force light theme");
                        ui.checkbox(&mut self.dialogs.light, label);
                    }
                    if ui.button(self.ui_text("Export")).clicked() {
                        self.export("pdf");
                        self.dialogs.export = false;
                    }
                });
            self.dialogs.export &= open;
        }
        if self.pending.is_some() {
            egui::Window::new(self.ui_text("Unsaved changes"))
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(self.ui_text("Save changes before continuing?"));
                    ui.horizontal(|ui| {
                        if ui.button(self.ui_text("Save")).clicked() {
                            self.save(false);
                        }
                        if ui.button(self.ui_text("Discard")).clicked() {
                            let p = self.pending.take().unwrap();
                            self.perform(p);
                        }
                        if ui.button(self.ui_text("Cancel")).clicked() {
                            self.pending = None;
                        }
                    });
                });
        }
    }
}
