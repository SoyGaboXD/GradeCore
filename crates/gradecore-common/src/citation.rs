use serde::{Deserialize, Serialize};
use std::ops::Range;

/// Input modality from which a syllabus field or rule was extracted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceKind {
    Pdf,
    PlainText,
    ManualFormula,
    Docx,
    Ocr,
}

/// Top-left normalized `[0.0, 1.0]` bounding box relative to page dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NormalizedRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Deterministic confidence level assigned to an extracted field or rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConfidenceLevel {
    High,
    Medium,
    Low,
    AiSuggested,
    UserConfirmed,
}

/// Provenance citation linking an extracted rule or metadata value to its exact source fragment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceCitation {
    pub source_kind: SourceKind,
    pub page_number: Option<u32>,
    pub bounding_box: Option<NormalizedRect>,
    pub char_range: Option<Range<usize>>,
    pub verbatim_snippet: String,
    pub extractor_rule_id: String,
    pub confidence: ConfidenceLevel,
}
