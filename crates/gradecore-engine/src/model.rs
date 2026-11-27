use crate::ast::FormulaNode;
use gradecore_common::decimal::opt_decimal_str;
use gradecore_common::{EvalId, GradeStatus};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Grading scale configuration for a course or institution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeScale {
    #[serde(with = "rust_decimal::serde::str")]
    pub min: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub max: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub passing_grade: Decimal,
    pub allow_extra_credit: bool,
    /// Minimum gradable increment used by simulation solvers (e.g., `0.01`, `0.5`, `1`).
    #[serde(with = "rust_decimal::serde::str")]
    pub step: Decimal,
}

impl GradeScale {
    /// Standard Peruvian vigesimal scale (0–20, passing grade 11, step 0.01) per ULima RGE 2026 Art. 45.
    pub fn ulima_vigesimal() -> Self {
        Self {
            min: Decimal::ZERO,
            max: Decimal::from(20),
            passing_grade: Decimal::from(11),
            allow_extra_credit: false,
            step: Decimal::new(1, 2), // 0.01
        }
    }
}

/// Configurable decimal rounding strategies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoundingMode {
    /// Midpoint away from zero (`10.50 -> 11`, ULima RGE 2026 Art. 45).
    HalfUp,
    /// Banker's rounding (midpoint to nearest even).
    HalfEven,
    /// Floor toward negative infinity.
    Floor,
    /// Ceiling toward positive infinity.
    Ceiling,
    /// Truncate toward zero.
    Truncate,
}

impl RoundingMode {
    /// Converts to `rust_decimal::RoundingStrategy`.
    pub const fn to_strategy(self) -> RoundingStrategy {
        match self {
            Self::HalfUp => RoundingStrategy::MidpointAwayFromZero,
            Self::HalfEven => RoundingStrategy::MidpointNearestEven,
            Self::Floor => RoundingStrategy::ToNegativeInfinity,
            Self::Ceiling => RoundingStrategy::ToPositiveInfinity,
            Self::Truncate => RoundingStrategy::ToZero,
        }
    }
}

/// Rounding rule pairing a rounding mode with a decimal scale (number of decimal places).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RoundingPolicy {
    pub mode: RoundingMode,
    pub scale: u32,
}

impl RoundingPolicy {
    /// ULima final course rounding policy: `HalfUp` to 0 decimals (`10.5 -> 11`, RGE 2026 Art. 45).
    pub const fn ulima_final() -> Self {
        Self {
            mode: RoundingMode::HalfUp,
            scale: 0,
        }
    }

    /// Applies this rounding policy to a `Decimal`.
    pub fn apply(self, value: Decimal) -> Decimal {
        value.round_dp_with_strategy(self.scale, self.mode.to_strategy())
    }
}

/// Controls when intermediate rounding policies inside the AST are applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoundingScope {
    /// Every node with an attached `RoundingPolicy` rounds its output.
    PerStage,
    /// Full 28-digit `Decimal` precision internally; single final round at root.
    FinalOnly,
    /// Explicit `FormulaNode::Round` nodes apply; group/average node policies are ignored until root.
    Hybrid,
}

/// Metadata definition for a single leaf evaluation in a course.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluationDef {
    pub id: EvalId,
    pub label: String,
    pub is_optional: bool,
    pub allow_extra_credit: bool,
}

impl EvaluationDef {
    /// Creates a standard required evaluation definition.
    pub fn required(id: impl Into<EvalId>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            is_optional: false,
            allow_extra_credit: false,
        }
    }
}

/// Complete declarative grading schema for a single course.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourseSchema {
    pub scale: GradeScale,
    pub final_rounding: Option<RoundingPolicy>,
    pub rounding_scope: RoundingScope,
    pub evaluations: Vec<EvaluationDef>,
    pub root: FormulaNode,
}

/// Deterministic map of evaluation statuses for a course (`BTreeMap` ensures deterministic iteration).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalInputs {
    pub grades: BTreeMap<EvalId, GradeStatus>,
}

impl EvalInputs {
    /// Creates an empty input map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a grade status for `eval_id`.
    pub fn set(&mut self, eval_id: impl Into<EvalId>, status: GradeStatus) {
        self.grades.insert(eval_id.into(), status);
    }

    /// Returns the status for `eval_id`, defaulting to `GradeStatus::Pending` if absent.
    pub fn get_or_pending(&self, eval_id: &EvalId) -> GradeStatus {
        self.grades
            .get(eval_id)
            .cloned()
            .unwrap_or(GradeStatus::Pending)
    }
}

/// Academic status of a course for credit-weighted term average calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TermCourseStatus {
    InProgress,
    Passed,
    Failed,
    Pending,
    Withdrawn,
    PassFailOnly,
}

/// Summary of a course used to compute credit-weighted term averages (PPS / PPA).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourseSummary {
    pub code: String,
    pub name: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub credits: Decimal,
    pub status: TermCourseStatus,
    #[serde(default, with = "opt_decimal_str")]
    pub current_grade: Option<Decimal>,
    #[serde(default, with = "opt_decimal_str")]
    pub projected_grade: Option<Decimal>,
}

/// Credit-weighted average summary for an academic term.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TermWeightedAverage {
    #[serde(default, with = "opt_decimal_str")]
    pub current_average: Option<Decimal>,
    #[serde(default, with = "opt_decimal_str")]
    pub projected_average: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str")]
    pub counted_credits_current: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub counted_credits_projected: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub excluded_credits: Decimal,
}
