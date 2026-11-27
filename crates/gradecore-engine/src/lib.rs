#![forbid(unsafe_code)]

pub mod ast;
pub mod error;
pub mod eval;
pub mod model;
pub mod parser;
pub mod simulator;
pub mod validate;

pub use ast::{
    BinaryOpKind, CmpOp, Condition, DropAggregation, DropDirection, FormulaNode,
    GateFailureAction, SubstitutePolicy, WeightedItem,
};
pub use error::{EvalError, ParseError, SimError, ValidationError};
pub use eval::{
    evaluate, EvalMode, EvalResult, GateFailure, PassStatus, TraceExclusion, TraceInput, TraceNode,
};
pub use model::{
    CourseSchema, CourseSummary, EvalInputs, EvaluationDef, GradeScale, RoundingMode,
    RoundingPolicy, RoundingScope, TermCourseStatus, TermWeightedAverage,
};
pub use parser::parse_formula;
pub use simulator::{
    analyze_monotonicity, simulate, solve_multi_pending, solve_uniform_target,
    term_weighted_average, EvalSensitivity, FeasibilityStatus, FeasibleScenario,
    MonotonicityClass, MultiPendingQuery, MultiPendingReport, MultiPendingStrategy,
    ProjectedResult, RequiredGradeSolution, SimulationQuery, SimulationReport,
    DEFAULT_MAX_SCAN_POINTS, MAX_SOLVER_PENDING_VARS,
};
pub use validate::{
    validate_inputs, validate_schema, ValidatedSchema, MAX_AST_DEPTH, MAX_AST_NODES,
    MAX_EVALUATIONS, MAX_FORMULA_LEN,
};
