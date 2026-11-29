use crate::model::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// This is the sole public action vocabulary for GUI, MCP and web.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "action", content = "args", rename_all = "snake_case")]
pub enum Command {
    DfdNew {
        title: String,
        #[serde(default)]
        discard: bool,
    },
    DfdEdit {
        edit: crate::dfd::Edit,
    },
    DocumentOpen {
        json: String,
        #[serde(default)]
        discard: bool,
    },
    DocumentSerialize {},
    DocumentSaved {
        revision: u64,
    },
    DocumentMetadata {
        patch: Value,
    },
    DocumentState {},
    NodeTree {},
    ObjectGet {
        id: Id,
    },
    ObjectsMove {
        positions: std::collections::BTreeMap<Id, Point>,
    },
    ObjectsDelete {
        ids: Vec<Id>,
    },
    Navigate {
        diagram: Id,
    },
    NavigateUp {},
    SelectionSet {
        ids: Vec<Id>,
    },
    ViewSet {
        zoom: Option<f64>,
        center: Option<Point>,
        theme: Option<Theme>,
    },
    GridSet {
        enabled: bool,
        spacing: Option<f64>,
    },
    ViewFit {},
    LanguageSet {
        language: String,
    },
    Undo {},
    Redo {},
    Validate {},
    ExportMarkdown {},
    ExportSvg {
        #[serde(default)]
        diagram: Option<Id>,
        #[serde(default)]
        light: bool,
    },
    ExportPdf {
        #[serde(default)]
        all: bool,
        #[serde(default)]
        number_pages: bool,
        #[serde(default)]
        light: bool,
    },
    Transaction {
        commands: Vec<Command>,
    },
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionSpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub read_only: bool,
}
impl Command {
    pub fn name(&self) -> String {
        serde_json::to_value(self).unwrap()["action"]
            .as_str()
            .unwrap()
            .into()
    }
    pub fn edits_document(&self) -> bool {
        matches!(
            self,
            Self::DfdEdit { .. }
                | Self::DocumentMetadata { .. }
                | Self::ObjectsMove { .. }
                | Self::ObjectsDelete { .. }
        )
    }
}
pub fn action_specs() -> Vec<ActionSpec> {
    let schema = serde_json::to_value(schemars::schema_for!(Command)).unwrap();
    schema["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|variant| {
            let name = variant["properties"]["action"]["const"]
                .as_str()
                .or_else(|| variant["properties"]["action"]["enum"][0].as_str())
                .unwrap()
                .to_string();
            let mut input = variant["properties"]["args"].clone();
            if input.is_null() {
                input = json!({"type":"object","properties":{}});
            }
            input["$defs"] = schema["$defs"].clone();
            let read_only = matches!(
                name.as_str(),
                "document_state"
                    | "document_serialize"
                    | "node_tree"
                    | "object_get"
                    | "validate"
                    | "export_markdown"
                    | "export_svg"
                    | "export_pdf"
            );
            ActionSpec {
                name: name.clone(),
                description: format!(
                    "erlu: {}. Coordinates are in millimetres; IDs are stable within the document.",
                    name.replace('_', " ")
                ),
                input_schema: input,
                read_only,
            }
        })
        .collect()
}
pub fn decode_action(name: &str, args: Value) -> Result<Command, serde_json::Error> {
    serde_json::from_value(json!({"action":name,"args":args}))
}
