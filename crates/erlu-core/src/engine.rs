use crate::dfd::Document;
use crate::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, thiserror::Error)]
#[error("{code}: {message}")]
pub struct Error {
    pub code: String,
    pub message: String,
}
pub type Result<T> = std::result::Result<T, Error>;
pub fn error(code: &str, message: impl Into<String>) -> Error {
    Error {
        code: code.into(),
        message: message.into(),
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct View {
    pub diagram: Id,
    pub selection: BTreeSet<Id>,
    pub zoom: f64,
    pub center: Point,
    pub theme: Theme,
    pub language: String,
    pub resolved_dark: bool,
    #[serde(default)]
    pub grid: routing::Grid,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Response {
    pub revision: u64,
    pub dirty: bool,
    pub result: Value,
}
#[derive(Clone)]
struct Session {
    document: Document,
    saved: Document,
    next: Id,
    history: Vec<Document>,
    cursor: usize,
}
impl Session {
    fn new(document: Document) -> Self {
        Self {
            saved: document.clone(),
            next: document.id_sequence,
            history: vec![document.clone()],
            document,
            cursor: 0,
        }
    }
}

#[derive(Clone)]
pub struct Engine {
    session: Session,
    pub view: View,
    pub revision: u64,
    pub document_generation: u64,
}
impl Default for Engine {
    fn default() -> Self {
        Self::new(Document::new("Untitled".into()))
    }
}
impl Engine {
    fn new(document: Document) -> Self {
        let view = View {
            diagram: document.root,
            selection: BTreeSet::new(),
            zoom: 1.,
            center: Point::default(),
            theme: Theme::System,
            language: "en".into(),
            resolved_dark: false,
            grid: routing::Grid::default(),
        };
        Self {
            session: Session::new(document),
            view,
            revision: 0,
            document_generation: 0,
        }
    }

    pub fn dfd_document(&self) -> &Document {
        &self.session.document
    }

    fn read_document(text: &str) -> Result<Document> {
        let value: Value =
            serde_json::from_str(text).map_err(|e| error("invalid_document", e.to_string()))?;
        Self::read_value(value)
    }

    fn read_value(value: Value) -> Result<Document> {
        if value["format"] == "erlu" {
            return Err(error("wrong_notation", "Open this file in erlu IDEF0"));
        }
        let doc: Document =
            serde_json::from_value(value).map_err(|e| error("invalid_document", e.to_string()))?;
        doc.check()?;
        Ok(doc)
    }

    pub fn from_file(text: &str) -> Result<Self> {
        Ok(Self::new(Self::read_document(text)?))
    }

    fn wrong_notation() -> Error {
        error(
            "wrong_notation",
            "This action does not apply to a DFD document",
        )
    }

    fn replace_document(&mut self, document: Document) {
        self.view.diagram = document.root;
        self.view.selection.clear();
        self.view.zoom = 1.;
        self.view.center = Point::default();
        self.session = Session::new(document);
        self.revision += 1;
        self.document_generation += 1;
    }

    fn document_for_save(&self) -> Document {
        let mut document = self.session.document.clone();
        document.id_sequence = self.session.next;
        document
    }

    pub fn serialize_document(&self) -> String {
        serde_json::to_string_pretty(&self.document_for_save()).unwrap()
    }

    pub fn recovery_json(&self) -> String {
        json!({"recovery_version":1,"document":self.document_for_save(),"saved":self.session.saved,"dirty":self.dirty()}).to_string()
    }

    pub fn restore_recovery(&mut self, text: &str) -> Result<()> {
        self.check_discard(false)?;
        let mut value: Value =
            serde_json::from_str(text).map_err(|e| error("invalid_document", e.to_string()))?;
        let document = Self::read_value(value["document"].take())?;
        let saved = Self::read_value(value["saved"].take())?;
        self.replace_document(document);
        self.session.saved = saved;
        Ok(())
    }

    pub fn dirty(&self) -> bool {
        let Session {
            document, saved, ..
        } = &self.session;
        document.title != saved.title
            || document.style != saved.style
            || document.diagrams != saved.diagrams
            || document.dictionary != saved.dictionary
    }

    pub fn mark_saved(&mut self, revision: u64) -> Result<()> {
        if self.revision != revision {
            return Err(error("revision_conflict", "Document changed during save"));
        }
        self.session.saved = self.session.document.clone();
        Ok(())
    }

    pub fn call(&mut self, name: &str, args: Value, expected: Option<u64>) -> Result<Response> {
        let command =
            decode_action(name, args).map_err(|e| error("invalid_arguments", e.to_string()))?;
        self.dispatch(command, expected)
    }

    pub fn dispatch(&mut self, command: Command, expected: Option<u64>) -> Result<Response> {
        if expected.is_some_and(|r| r != self.revision) {
            return Err(error(
                "revision_conflict",
                format!("Expected {:?}, current {}", expected, self.revision),
            ));
        }
        match command {
            Command::DfdNew { ref title, discard } => {
                self.check_discard(discard)?;
                self.replace_document(dfd::Document::new(title.clone()));
                return Ok(self.dfd_response(json!({})));
            }
            Command::DocumentOpen { ref json, discard } => {
                self.check_discard(discard)?;
                self.replace_document(Self::read_document(json)?);
                return Ok(self.dfd_response(json!({})));
            }
            Command::DocumentSerialize {} => {
                return Ok(self.dfd_response(json!({"json":self.serialize_document()})));
            }
            Command::DocumentSaved { revision } => {
                self.mark_saved(revision)?;
                return Ok(self.dfd_response(json!({})));
            }
            Command::ViewFit {} => {
                let (scene, center) =
                    dfd_render::scene(self.dfd_document(), self.view.diagram, false, None);
                self.view.zoom = (270. / scene.size.x)
                    .min(180. / scene.size.y)
                    .clamp(0.05, 40.);
                self.view.center = center;
                return Ok(self.dfd_response(json!({})));
            }
            Command::ViewSet {
                zoom,
                center,
                theme,
            } => {
                if let Some(z) = zoom {
                    if !z.is_finite() || !(0.05..=40.).contains(&z) {
                        return Err(error("invalid_arguments", "Zoom must be in [0.05, 40]"));
                    }
                }
                if center.is_some_and(|p| !p.finite()) {
                    return Err(error("invalid_arguments", "Invalid view center"));
                }
                if let Some(z) = zoom {
                    self.view.zoom = z;
                }
                if let Some(p) = center {
                    self.view.center = p;
                }
                if let Some(t) = theme {
                    self.view.theme = t;
                }
                return Ok(self.dfd_response(json!({})));
            }
            Command::GridSet { enabled, spacing } => {
                if spacing.is_some_and(|v| !v.is_finite() || !(1.0..=50.0).contains(&v)) {
                    return Err(error(
                        "invalid_arguments",
                        "Grid spacing must be in [1, 50] mm",
                    ));
                }
                self.view.grid.enabled = enabled;
                if let Some(spacing) = spacing {
                    self.view.grid.spacing = spacing;
                }
                return Ok(self.dfd_response(json!({})));
            }
            Command::LanguageSet { language } => {
                if !crate::localization::supported(&language) {
                    return Err(error(
                        "invalid_arguments",
                        "Supported languages: en, ru, fr, es, ar, zh",
                    ));
                }
                self.view.language = language;
                return Ok(self.dfd_response(json!({})));
            }
            _ => {}
        }
        let dark = self.view.theme == Theme::Dark
            || (self.view.theme == Theme::System && self.view.resolved_dark);
        let s = &mut self.session;
        let diagram = self.view.diagram;
        let result = match command {
            Command::DocumentState {} => json!({
                "document":s.document, "view":self.view, "can_undo":s.cursor > 0,
                "can_redo":s.cursor + 1 < s.history.len()
            }),
            Command::NodeTree {} => s.document.tree(s.document.root),
            Command::ObjectGet { id } => {
                if let Some(owner) = s.document.owner(id) {
                    let d = &s.document.diagrams[&owner];
                    let object = d
                        .nodes
                        .get(&id)
                        .map(|n| json!(n))
                        .or_else(|| d.flows.get(&id).map(|f| json!(f)));
                    json!({"diagram":owner, "object":object})
                } else if let Some(definition) = s.document.dictionary.get(&id) {
                    json!({"diagram":null, "object":definition})
                } else {
                    return Err(error("not_found", "DFD object not found"));
                }
            }
            Command::Validate {} => json!(s.document.validate()),
            Command::ExportMarkdown {} => json!({"text":dfd_render::markdown(&s.document)}),
            Command::ExportSvg { diagram: id, light } => {
                let id = id.unwrap_or(diagram);
                if !s.document.diagrams.contains_key(&id) {
                    return Err(error("not_found", "Diagram not found"));
                }
                let (scene, center) = dfd_render::scene(&s.document, id, dark && !light, None);
                json!({"text":crate::render::scene_svg(scene, center)})
            }
            Command::ExportPdf {
                all,
                number_pages,
                light,
            } => {
                let ids = if all {
                    s.document.order()
                } else {
                    vec![diagram]
                };
                let pages = ids.into_iter().enumerate().map(|(index, id)| {
                    let (scene, center) = dfd_render::scene(
                        &s.document,
                        id,
                        dark && !light,
                        number_pages.then_some(index + 1),
                    );
                    let size = scene.size;
                    (crate::render::scene_svg(scene, center), size)
                });
                json!({"bytes":crate::render::pdf_pages(pages)?, "mime":"application/pdf"})
            }
            Command::Navigate { diagram } => {
                if !s.document.diagrams.contains_key(&diagram) {
                    return Err(error("not_found", "Diagram not found"));
                }
                self.view.diagram = diagram;
                self.view.selection.clear();
                self.view.center = Default::default();
                json!({})
            }
            Command::NavigateUp {} => {
                if let Some(parent) = s.document.parent(diagram) {
                    self.view.diagram = parent;
                    self.view.selection.clear();
                    self.view.center = Default::default();
                }
                json!({})
            }
            Command::SelectionSet { ids } => {
                if ids.iter().any(|id| s.document.owner(*id) != Some(diagram)) {
                    return Err(error("not_found", "DFD object not in this diagram"));
                }
                self.view.selection = ids.into_iter().collect();
                json!({})
            }
            Command::Undo {} | Command::Redo {} => {
                let target = if matches!(command, Command::Undo {}) {
                    s.cursor.checked_sub(1)
                } else {
                    (s.cursor + 1 < s.history.len()).then_some(s.cursor + 1)
                };
                if let Some(target) = target {
                    s.cursor = target;
                    s.document = s.history[target].clone();
                    self.revision += 1;
                }
                json!({})
            }
            command => {
                let mut draft = s.document.clone();
                let mut next = s.next;
                let result = if let Command::Transaction { commands } = command {
                    if commands.len() > 1000 || commands.iter().any(|c| !c.edits_document()) {
                        return Err(error(
                            "invalid_arguments",
                            "Transactions accept up to 1000 non-nested document edits",
                        ));
                    }
                    let results = commands
                        .into_iter()
                        .map(|c| Self::dfd_edit(&mut draft, diagram, &mut next, c))
                        .collect::<Result<Vec<_>>>()?;
                    json!({"results":results})
                } else {
                    Self::dfd_edit(&mut draft, diagram, &mut next, command)?
                };
                draft.check()?;
                if draft != s.document {
                    s.next = next;
                    s.document = draft;
                    s.history.truncate(s.cursor + 1);
                    s.history.push(s.document.clone());
                    s.cursor += 1;
                    self.revision += 1;
                }
                result
            }
        };
        if !s.document.diagrams.contains_key(&self.view.diagram) {
            self.view.diagram = s.document.root;
            self.view.center = Default::default();
        }
        self.view
            .selection
            .retain(|id| s.document.owner(*id) == Some(self.view.diagram));
        Ok(self.dfd_response(result))
    }

    fn dfd_edit(doc: &mut Document, diagram: Id, next: &mut Id, command: Command) -> Result<Value> {
        match command {
            Command::DfdEdit { edit } => doc.edit(edit, diagram, next),
            Command::ObjectsDelete { ids } => {
                doc.delete(ids)?;
                Ok(json!({}))
            }
            Command::ObjectsMove { positions } => {
                for (id, position) in positions {
                    let node = doc
                        .owner(id)
                        .and_then(|d| doc.diagrams.get_mut(&d))
                        .and_then(|d| d.nodes.get_mut(&id))
                        .ok_or_else(|| error("not_found", "DFD node not found"))?;
                    node.position = position;
                }
                Ok(json!({}))
            }
            Command::DocumentMetadata { patch } => {
                let title = patch
                    .as_object()
                    .filter(|o| o.len() == 1)
                    .and_then(|o| o.get("title"))
                    .and_then(Value::as_str)
                    .ok_or_else(|| error("invalid_arguments", "Provide only the DFD title"))?;
                doc.title = title.to_owned();
                Ok(json!({}))
            }
            _ => Err(Self::wrong_notation()),
        }
    }

    fn check_discard(&self, discard: bool) -> Result<()> {
        if self.dirty() && !discard {
            return Err(error(
                "unsaved_changes",
                "Save or discard the current document first",
            ));
        }
        Ok(())
    }

    fn dfd_response(&self, result: Value) -> Response {
        Response {
            revision: self.revision,
            dirty: self.dirty(),
            result,
        }
    }
}
