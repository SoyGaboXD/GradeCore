use gradecore_common::{AppError, ErrorCode, EvalId, NodeId};
use rust_decimal::Decimal;
use thiserror::Error;

/// Errors produced during schema or input pre-flight validation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ValidationError {
    #[error("invalid evaluation identifier '{eval_id}': {reason}")]
    InvalidEvalId { eval_id: String, reason: String },

    #[error("duplicate evaluation identifier '{eval_id}'")]
    DuplicateEvalId { eval_id: EvalId },

    #[error("duplicate AST node identifier '{node_id}'")]
    DuplicateNodeId { node_id: NodeId },

    #[error("unknown evaluation identifier '{eval_id}' referenced by node '{node_id}'")]
    UnknownEvalId { node_id: NodeId, eval_id: EvalId },

    #[error("invalid grade scale: min ({min}) must be < max ({max}), passing ({passing}) in [min, max], step ({step}) > 0")]
    InvalidGradeScale {
        min: Decimal,
        max: Decimal,
        passing: Decimal,
        step: Decimal,
    },

    #[error("negative weight ({weight}) in node '{node_id}'")]
    NegativeWeight { node_id: NodeId, weight: Decimal },

    #[error("weight sum mismatch in node '{node_id}': actual {actual}, expected {expected}")]
    WeightSumMismatch {
        node_id: NodeId,
        actual: Decimal,
        expected: Decimal,
    },

    #[error("empty item list in node '{node_id}'")]
    EmptyItems { node_id: NodeId },

    #[error("static division by zero in node '{node_id}'")]
    StaticDivisionByZero { node_id: NodeId },

    #[error("grade out of range for '{eval_id}': {value} not in [{min}, {max}]")]
    GradeOutOfRange {
        eval_id: EvalId,
        value: Decimal,
        min: Decimal,
        max: Decimal,
    },

    #[error("substitute node '{node_id}' cannot target its own substitute_eval '{eval_id}'")]
    SubstituteSelfTarget { node_id: NodeId, eval_id: EvalId },

    #[error("substitute node '{node_id}' must declare at least one target")]
    SubstituteEmptyTargets { node_id: NodeId },

    #[error("circular dependency detected: {cycle:?}")]
    CircularReference { cycle: Vec<String> },

    #[error("drop count ({drop_count}) leaves fewer than min_remaining ({min_remaining}) of {total_items} items in node '{node_id}'")]
    InvalidDropCount {
        node_id: NodeId,
        drop_count: usize,
        min_remaining: usize,
        total_items: usize,
    },

    #[error("invalid clamp bounds in node '{node_id}': min ({min}) > max ({max})")]
    InvalidClampBounds {
        node_id: NodeId,
        min: Decimal,
        max: Decimal,
    },

    #[error("AST depth {actual} exceeds maximum allowed {max}")]
    MaxAstDepthExceeded { actual: usize, max: usize },

    #[error("AST node count {actual} exceeds maximum allowed {max}")]
    MaxAstNodesExceeded { actual: usize, max: usize },

    #[error("evaluation count {actual} exceeds maximum allowed {max}")]
    MaxEvaluationsExceeded { actual: usize, max: usize },
}

/// Errors produced when parsing a custom academic formula string into a `FormulaNode` AST.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseError {
    #[error("formula is empty")]
    EmptyFormula,

    #[error("formula length {actual} exceeds maximum allowed {max}")]
    FormulaTooLong { actual: usize, max: usize },

    #[error("unexpected character '{ch}' at byte offset {pos}")]
    UnexpectedChar { ch: char, pos: usize },

    #[error("unexpected token '{found}' at byte offset {pos}, expected {expected}")]
    UnexpectedToken {
        found: String,
        expected: String,
        pos: usize,
    },

    #[error("invalid decimal literal '{literal}' at byte offset {pos}")]
    InvalidNumber { literal: String, pos: usize },

    #[error("unknown function '{name}' at byte offset {pos}")]
    UnknownFunction { name: String, pos: usize },

    #[error("invalid argument count for function '{name}': expected {expected}, found {actual}")]
    InvalidArgCount {
        name: String,
        expected: String,
        actual: usize,
    },

    #[error("invalid argument for function '{name}': {reason}")]
    InvalidArg { name: String, reason: String },

    #[error("nesting depth exceeds maximum allowed {max}")]
    MaxDepthExceeded { max: usize },

    #[error("AST node count exceeds maximum allowed {max}")]
    MaxNodesExceeded { max: usize },
}

/// Errors produced during deterministic AST evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EvalError {
    #[error("division by zero in node '{node_id}'")]
    ZeroDenominator { node_id: NodeId },

    #[error("decimal arithmetic overflow in node '{node_id}'")]
    DecimalOverflow { node_id: NodeId },

    #[error("insufficient active data to evaluate node '{node_id}'")]
    InsufficientData { node_id: NodeId },

    #[error("unknown evaluation '{eval_id}' in node '{node_id}'")]
    UnknownEval { node_id: NodeId, eval_id: EvalId },

    #[error("input validation failed: {0:?}")]
    InvalidInputs(Vec<ValidationError>),
}

/// Errors produced by the academic simulator.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SimError {
    #[error("evaluation error: {0}")]
    Eval(#[from] EvalError),

    #[error("invalid simulation configuration: {0}")]
    InvalidConfig(String),
}

impl From<ValidationError> for AppError {
    fn from(err: ValidationError) -> Self {
        Self::new(ErrorCode::Validation, err.to_string())
    }
}

impl From<ParseError> for AppError {
    fn from(err: ParseError) -> Self {
        Self::new(ErrorCode::Parse, err.to_string())
    }
}

impl From<EvalError> for AppError {
    fn from(err: EvalError) -> Self {
        Self::new(ErrorCode::Evaluation, err.to_string())
    }
}

impl From<SimError> for AppError {
    fn from(err: SimError) -> Self {
        Self::new(ErrorCode::Simulation, err.to_string())
    }
}
