//! The structured PDF write spec and its JSON shape.

use serde::{Deserialize, Serialize};

use crate::error::DocumentError;

/// Structured content for one written PDF.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfSpec {
    /// Document title (also the first heading).
    pub title: String,
    /// Document author, written into the metadata.
    pub author: String,
    /// Sections in order.
    pub sections: Vec<PdfSection>,
}

/// One section of a written PDF.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfSection {
    /// Section heading. Empty means no heading.
    pub heading: String,
    /// Wrapped body paragraphs.
    pub paragraphs: Vec<String>,
    /// Bullet list items.
    pub bullets: Vec<String>,
    /// Tables in this section.
    pub tables: Vec<PdfTable>,
    /// True when this section starts on a new page.
    pub page_break_before: bool,
}

/// One table: a header row plus data rows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfTable {
    /// Header row cells.
    pub header: Vec<String>,
    /// Data rows; each row is a list of cells.
    pub rows: Vec<Vec<String>>,
}

impl PdfSpec {
    /// Parse a spec from its JSON shape, the shape the
    /// JNI wire receives from the shell.
    pub fn from_json(text: &str) -> Result<PdfSpec, DocumentError> {
        serde_json::from_str(text).map_err(|e| {
            DocumentError::failed(format!(
                "The PDF spec could not be read: {e}. Fix the spec and try again."
            ))
        })
    }
}
