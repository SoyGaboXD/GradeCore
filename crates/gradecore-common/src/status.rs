use crate::decimal::opt_decimal_str;
use crate::ids::EvalId;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Semantic status of an evaluation's grade.
///
/// Strictly differentiates recorded grades, pending evaluations, hypothetical what-if scores,
/// explicit zeros, annulled/excused items, and substituted evaluations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", content = "data")]
pub enum GradeStatus {
    /// Officially graded evaluation. Counts in numerator and evaluated weight.
    Recorded(#[serde(with = "rust_decimal::serde::str")] Decimal),
    /// Not yet graded. Excluded from current average; solved by the Simulator.
    Pending,
    /// User what-if value. Included in projections, isolated from recorded grades.
    Hypothetical(#[serde(with = "rust_decimal::serde::str")] Decimal),
    /// Explicit zero (e.g., missed exam / unexcused absence / Art. 41 / Art. 50 / Art. 51).
    /// Counts as `0` in numerator AND in evaluated weight.
    Zero,
    /// Voided or excused evaluation. Excluded from numerator AND denominator.
    Annulled,
    /// Replaced by a substitutory exam. Original score preserved for audit/trace; excluded from sum.
    Substituted {
        #[serde(default, with = "opt_decimal_str")]
        original: Option<Decimal>,
        replaced_by: EvalId,
    },
}

/// Discriminant-only companion enum for `GradeStatus` (used in AST predicates).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StatusKind {
    Recorded,
    Pending,
    Hypothetical,
    Zero,
    Annulled,
    Substituted,
}

impl GradeStatus {
    /// Returns the status kind discriminant.
    pub const fn kind(&self) -> StatusKind {
        match self {
            Self::Recorded(_) => StatusKind::Recorded,
            Self::Pending => StatusKind::Pending,
            Self::Hypothetical(_) => StatusKind::Hypothetical,
            Self::Zero => StatusKind::Zero,
            Self::Annulled => StatusKind::Annulled,
            Self::Substituted { .. } => StatusKind::Substituted,
        }
    }

    /// Returns the numeric score if this status carries an active numeric value.
    pub fn numeric_score(&self) -> Option<Decimal> {
        match self {
            Self::Recorded(v) | Self::Hypothetical(v) => Some(*v),
            Self::Zero => Some(Decimal::ZERO),
            Self::Pending | Self::Annulled | Self::Substituted { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn grade_status_serializes_decimal_as_string() {
        let s = GradeStatus::Recorded(Decimal::from_str("14.75").expect("valid"));
        let json = serde_json::to_string(&s).expect("serialize");
        assert!(json.contains("\"14.75\""));
        let parsed: GradeStatus = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, s);
    }
}
