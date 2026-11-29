use super::*;

impl ErluApp {
    pub(super) fn menu(&mut self, ui: &mut egui::Ui, snapshot: &Engine) {
        egui::MenuBar::new().ui(ui, |ui| {
            let dfd = snapshot.dfd_document();
            ui.menu_button(self.ui_text("File"), |ui| {
                for (label,action) in [("New",0),("Open…",1),("Save",2),("Save As…",3),("Export to PDF…",4),("Export to Markdown…",5),("Export to SVG…",6)] {
                    if ui.button(self.ui_text(label)).clicked() {
                        ui.close();
                        match action {
                            0=>self.request(Pending::New), 1=>self.request(Pending::Open),
                            2=>self.save(false), 3=>self.save(true), 4=>self.dialogs.export=true,
                            5=>self.export("md"), _=>self.export("svg"),
                        }
                    }
                }
            });
            let edit_menu=ui.menu_button(self.ui_text("Edit"), |ui| {
                for (label,command) in [("Undo",Command::Undo{}),("Redo",Command::Redo{}),("Delete",Command::ObjectsDelete{ids:snapshot.view.selection.iter().copied().collect()})] {
                    if ui.button(self.ui_text(label)).clicked() {self.execute(command);ui.close();}
                }
            });
            ui_target("menu.edit",&edit_menu.response,None);
            ui.menu_button(self.ui_text("Tools"), |ui| {
                if ui.button(self.ui_text("Validation")).clicked() {
                    self.dfd_ui.validation = true;
                    ui.close();
                }
                if ui.button(self.ui_text("Data dictionary")).clicked() {
                    self.dfd_ui.dictionary = true;
                    ui.close();
                }
            });
            let view_menu=ui.menu_button(self.ui_text("View"), |ui| {
                for (label,zoom) in [("Fit",1.),("Scale +",snapshot.view.zoom*1.1),("Scale -",snapshot.view.zoom/1.1)] {
                    if ui.button(self.ui_text(label)).clicked() {
                        self.execute(if label=="Fit" {Command::ViewFit{}} else {Command::ViewSet{zoom:Some(zoom.clamp(0.05,40.)),center:None,theme:None}});
                        ui.close();
                    }
                }
                for (label,theme) in [("Follow system theme",Theme::System),("Dark mode",Theme::Dark),("Light mode",Theme::Light)] {
                    if ui.selectable_label(snapshot.view.theme==theme,self.ui_text(label)).clicked() {
                        self.execute(Command::ViewSet{zoom:None,center:None,theme:Some(theme)});ui.close();
                    }
                }
                ui.separator();
                let mut enabled=snapshot.view.grid.enabled;
                let grid=ui.checkbox(&mut enabled,self.ui_text("Grid mode"));
                ui_target("view.grid",&grid,Some(if enabled {"true"}else{"false"}));
                if grid.changed(){self.execute(Command::GridSet{enabled,spacing:None});}
                let mut spacing=snapshot.view.grid.spacing;
                ui.horizontal(|ui|{
                    ui.label(self.ui_text("Grid spacing (mm)"));
                    if ui.add(egui::DragValue::new(&mut spacing).range(1.0..=50.0).speed(1.0)).changed(){
                        self.execute(Command::GridSet{enabled,spacing:Some(spacing)});
                    }
                });
            });
            ui_target("menu.view",&view_menu.response,None);
            let ai = egui::containers::menu::MenuButton::new("AI")
                .config(egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside))
                .ui(ui, |ui| {
                    #[cfg(target_arch="wasm32")]
                    {
                        let caption=self.ui_text("Allow agent for this tab");
                        let toggle=ui.checkbox(&mut self.ai_enabled,caption);
                        ui_target("ai.enabled", &toggle, None);
                        ui.label(self.ui_text("Allowed origin"));
                        let origin=ui.text_edit_singleline(&mut self.ai_origin);
                        ui_target("ai.origin", &origin, None);
                        if !self.ai_enabled {self.web_events.revoke();}
                        ui.label(self.ui_text("Connect using the erlu browser SDK"));
                    }
                    #[cfg(not(target_arch="wasm32"))]
                    {
                        if self.ai_token.is_empty() {ui.label(self.ui_text("Start with --mcp to enable MCP"));}
                        else {
                            let url = format!("http://127.0.0.1:{}/mcp", crate::mcp::PORT);
                            ui.label(format!("MCP: {url}"));ui.label(self.ui_text("Token"));
                            let mut token=self.ai_token.clone();ui.add(egui::TextEdit::singleline(&mut token).password(true).interactive(false));
                            if ui.button(self.ui_text("Copy connection")).clicked() {
                                ui.ctx().copy_text(json!({"url":url,"headers":{"Authorization":format!("Bearer {}",self.ai_token)}}).to_string());
                            }
                        }
                    }
                });
            ui_target("menu.ai", &ai.0, None);
            let language_menu=ui.menu_button(self.ui_text("Language"), |ui| {
                for (language,label) in localization::LANGUAGES {
                    let option=ui.selectable_label(self.language==language,localization::display_text(label));
                    ui_target(&format!("language.{}",language),&option,Some(language));
                    if option.clicked() {
                        self.language=language.into();self.execute(Command::LanguageSet{language:language.into()});ui.close();
                    }
                }
            });
            ui_target("menu.language",&language_menu.response,None);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("{}{}",if snapshot.dirty(){"● "}else{""},dfd.title));
            });
        });
    }
}
