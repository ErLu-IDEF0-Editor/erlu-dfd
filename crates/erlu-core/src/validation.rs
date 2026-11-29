use crate::Id;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: String,
    pub code: String,
    pub diagram: Id,
    pub object: Option<Id>,
    pub message: String,
    /// Published source (which may be informative) or the editor's own checks.
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub reference: Option<String>,
}
