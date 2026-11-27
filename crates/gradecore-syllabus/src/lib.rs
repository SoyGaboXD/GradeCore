#![forbid(unsafe_code)]

use gradecore_common::decimal::opt_decimal_str;
use gradecore_common::{ConfidenceLevel, SourceCitation, SourceKind};
use gradecore_engine::{parse_formula, FormulaNode};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use thiserror::Error;

/// Security and resource guardrails enforced in Stage 0 before/during parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityLimits {
    pub max_pdf_bytes: usize,
    pub max_text_bytes: usize,
    pub max_pages: usize,
    pub timeout_ms: u64,
}

impl Default for SecurityLimits {
    fn default() -> Self {
        Self {
            max_pdf_bytes: 25 * 1024 * 1024, // 25 MB
            max_text_bytes: 512 * 1024,      // 512 KB
            max_pages: 100,
            timeout_ms: 10_000,
        }
    }
}

#[derive(Debug, Error)]
pub enum SyllabusError {
    #[error("input exceeds maximum allowed size ({actual} > {max} bytes)")]
    FileTooLarge { actual: usize, max: usize },

    #[error("PDF page count {actual} exceeds maximum allowed {max}")]
    TooManyPages { actual: usize, max: usize },

    #[error("parsing cancelled by user or caller")]
    Cancelled,

    #[error("parsing timed out after {timeout_ms} ms")]
    Timeout { timeout_ms: u64 },

    #[error("PDF extraction error: {0}")]
    PdfExtraction(String),

    #[error("invalid manual formula: {0}")]
    InvalidFormula(String),
}

/// Raw extracted page text with 1-indexed page number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawPage {
    pub page_number: u32,
    pub text: String,
}

/// Trait abstracting PDF text extraction so backends can be swapped cleanly.
pub trait PdfExtractor: Send + Sync {
    fn extract_pages(
        &self,
        bytes: &[u8],
        limits: &SecurityLimits,
        cancel: &AtomicBool,
    ) -> Result<Vec<RawPage>, SyllabusError>;
}

/// Pure-Rust `pdf_oxide` backend (MIT OR Apache-2.0, zero C/C++ Android NDK friction).
#[derive(Debug, Default, Clone, Copy)]
pub struct PdfOxideExtractor;

impl PdfExtractor for PdfOxideExtractor {
    fn extract_pages(
        &self,
        bytes: &[u8],
        limits: &SecurityLimits,
        cancel: &AtomicBool,
    ) -> Result<Vec<RawPage>, SyllabusError> {
        let start = Instant::now();
        let timeout = Duration::from_millis(limits.timeout_ms);

        let mut doc = pdf_oxide::PdfDocument::from_bytes(bytes.to_vec())
            .map_err(|e| SyllabusError::PdfExtraction(e.to_string()))?;

        let page_count = doc
            .page_count()
            .map_err(|e| SyllabusError::PdfExtraction(e.to_string()))?;

        if page_count > limits.max_pages {
            return Err(SyllabusError::TooManyPages {
                actual: page_count,
                max: limits.max_pages,
            });
        }

        let mut pages = Vec::with_capacity(page_count);
        for idx in 0..page_count {
            if cancel.load(Ordering::Relaxed) {
                return Err(SyllabusError::Cancelled);
            }
            if start.elapsed() > timeout {
                return Err(SyllabusError::Timeout {
                    timeout_ms: limits.timeout_ms,
                });
            }
            let text = doc
                .extract_text(idx)
                .map_err(|e| SyllabusError::PdfExtraction(e.to_string()))?;
            pages.push(RawPage {
                page_number: u32::try_from(idx + 1).unwrap_or(u32::MAX),
                text,
            });
        }

        Ok(pages)
    }
}

/// Input variants supported by Phase 1 / Alpha 0.5 Syllabus Engine.
#[derive(Debug, Clone)]
pub enum SyllabusInput {
    PdfBytes { filename: String, bytes: Vec<u8> },
    PlainText(String),
    ManualFormula(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictSeverity {
    Error,
    Warning,
}

/// An extracted evaluation item with provenance citation (never invents missing weights).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractedEvaluation {
    pub code: String,
    pub label: String,
    /// Weight as a percentage in `[0, 100]` (e.g., `25` for `25%`), or `None` if absent.
    #[serde(default, with = "opt_decimal_str")]
    pub weight_pct: Option<Decimal>,
    pub citation: SourceCitation,
}

/// Conflict detected during Stage 4 deterministic cross-validation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractionConflict {
    pub severity: ConflictSeverity,
    pub code: String,
    pub message: String,
    pub citations: Vec<SourceCitation>,
}

/// Output draft presented to the student for mandatory review and correction before saving.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyllabusDraft {
    pub source_kind: SourceKind,
    pub course_name: Option<String>,
    pub course_code: Option<String>,
    #[serde(default, with = "opt_decimal_str")]
    pub credits: Option<Decimal>,
    pub academic_term: Option<String>,
    pub raw_formula: Option<String>,
    pub evaluations: Vec<ExtractedEvaluation>,
    pub conflicts: Vec<ExtractionConflict>,
    pub warnings: Vec<String>,
    pub page_count: Option<u32>,
}

/// Parses a syllabus from PDF bytes, pasted plain text, or a manual formula.
pub fn parse_syllabus(
    input: SyllabusInput,
    limits: &SecurityLimits,
    cancel: &AtomicBool,
) -> Result<SyllabusDraft, SyllabusError> {
    parse_syllabus_with_extractor(input, &PdfOxideExtractor, limits, cancel)
}

/// Same as `parse_syllabus`, allowing injection of a custom `PdfExtractor` (e.g., in tests).
pub fn parse_syllabus_with_extractor(
    input: SyllabusInput,
    extractor: &dyn PdfExtractor,
    limits: &SecurityLimits,
    cancel: &AtomicBool,
) -> Result<SyllabusDraft, SyllabusError> {
    match input {
        SyllabusInput::PdfBytes { bytes, .. } => {
            if bytes.len() > limits.max_pdf_bytes {
                return Err(SyllabusError::FileTooLarge {
                    actual: bytes.len(),
                    max: limits.max_pdf_bytes,
                });
            }
            let pages = extractor.extract_pages(&bytes, limits, cancel)?;
            let page_count = u32::try_from(pages.len()).ok();
            let non_ws: usize = pages
                .iter()
                .map(|p| p.text.chars().filter(|c| !c.is_whitespace()).count())
                .sum();
            let mut draft = extract_from_pages(&pages, SourceKind::Pdf);
            draft.page_count = page_count;
            if non_ws < 50 {
                draft.warnings.push(
                    "El PDF contiene muy poco texto seleccionable; podría estar escaneado. Usa texto pegado o entrada manual."
                        .to_owned(),
                );
            }
            Ok(draft)
        }
        SyllabusInput::PlainText(text) => {
            if text.len() > limits.max_text_bytes {
                return Err(SyllabusError::FileTooLarge {
                    actual: text.len(),
                    max: limits.max_text_bytes,
                });
            }
            let pages = vec![RawPage {
                page_number: 1,
                text,
            }];
            Ok(extract_from_pages(&pages, SourceKind::PlainText))
        }
        SyllabusInput::ManualFormula(formula) => extract_from_manual_formula(&formula),
    }
}

fn extract_from_manual_formula(formula: &str) -> Result<SyllabusDraft, SyllabusError> {
    let ast = parse_formula(formula).map_err(|e| SyllabusError::InvalidFormula(e.to_string()))?;
    let mut symbols = BTreeSet::new();
    collect_ast_eval_ids(&ast, &mut symbols);

    let weights = extract_linear_weights_from_ast(&ast);
    let mut evaluations = Vec::new();
    for sym in symbols {
        let weight_pct = weights
            .get(&sym)
            .map(|w| (*w * Decimal::from(100)).round_dp(2));
        evaluations.push(ExtractedEvaluation {
            code: sym.clone(),
            label: sym,
            weight_pct,
            citation: SourceCitation {
                source_kind: SourceKind::ManualFormula,
                page_number: None,
                bounding_box: None,
                char_range: Some(0..formula.len()),
                verbatim_snippet: truncate_snippet(formula),
                extractor_rule_id: "manual_formula.v1".to_owned(),
                confidence: ConfidenceLevel::UserConfirmed,
            },
        });
    }

    let mut draft = SyllabusDraft {
        source_kind: SourceKind::ManualFormula,
        course_name: None,
        course_code: None,
        credits: None,
        academic_term: None,
        raw_formula: Some(formula.trim().to_owned()),
        evaluations,
        conflicts: Vec::new(),
        warnings: Vec::new(),
        page_count: None,
    };
    run_stage4_validation(&mut draft);
    Ok(draft)
}

fn extract_from_pages(pages: &[RawPage], kind: SourceKind) -> SyllabusDraft {
    let mut course_name: Option<String> = None;
    let mut course_code: Option<String> = None;
    let mut credits: Option<Decimal> = None;
    let mut academic_term: Option<String> = None;
    let mut raw_formula: Option<String> = None;
    let mut evals_by_code: BTreeMap<String, ExtractedEvaluation> = BTreeMap::new();

    for page in pages {
        let mut offset = 0usize;
        for raw_line in page.text.lines() {
            let line = raw_line.trim();
            let line_len = raw_line.len();
            let char_range = offset..(offset + line_len);
            offset += line_len + 1;

            if line.is_empty() {
                continue;
            }

            // Metadata extraction (never invents missing data)
            if course_name.is_none() {
                if let Some(val) = extract_labeled_value(line, &["ASIGNATURA", "CURSO"]) {
                    course_name = Some(val);
                }
            }
            if course_code.is_none() {
                if let Some(val) = extract_labeled_value(line, &["CÓDIGO", "CODIGO"]) {
                    course_code = Some(val);
                }
            }
            if credits.is_none() {
                if let Some(val) = extract_labeled_value(line, &["CRÉDITOS", "CREDITOS"]) {
                    if let Some(num) = extract_first_decimal(&val) {
                        credits = Some(num);
                    }
                }
            }
            if academic_term.is_none() {
                if let Some(val) = extract_labeled_value(
                    line,
                    &["PERÍODO ACADÉMICO", "PERIODO ACADEMICO", "CICLO"],
                ) {
                    academic_term = Some(val);
                }
            }

            // Formula line detection (e.g., "PF = 0.25*EC1 + 0.25*EC2 + 0.25*EP + 0.25*EF")
            if raw_formula.is_none() && looks_like_formula(line) {
                let normalized = normalize_formula_line(line);
                if let Ok(ast) = parse_formula(&normalized) {
                    raw_formula = Some(normalized.clone());
                    let weights = extract_linear_weights_from_ast(&ast);
                    for (code, w) in weights {
                        let pct = (w * Decimal::from(100)).round_dp(2);
                        evals_by_code
                            .entry(code.clone())
                            .or_insert_with(|| ExtractedEvaluation {
                                code: code.clone(),
                                label: default_label_for_code(&code),
                                weight_pct: Some(pct),
                                citation: SourceCitation {
                                    source_kind: kind,
                                    page_number: Some(page.page_number),
                                    bounding_box: None,
                                    char_range: Some(char_range.clone()),
                                    verbatim_snippet: truncate_snippet(line),
                                    extractor_rule_id: "formula.weighted_sum.v1".to_owned(),
                                    confidence: ConfidenceLevel::High,
                                },
                            });
                    }
                }
            }

            // Evaluation row detection (e.g., "EC1 Evaluación Continua 1 25%" or "Examen Parcial (EP) 30%")
            if let Some((code, label, pct)) = parse_evaluation_row(line) {
                evals_by_code
                    .entry(code.clone())
                    .and_modify(|existing| {
                        if existing.label == existing.code && label != code {
                            existing.label.clone_from(&label);
                        }
                        if existing.weight_pct.is_none() {
                            existing.weight_pct = pct;
                        }
                    })
                    .or_insert_with(|| ExtractedEvaluation {
                        code,
                        label,
                        weight_pct: pct,
                        citation: SourceCitation {
                            source_kind: kind,
                            page_number: Some(page.page_number),
                            bounding_box: None,
                            char_range: Some(char_range),
                            verbatim_snippet: truncate_snippet(line),
                            extractor_rule_id: "table.eval_row.v1".to_owned(),
                            confidence: if pct.is_some() {
                                ConfidenceLevel::High
                            } else {
                                ConfidenceLevel::Medium
                            },
                        },
                    });
            }
        }
    }

    let mut draft = SyllabusDraft {
        source_kind: kind,
        course_name,
        course_code,
        credits,
        academic_term,
        raw_formula,
        evaluations: evals_by_code.into_values().collect(),
        conflicts: Vec::new(),
        warnings: Vec::new(),
        page_count: None,
    };

    if draft.evaluations.is_empty() {
        draft.warnings.push(
            "No se detectaron evaluaciones automáticamente. Puedes ingresar los porcentajes o la fórmula manualmente."
                .to_owned(),
        );
    }

    run_stage4_validation(&mut draft);
    draft
}

fn run_stage4_validation(draft: &mut SyllabusDraft) {
    if draft.evaluations.is_empty() {
        return;
    }

    let mut weight_sum = Decimal::ZERO;
    let mut missing_weights = 0usize;
    for ev in &draft.evaluations {
        if let Some(w) = ev.weight_pct {
            weight_sum += w;
        } else {
            missing_weights += 1;
        }
    }

    if missing_weights > 0 {
        draft.conflicts.push(ExtractionConflict {
            severity: ConflictSeverity::Warning,
            code: "MISSING_WEIGHTS".to_owned(),
            message: format!(
                "{missing_weights} evaluación(es) no tienen porcentaje detectado. Debes confirmarlo manualmente."
            ),
            citations: Vec::new(),
        });
    } else if (weight_sum - Decimal::from(100)).abs() > Decimal::new(1, 2) {
        draft.conflicts.push(ExtractionConflict {
            severity: ConflictSeverity::Error,
            code: "WEIGHT_SUM_MISMATCH".to_owned(),
            message: format!(
                "Los porcentajes extraídos suman {weight_sum}% (deben sumar 100%). Revisa y corrige antes de guardar."
            ),
            citations: draft
                .evaluations
                .iter()
                .map(|e| e.citation.clone())
                .collect(),
        });
    }
}

fn extract_labeled_value(line: &str, labels: &[&str]) -> Option<String> {
    let upper = line.to_uppercase();
    for label in labels {
        let prefix = format!("{label}:");
        if let Some(idx) = upper.find(&prefix) {
            let after = line[idx + prefix.len()..].trim();
            if !after.is_empty() {
                return Some(after.to_owned());
            }
        }
    }
    None
}

fn extract_first_decimal(s: &str) -> Option<Decimal> {
    for token in s.split_whitespace() {
        let cleaned = token
            .trim_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
            .replace(',', ".");
        if let Ok(d) = Decimal::from_str(&cleaned) {
            return Some(d);
        }
    }
    None
}

fn looks_like_formula(line: &str) -> bool {
    let upper = line.to_uppercase();
    (upper.contains("PF") || upper.contains("NF") || upper.contains("PROMEDIO FINAL"))
        && line.contains('=')
        && (line.contains('+') || line.contains('*') || line.contains('%'))
}

fn normalize_formula_line(line: &str) -> String {
    let s = line.replace('×', "*").replace('·', "*").replace(',', ".");
    let rhs = if let Some((_, r)) = s.split_once('=') {
        format!("PF = {}", r.trim())
    } else {
        s
    };
    rhs
}

fn parse_evaluation_row(line: &str) -> Option<(String, String, Option<Decimal>)> {
    // Look for a percentage token like "25%" or "30 %"
    let pct = extract_percentage(line);
    let upper = line.to_uppercase();

    // Check known Peruvian university evaluation codes
    let known_codes = [
        ("EC1", "Evaluación Continua 1"),
        ("EC2", "Evaluación Continua 2"),
        ("EC3", "Evaluación Continua 3"),
        ("EC4", "Evaluación Continua 4"),
        ("PC1", "Práctica Calificada 1"),
        ("PC2", "Práctica Calificada 2"),
        ("PC3", "Práctica Calificada 3"),
        ("PC4", "Práctica Calificada 4"),
        ("TA1", "Tarea Académica 1"),
        ("TA2", "Tarea Académica 2"),
        ("EP", "Examen Parcial"),
        ("EF", "Examen Final"),
        ("EA", "Evaluación Parcial"),
        ("EB", "Evaluación Final"),
        ("TF", "Trabajo Final"),
        ("TB", "Trabajo"),
        ("EC", "Evaluación Continua"),
        ("PC", "Prácticas Calificadas"),
        ("LB", "Laboratorio"),
    ];

    for (code, default_label) in known_codes {
        let has_code = upper
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| tok == code);
        if has_code && pct.is_some() {
            return Some((code.to_owned(), default_label.to_owned(), pct));
        }
    }

    // Fallback: match Spanish evaluation names even without short code
    if let Some(p) = pct {
        if upper.contains("EXAMEN PARCIAL") {
            return Some(("EP".to_owned(), "Examen Parcial".to_owned(), Some(p)));
        }
        if upper.contains("EXAMEN FINAL") {
            return Some(("EF".to_owned(), "Examen Final".to_owned(), Some(p)));
        }
        if upper.contains("TRABAJO FINAL") {
            return Some(("TF".to_owned(), "Trabajo Final".to_owned(), Some(p)));
        }
        if upper.contains("EVALUACIÓN CONTINUA") || upper.contains("EVALUACION CONTINUA") {
            return Some(("EC".to_owned(), "Evaluación Continua".to_owned(), Some(p)));
        }
    }

    None
}

fn extract_percentage(line: &str) -> Option<Decimal> {
    let bytes = line.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'%' {
            let mut start = idx;
            while start > 0 && bytes[start - 1].is_ascii_whitespace() {
                start -= 1;
            }
            let end_num = start;
            while start > 0
                && (bytes[start - 1].is_ascii_digit()
                    || bytes[start - 1] == b'.'
                    || bytes[start - 1] == b',')
            {
                start -= 1;
            }
            if start < end_num {
                let raw = line[start..end_num].replace(',', ".");
                if let Ok(d) = Decimal::from_str(&raw) {
                    if d > Decimal::ZERO && d <= Decimal::from(100) {
                        return Some(d);
                    }
                }
            }
        }
    }
    None
}

fn default_label_for_code(code: &str) -> String {
    match code {
        "EP" => "Examen Parcial".to_owned(),
        "EF" => "Examen Final".to_owned(),
        "EC1" => "Evaluación Continua 1".to_owned(),
        "EC2" => "Evaluación Continua 2".to_owned(),
        "EC3" => "Evaluación Continua 3".to_owned(),
        "EC4" => "Evaluación Continua 4".to_owned(),
        "EC" => "Evaluación Continua".to_owned(),
        "TF" => "Trabajo Final".to_owned(),
        other => other.to_owned(),
    }
}

fn collect_ast_eval_ids(node: &FormulaNode, out: &mut BTreeSet<String>) {
    match node {
        FormulaNode::EvalRef { eval_id, .. } | FormulaNode::OptionalEval { eval_id, .. } => {
            out.insert(eval_id.as_str().to_owned());
        }
        FormulaNode::Constant { .. } => {}
        FormulaNode::WeightedAverage { items, .. } | FormulaNode::DropExtremes { items, .. } => {
            for item in items {
                collect_ast_eval_ids(&item.node, out);
            }
        }
        FormulaNode::SimpleAverage { items, .. } => {
            for child in items {
                collect_ast_eval_ids(child, out);
            }
        }
        FormulaNode::Group { child, .. }
        | FormulaNode::Clamp { child, .. }
        | FormulaNode::Round { child, .. }
        | FormulaNode::Substitute { inner: child, .. } => collect_ast_eval_ids(child, out),
        FormulaNode::Adjustment { base, delta, .. } => {
            collect_ast_eval_ids(base, out);
            collect_ast_eval_ids(delta, out);
        }
        FormulaNode::MinScoreGate {
            target, subject, ..
        } => {
            collect_ast_eval_ids(target, out);
            collect_ast_eval_ids(subject, out);
        }
        FormulaNode::Conditional {
            then_branch,
            else_branch,
            ..
        } => {
            collect_ast_eval_ids(then_branch, out);
            collect_ast_eval_ids(else_branch, out);
        }
        FormulaNode::BinaryOp { lhs, rhs, .. } => {
            collect_ast_eval_ids(lhs, out);
            collect_ast_eval_ids(rhs, out);
        }
    }
}

fn extract_linear_weights_from_ast(node: &FormulaNode) -> BTreeMap<String, Decimal> {
    let mut weights = BTreeMap::new();
    fn walk(node: &FormulaNode, scale: Decimal, out: &mut BTreeMap<String, Decimal>) {
        match node {
            FormulaNode::BinaryOp {
                op: gradecore_engine::BinaryOpKind::Add,
                lhs,
                rhs,
                ..
            } => {
                walk(lhs, scale, out);
                walk(rhs, scale, out);
            }
            FormulaNode::BinaryOp {
                op: gradecore_engine::BinaryOpKind::Mul,
                lhs,
                rhs,
                ..
            } => match (lhs.as_ref(), rhs.as_ref()) {
                (FormulaNode::Constant { value, .. }, other)
                | (other, FormulaNode::Constant { value, .. }) => {
                    walk(other, scale * *value, out);
                }
                _ => {}
            },
            FormulaNode::EvalRef { eval_id, .. } => {
                *out.entry(eval_id.as_str().to_owned())
                    .or_insert(Decimal::ZERO) += scale;
            }
            _ => {}
        }
    }
    walk(node, Decimal::ONE, &mut weights);
    weights
}

fn truncate_snippet(s: &str) -> String {
    s.chars().take(240).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_ulima_style_plain_text_syllabus_and_citations() {
        let text = "\
ASIGNATURA: Cálculo II
CÓDIGO: 650012
CRÉDITOS: 4
PERÍODO ACADÉMICO: 2026-1

SISTEMA DE EVALUACIÓN
EC1 Evaluación Continua 1 25%
EC2 Evaluación Continua 2 25%
EP Examen Parcial 25%
EF Examen Final 25%
PF = 0.25 * EC1 + 0.25 * EC2 + 0.25 * EP + 0.25 * EF
";
        let cancel = AtomicBool::new(false);
        let draft = parse_syllabus(
            SyllabusInput::PlainText(text.to_owned()),
            &SecurityLimits::default(),
            &cancel,
        )
        .expect("parse");

        assert_eq!(draft.course_name.as_deref(), Some("Cálculo II"));
        assert_eq!(draft.course_code.as_deref(), Some("650012"));
        assert_eq!(draft.credits, Some(Decimal::from(4)));
        assert_eq!(draft.evaluations.len(), 4);
        assert!(draft.conflicts.is_empty());
    }

    #[test]
    fn detects_weight_sum_mismatch_without_inventing_data() {
        let text = "EC1 Evaluación Continua 1 30%\nEP Examen Parcial 30%\n";
        let cancel = AtomicBool::new(false);
        let draft = parse_syllabus(
            SyllabusInput::PlainText(text.to_owned()),
            &SecurityLimits::default(),
            &cancel,
        )
        .expect("parse");

        assert_eq!(draft.evaluations.len(), 2);
        assert!(draft
            .conflicts
            .iter()
            .any(|c| c.code == "WEIGHT_SUM_MISMATCH" && c.severity == ConflictSeverity::Error));
    }

    #[test]
    fn manual_formula_entry_extracts_symbols_and_weights() {
        let cancel = AtomicBool::new(false);
        let draft = parse_syllabus(
            SyllabusInput::ManualFormula("PF = 0.30 * EP + 0.30 * EF + 0.40 * EC1".to_owned()),
            &SecurityLimits::default(),
            &cancel,
        )
        .expect("manual");
        assert_eq!(draft.evaluations.len(), 3);
        assert!(draft.conflicts.is_empty());
    }
}
