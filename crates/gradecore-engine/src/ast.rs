use crate::model::RoundingPolicy;
use gradecore_common::decimal::opt_decimal_str;
use gradecore_common::{EvalId, NodeId, StatusKind};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// A child expression paired with a non-negative decimal weight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeightedItem {
    #[serde(with = "rust_decimal::serde::str")]
    pub weight: Decimal,
    pub node: FormulaNode,
}

/// Direction for dropping extreme evaluation scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DropDirection {
    Lowest,
    Highest,
}

/// Aggregation method applied to remaining items after dropping extremes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DropAggregation {
    SimpleAverage,
    WeightedAverage,
}

/// Policy governing how a substitutory exam (`Sustitutorio`) replaces target evaluations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubstitutePolicy {
    /// Always replaces the lowest-scoring eligible target.
    ReplaceLowest,
    /// Replaces a specific target evaluation.
    ReplaceSpecific(EvalId),
    /// Replaces the lowest-scoring eligible target only if the substitute score is strictly higher.
    ReplaceLowestIfHigher,
}

/// Action triggered when a `MinScoreGate` requirement is not met.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GateFailureAction {
    /// Caps the subject grade at the specified maximum (e.g., `10`).
    CapAt(#[serde(with = "rust_decimal::serde::str")] Decimal),
    /// Forces failure and overrides the grade to the specified value.
    ForceFail(#[serde(with = "rust_decimal::serde::str")] Decimal),
    /// Records the gate failure (causing overall fail status) without altering the numeric score.
    FlagOnly,
}

/// Comparison operators for safe conditional predicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CmpOp {
    Lt,
    Lte,
    Eq,
    Neq,
    Gte,
    Gt,
}

/// Safe, non-Turing-complete boolean predicate for academic rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "pred")]
pub enum Condition {
    Compare {
        lhs: Box<FormulaNode>,
        op: CmpOp,
        rhs: Box<FormulaNode>,
    },
    StatusIs {
        eval_id: EvalId,
        status_kind: StatusKind,
    },
    And(Vec<Condition>),
    Or(Vec<Condition>),
    Not(Box<Condition>),
}

/// Safe binary arithmetic operators for custom academic formulas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BinaryOpKind {
    Add,
    Sub,
    Mul,
    Div,
    Min,
    Max,
}

/// Closed, declarative, side-effect-free AST representing a course grading formula.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FormulaNode {
    /// Direct reference to a leaf evaluation (e.g., `"EP"`, `"EF"`, `"PC1"`).
    EvalRef { id: NodeId, eval_id: EvalId },

    /// Constant decimal literal.
    Constant {
        id: NodeId,
        #[serde(with = "rust_decimal::serde::str")]
        value: Decimal,
    },

    /// Weighted average: `sum(w_i * v_i) / denom`.
    WeightedAverage {
        id: NodeId,
        label: String,
        items: Vec<WeightedItem>,
        normalize_weights: bool,
        #[serde(default, with = "opt_decimal_str")]
        expected_weight_sum: Option<Decimal>,
        rounding: Option<RoundingPolicy>,
    },

    /// Unweighted arithmetic mean over active items.
    SimpleAverage {
        id: NodeId,
        label: String,
        items: Vec<FormulaNode>,
        rounding: Option<RoundingPolicy>,
    },

    /// Named evaluation group for nested hierarchies (e.g., `"Evaluación Continua"`).
    Group {
        id: NodeId,
        label: String,
        child: Box<FormulaNode>,
        rounding: Option<RoundingPolicy>,
    },

    /// Drops the N lowest (or highest) active child values before aggregating.
    DropExtremes {
        id: NodeId,
        label: String,
        direction: DropDirection,
        count: usize,
        items: Vec<WeightedItem>,
        min_remaining: usize,
        aggregation: DropAggregation,
        rounding: Option<RoundingPolicy>,
    },

    /// Substitutory exam (`Sustitutorio`): replaces a target evaluation inside `inner`.
    Substitute {
        id: NodeId,
        label: String,
        substitute_eval: EvalId,
        targets: Vec<EvalId>,
        policy: SubstitutePolicy,
        condition: Option<Condition>,
        inner: Box<FormulaNode>,
    },

    /// Additive bonus (positive delta) or subtractive penalty (negative delta) with optional clamp.
    Adjustment {
        id: NodeId,
        label: String,
        base: Box<FormulaNode>,
        delta: Box<FormulaNode>,
        #[serde(default, with = "opt_decimal_str")]
        clamp_min: Option<Decimal>,
        #[serde(default, with = "opt_decimal_str")]
        clamp_max: Option<Decimal>,
    },

    /// Explicit clamping to `[min, max]`.
    Clamp {
        id: NodeId,
        child: Box<FormulaNode>,
        #[serde(with = "rust_decimal::serde::str")]
        min: Decimal,
        #[serde(with = "rust_decimal::serde::str")]
        max: Decimal,
    },

    /// Explicit rounding stage.
    Round {
        id: NodeId,
        child: Box<FormulaNode>,
        policy: RoundingPolicy,
    },

    /// Minimum score requirement per evaluation or group (e.g. final exam >= 8).
    MinScoreGate {
        id: NodeId,
        label: String,
        target: Box<FormulaNode>,
        #[serde(with = "rust_decimal::serde::str")]
        min_required: Decimal,
        subject: Box<FormulaNode>,
        on_fail: GateFailureAction,
    },

    /// Optional evaluation: never penalized if `Pending` or `Annulled`.
    OptionalEval {
        id: NodeId,
        eval_id: EvalId,
        include_if_improves: bool,
    },

    /// Safe conditional branching for custom academic rules.
    Conditional {
        id: NodeId,
        condition: Condition,
        then_branch: Box<FormulaNode>,
        else_branch: Box<FormulaNode>,
    },

    /// Safe binary arithmetic operation.
    BinaryOp {
        id: NodeId,
        op: BinaryOpKind,
        lhs: Box<FormulaNode>,
        rhs: Box<FormulaNode>,
    },
}

impl FormulaNode {
    /// Returns the `NodeId` of this AST node.
    pub const fn node_id(&self) -> &NodeId {
        match self {
            Self::EvalRef { id, .. }
            | Self::Constant { id, .. }
            | Self::WeightedAverage { id, .. }
            | Self::SimpleAverage { id, .. }
            | Self::Group { id, .. }
            | Self::DropExtremes { id, .. }
            | Self::Substitute { id, .. }
            | Self::Adjustment { id, .. }
            | Self::Clamp { id, .. }
            | Self::Round { id, .. }
            | Self::MinScoreGate { id, .. }
            | Self::OptionalEval { id, .. }
            | Self::Conditional { id, .. }
            | Self::BinaryOp { id, .. } => id,
        }
    }
}
