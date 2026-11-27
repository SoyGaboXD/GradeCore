use crate::ast::{BinaryOpKind, FormulaNode, GateFailureAction, SubstitutePolicy};
use crate::error::{EvalError, SimError};
use crate::eval::{evaluate_unchecked, EvalMode, EvalResult, PassStatus};
use crate::model::{
    CourseSummary, EvalInputs, RoundingPolicy, TermCourseStatus, TermWeightedAverage,
};
use crate::validate::{validate_inputs, ValidatedSchema};
use gradecore_common::decimal::opt_decimal_str;
use gradecore_common::{EvalId, GradeStatus};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Maximum number of pending variables handled by multi-pending combinatorial solvers.
pub const MAX_SOLVER_PENDING_VARS: usize = 12;

/// Default maximum lattice points evaluated during bounded exhaustive scans for non-monotonic formulas.
pub const DEFAULT_MAX_SCAN_POINTS: usize = 4096;

/// Static monotonicity classification of a formula with respect to pending evaluations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MonotonicityClass {
    /// Provably monotonically non-decreasing in all pending variables: exact binary search is sound.
    MonotonicNonDecreasing,
    /// Cannot be statically guaranteed monotonic: requires bounded exhaustive search.
    PotentiallyNonMonotonic,
}

/// Solver method used to obtain a feasibility result (for full explainability).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SolverMethod {
    ExactBinarySearch,
    BoundedExhaustiveScan,
    DirectEvaluation,
}

/// Exact required uniform score solution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequiredGradeSolution {
    #[serde(with = "rust_decimal::serde::str")]
    pub required_score: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub resulting_final_grade: Decimal,
    pub method: SolverMethod,
    pub explanation: String,
}

/// Mathematical feasibility outcome — strictly distinguishes impossible, indeterminate, and compute-limited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FeasibilityStatus {
    /// Target is already achieved even if all remaining pending evaluations score `scale.min`.
    AlreadyAchieved {
        #[serde(with = "rust_decimal::serde::str")]
        guaranteed_min: Decimal,
    },
    /// Target is mathematically achievable; `solution` gives the exact minimum uniform score.
    Feasible { solution: RequiredGradeSolution },
    /// Provably impossible across the entire valid grade domain `[scale.min, scale.max]`.
    MathematicallyImpossible {
        #[serde(default, with = "opt_decimal_str")]
        max_possible: Option<Decimal>,
        #[serde(default, with = "opt_decimal_str")]
        deficit: Option<Decimal>,
        reason: String,
    },
    /// Cannot be determined (e.g., zero pending weight, all items annulled, or undefined denominator).
    Indeterminate { reason: String },
    /// Formula is non-monotonic and the discrete lattice exceeded `max_scan_points`.
    ComputationalLimitReached {
        evaluated_points: usize,
        limit: usize,
        #[serde(default, with = "opt_decimal_str")]
        best_found: Option<Decimal>,
    },
}

/// Projected final average under different assumptions for remaining pending evaluations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectedResult {
    /// Excludes remaining `Pending` evaluations and renormalizes active weights (`Recorded` + `Zero` + `Hypothetical`).
    #[serde(default, with = "opt_decimal_str")]
    pub normalized_projection: Option<Decimal>,
    /// Fills remaining `Pending` evaluations with `current_average`.
    #[serde(default, with = "opt_decimal_str")]
    pub carry_forward_projection: Option<Decimal>,
}

/// Individual evaluation impact / sensitivity metrics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalSensitivity {
    pub eval_id: EvalId,
    /// `eval(eval_id = max) - eval(eval_id = min)` holding other pending evaluations at baseline.
    #[serde(default, with = "opt_decimal_str")]
    pub max_swing: Option<Decimal>,
    /// Approximate local slope per +1 grade point around baseline.
    #[serde(default, with = "opt_decimal_str")]
    pub marginal_impact_per_point: Option<Decimal>,
    /// `true` if this evaluation participates in a `MinScoreGate`.
    pub is_critical_gate: bool,
}

/// Query options for `simulate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulationQuery {
    #[serde(default, with = "opt_decimal_str")]
    pub custom_target: Option<Decimal>,
    pub max_scan_points: usize,
    pub include_sensitivity: bool,
}

impl Default for SimulationQuery {
    fn default() -> Self {
        Self {
            custom_target: None,
            max_scan_points: DEFAULT_MAX_SCAN_POINTS,
            include_sensitivity: true,
        }
    }
}

/// Complete deterministic academic simulation report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulationReport {
    pub monotonicity: MonotonicityClass,
    #[serde(default, with = "opt_decimal_str")]
    pub current_average: Option<Decimal>,
    #[serde(default, with = "opt_decimal_str")]
    pub accumulated_points: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str")]
    pub evaluated_pct: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub pending_pct: Decimal,
    pub projected_final: ProjectedResult,
    #[serde(default, with = "opt_decimal_str")]
    pub best_case: Option<Decimal>,
    #[serde(default, with = "opt_decimal_str")]
    pub worst_case: Option<Decimal>,
    pub min_grade_to_pass: FeasibilityStatus,
    pub custom_target_feasibility: Option<FeasibilityStatus>,
    pub sensitivity: Vec<EvalSensitivity>,
}

/// Optimization strategy for multi-pending grade combination generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultiPendingStrategy {
    /// Identical minimum score across all pending evaluations.
    UniformMinimum,
    /// Pins specified evaluations to hypothetical values and solves the single remaining pending evaluation.
    AnchoredRemaining {
        pinned: BTreeMap<EvalId, Decimal>,
    },
    /// For each pending evaluation, computes the minimum needed if all others score `scale.max`
    /// and if all others score `current_average` (or midpoint).
    CornerBounds,
    /// Distributes effort proportionally to user-provided relative weights (water-filling within `[min, max]`).
    ProportionalEffort {
        relative_weights: BTreeMap<EvalId, Decimal>,
    },
}

/// Query for multi-pending scenario generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiPendingQuery {
    #[serde(with = "rust_decimal::serde::str")]
    pub target: Decimal,
    pub strategy: MultiPendingStrategy,
    pub max_scan_points: usize,
}

/// A single feasible future-grade combination with an explicit optimization criterion explanation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeasibleScenario {
    pub label: String,
    pub optimization_criterion: String,
    pub assignments: BTreeMap<EvalId, Decimal>,
    #[serde(with = "rust_decimal::serde::str")]
    pub resulting_final_grade: Decimal,
    pub pass_status: PassStatus,
}

/// Result of multi-pending simulation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiPendingReport {
    pub status: FeasibilityStatus,
    pub scenarios: Vec<FeasibleScenario>,
}

fn node_depends_on_any(node: &FormulaNode, vars: &BTreeSet<EvalId>) -> bool {
    match node {
        FormulaNode::EvalRef { eval_id, .. } | FormulaNode::OptionalEval { eval_id, .. } => {
            vars.contains(eval_id)
        }
        FormulaNode::Constant { .. } => false,
        FormulaNode::WeightedAverage { items, .. } | FormulaNode::DropExtremes { items, .. } => {
            items.iter().any(|i| node_depends_on_any(&i.node, vars))
        }
        FormulaNode::SimpleAverage { items, .. } => {
            items.iter().any(|n| node_depends_on_any(n, vars))
        }
        FormulaNode::Group { child, .. }
        | FormulaNode::Clamp { child, .. }
        | FormulaNode::Round { child, .. } => node_depends_on_any(child, vars),
        FormulaNode::Substitute {
            substitute_eval,
            targets,
            inner,
            ..
        } => {
            vars.contains(substitute_eval)
                || targets.iter().any(|t| vars.contains(t))
                || node_depends_on_any(inner, vars)
        }
        FormulaNode::Adjustment { base, delta, .. } => {
            node_depends_on_any(base, vars) || node_depends_on_any(delta, vars)
        }
        FormulaNode::MinScoreGate {
            target, subject, ..
        } => node_depends_on_any(target, vars) || node_depends_on_any(subject, vars),
        FormulaNode::Conditional {
            then_branch,
            else_branch,
            ..
        } => node_depends_on_any(then_branch, vars) || node_depends_on_any(else_branch, vars),
        FormulaNode::BinaryOp { lhs, rhs, .. } => {
            node_depends_on_any(lhs, vars) || node_depends_on_any(rhs, vars)
        }
    }
}

/// Statically analyzes whether `node` is guaranteed to be monotonically non-decreasing
/// with respect to all evaluations in `pending_vars`.
///
/// Binary search is ONLY permitted when this returns `MonotonicityClass::MonotonicNonDecreasing`.
pub fn analyze_monotonicity(
    node: &FormulaNode,
    pending_vars: &BTreeSet<EvalId>,
) -> MonotonicityClass {
    if !node_depends_on_any(node, pending_vars) {
        return MonotonicityClass::MonotonicNonDecreasing;
    }

    match node {
        FormulaNode::EvalRef { .. }
        | FormulaNode::OptionalEval { .. }
        | FormulaNode::Constant { .. } => MonotonicityClass::MonotonicNonDecreasing,

        FormulaNode::WeightedAverage { items, .. } => {
            if items.iter().all(|i| {
                !i.weight.is_sign_negative()
                    && analyze_monotonicity(&i.node, pending_vars)
                        == MonotonicityClass::MonotonicNonDecreasing
            }) {
                MonotonicityClass::MonotonicNonDecreasing
            } else {
                MonotonicityClass::PotentiallyNonMonotonic
            }
        }

        FormulaNode::SimpleAverage { items, .. } => {
            if items.iter().all(|n| {
                analyze_monotonicity(n, pending_vars) == MonotonicityClass::MonotonicNonDecreasing
            }) {
                MonotonicityClass::MonotonicNonDecreasing
            } else {
                MonotonicityClass::PotentiallyNonMonotonic
            }
        }

        FormulaNode::Group { child, .. }
        | FormulaNode::Clamp { child, .. }
        | FormulaNode::Round { child, .. } => analyze_monotonicity(child, pending_vars),

        FormulaNode::DropExtremes { items, .. } => {
            // Order-statistics averages over non-negative weights are monotone non-decreasing
            // only for SimpleAverage or equal weights; weighted drop can shift denominator!
            // Conservatively classify WeightedAverage DropExtremes as PotentiallyNonMonotonic.
            let equal_weights = items
                .first()
                .is_none_or(|first| items.iter().all(|i| i.weight == first.weight));
            if equal_weights
                && items.iter().all(|i| {
                    analyze_monotonicity(&i.node, pending_vars)
                        == MonotonicityClass::MonotonicNonDecreasing
                })
            {
                MonotonicityClass::MonotonicNonDecreasing
            } else {
                MonotonicityClass::PotentiallyNonMonotonic
            }
        }

        FormulaNode::Substitute {
            policy,
            condition,
            inner,
            ..
        } => {
            if condition.is_some() {
                return MonotonicityClass::PotentiallyNonMonotonic;
            }
            match policy {
                SubstitutePolicy::ReplaceLowestIfHigher => {
                    analyze_monotonicity(inner, pending_vars)
                }
                // ReplaceLowest / ReplaceSpecific can decrease the score if substitute < target
                SubstitutePolicy::ReplaceLowest | SubstitutePolicy::ReplaceSpecific(_) => {
                    MonotonicityClass::PotentiallyNonMonotonic
                }
            }
        }

        FormulaNode::Adjustment { base, delta, .. } => {
            if analyze_monotonicity(base, pending_vars)
                == MonotonicityClass::MonotonicNonDecreasing
                && analyze_monotonicity(delta, pending_vars)
                    == MonotonicityClass::MonotonicNonDecreasing
            {
                MonotonicityClass::MonotonicNonDecreasing
            } else {
                MonotonicityClass::PotentiallyNonMonotonic
            }
        }

        FormulaNode::MinScoreGate {
            target,
            subject,
            on_fail,
            ..
        } => {
            let children_mono = analyze_monotonicity(target, pending_vars)
                == MonotonicityClass::MonotonicNonDecreasing
                && analyze_monotonicity(subject, pending_vars)
                    == MonotonicityClass::MonotonicNonDecreasing;
            if !children_mono {
                return MonotonicityClass::PotentiallyNonMonotonic;
            }
            match on_fail {
                // Capping or flagging only lowers/blocks when target < min_required, so increasing target never hurts.
                GateFailureAction::CapAt(_) | GateFailureAction::FlagOnly => {
                    MonotonicityClass::MonotonicNonDecreasing
                }
                // ForceFail(x) could theoretically exceed subject if misconfigured; stay conservative.
                GateFailureAction::ForceFail(_) => MonotonicityClass::PotentiallyNonMonotonic,
            }
        }

        FormulaNode::Conditional { .. } => MonotonicityClass::PotentiallyNonMonotonic,

        FormulaNode::BinaryOp { op, lhs, rhs } => {
            let l_dep = node_depends_on_any(lhs, pending_vars);
            let r_dep = node_depends_on_any(rhs, pending_vars);
            let l_mono = analyze_monotonicity(lhs, pending_vars)
                == MonotonicityClass::MonotonicNonDecreasing;
            let r_mono = analyze_monotonicity(rhs, pending_vars)
                == MonotonicityClass::MonotonicNonDecreasing;

            match op {
                BinaryOpKind::Add | BinaryOpKind::Min | BinaryOpKind::Max => {
                    if l_mono && r_mono {
                        MonotonicityClass::MonotonicNonDecreasing
                    } else {
                        MonotonicityClass::PotentiallyNonMonotonic
                    }
                }
                BinaryOpKind::Sub => {
                    if !r_dep && l_mono {
                        MonotonicityClass::MonotonicNonDecreasing
                    } else {
                        MonotonicityClass::PotentiallyNonMonotonic
                    }
                }
                BinaryOpKind::Mul => {
                    // Safe only when one side is a non-negative constant and the other is monotonic.
                    match (lhs.as_ref(), rhs.as_ref()) {
                        (FormulaNode::Constant { value, .. }, _)
                            if !value.is_sign_negative() && r_mono =>
                        {
                            MonotonicityClass::MonotonicNonDecreasing
                        }
                        (_, FormulaNode::Constant { value, .. })
                            if !value.is_sign_negative() && l_mono =>
                        {
                            MonotonicityClass::MonotonicNonDecreasing
                        }
                        _ => MonotonicityClass::PotentiallyNonMonotonic,
                    }
                }
                BinaryOpKind::Div => match rhs.as_ref() {
                    FormulaNode::Constant { value, .. }
                        if *value > Decimal::ZERO && l_mono && !r_dep =>
                    {
                        MonotonicityClass::MonotonicNonDecreasing
                    }
                    _ => MonotonicityClass::PotentiallyNonMonotonic,
                },
            }
        }
    }
}

fn collect_pending_evals(validated: &ValidatedSchema, inputs: &EvalInputs) -> Vec<EvalId> {
    validated
        .schema()
        .evaluations
        .iter()
        .filter(|def| {
            !def.is_optional && matches!(inputs.get_or_pending(&def.id), GradeStatus::Pending)
        })
        .map(|def| def.id.clone())
        .collect()
}

fn collect_gate_evals(node: &FormulaNode, out: &mut BTreeSet<EvalId>) {
    match node {
        FormulaNode::MinScoreGate {
            target, subject, ..
        } => {
            collect_referenced_evals(target, out);
            collect_gate_evals(subject, out);
        }
        FormulaNode::WeightedAverage { items, .. } | FormulaNode::DropExtremes { items, .. } => {
            for item in items {
                collect_gate_evals(&item.node, out);
            }
        }
        FormulaNode::SimpleAverage { items, .. } => {
            for n in items {
                collect_gate_evals(n, out);
            }
        }
        FormulaNode::Group { child, .. }
        | FormulaNode::Clamp { child, .. }
        | FormulaNode::Round { child, .. }
        | FormulaNode::Substitute { inner: child, .. } => collect_gate_evals(child, out),
        FormulaNode::Adjustment { base, delta, .. } => {
            collect_gate_evals(base, out);
            collect_gate_evals(delta, out);
        }
        FormulaNode::Conditional {
            then_branch,
            else_branch,
            ..
        } => {
            collect_gate_evals(then_branch, out);
            collect_gate_evals(else_branch, out);
        }
        FormulaNode::BinaryOp { lhs, rhs, .. } => {
            collect_gate_evals(lhs, out);
            collect_gate_evals(rhs, out);
        }
        FormulaNode::EvalRef { .. }
        | FormulaNode::OptionalEval { .. }
        | FormulaNode::Constant { .. } => {}
    }
}

fn collect_referenced_evals(node: &FormulaNode, out: &mut BTreeSet<EvalId>) {
    match node {
        FormulaNode::EvalRef { eval_id, .. } | FormulaNode::OptionalEval { eval_id, .. } => {
            out.insert(eval_id.clone());
        }
        FormulaNode::Constant { .. } => {}
        FormulaNode::WeightedAverage { items, .. } | FormulaNode::DropExtremes { items, .. } => {
            for item in items {
                collect_referenced_evals(&item.node, out);
            }
        }
        FormulaNode::SimpleAverage { items, .. } => {
            for n in items {
                collect_referenced_evals(n, out);
            }
        }
        FormulaNode::Group { child, .. }
        | FormulaNode::Clamp { child, .. }
        | FormulaNode::Round { child, .. }
        | FormulaNode::Substitute { inner: child, .. } => collect_referenced_evals(child, out),
        FormulaNode::Adjustment { base, delta, .. } => {
            collect_referenced_evals(base, out);
            collect_referenced_evals(delta, out);
        }
        FormulaNode::MinScoreGate {
            target, subject, ..
        } => {
            collect_referenced_evals(target, out);
            collect_referenced_evals(subject, out);
        }
        FormulaNode::Conditional {
            then_branch,
            else_branch,
            ..
        } => {
            collect_referenced_evals(then_branch, out);
            collect_referenced_evals(else_branch, out);
        }
        FormulaNode::BinaryOp { lhs, rhs, .. } => {
            collect_referenced_evals(lhs, out);
            collect_referenced_evals(rhs, out);
        }
    }
}

/// Computes `(evaluated_pct, pending_pct)` in `[0, 100]` over non-annulled evaluations.
fn compute_weight_progress(validated: &ValidatedSchema, inputs: &EvalInputs) -> (Decimal, Decimal) {
    let mut evaluated_w = Decimal::ZERO;
    let mut pending_w = Decimal::ZERO;

    fn accumulate(
        node: &FormulaNode,
        scale_factor: Decimal,
        inputs: &EvalInputs,
        evaluated_w: &mut Decimal,
        pending_w: &mut Decimal,
    ) {
        match node {
            FormulaNode::EvalRef { eval_id, .. } => match inputs.get_or_pending(eval_id) {
                GradeStatus::Recorded(_) | GradeStatus::Zero => {
                    *evaluated_w += scale_factor;
                }
                GradeStatus::Pending | GradeStatus::Hypothetical(_) => {
                    *pending_w += scale_factor;
                }
                GradeStatus::Annulled | GradeStatus::Substituted { .. } => {}
            },
            FormulaNode::WeightedAverage { items, .. } => {
                let total: Decimal = items.iter().map(|i| i.weight).sum();
                if total > Decimal::ZERO {
                    for item in items {
                        let frac = scale_factor * (item.weight / total);
                        accumulate(&item.node, frac, inputs, evaluated_w, pending_w);
                    }
                }
            }
            FormulaNode::SimpleAverage { items, .. } => {
                if !items.is_empty() {
                    let frac = scale_factor / Decimal::from(items.len() as u64);
                    for child in items {
                        accumulate(child, frac, inputs, evaluated_w, pending_w);
                    }
                }
            }
            FormulaNode::DropExtremes { items, .. } => {
                let total: Decimal = items.iter().map(|i| i.weight).sum();
                if total > Decimal::ZERO {
                    for item in items {
                        let frac = scale_factor * (item.weight / total);
                        accumulate(&item.node, frac, inputs, evaluated_w, pending_w);
                    }
                }
            }
            FormulaNode::Group { child, .. }
            | FormulaNode::Clamp { child, .. }
            | FormulaNode::Round { child, .. }
            | FormulaNode::Substitute { inner: child, .. }
            | FormulaNode::MinScoreGate { subject: child, .. }
            | FormulaNode::Adjustment { base: child, .. } => {
                accumulate(child, scale_factor, inputs, evaluated_w, pending_w);
            }
            _ => {}
        }
    }

    accumulate(
        &validated.schema().root,
        Decimal::from(100),
        inputs,
        &mut evaluated_w,
        &mut pending_w,
    );

    let total = evaluated_w + pending_w;
    if total.is_zero() {
        return (Decimal::ZERO, Decimal::ZERO);
    }
    let hundred = Decimal::from(100);
    let eval_pct = (evaluated_w * hundred / total).round_dp(2);
    let pend_pct = (hundred - eval_pct).max(Decimal::ZERO);
    (eval_pct, pend_pct)
}

fn eval_with_uniform_pending(
    validated: &ValidatedSchema,
    base_env: &BTreeMap<EvalId, GradeStatus>,
    pending_vars: &[EvalId],
    x: Decimal,
) -> Result<EvalResult, EvalError> {
    let mut env = base_env.clone();
    for id in pending_vars {
        env.insert(id.clone(), GradeStatus::Hypothetical(x));
    }
    evaluate_unchecked(validated, &env, EvalMode::Projected, false)
}

fn satisfies_target(res: &EvalResult, target: Decimal, require_gates: bool) -> bool {
    res.final_value >= target && (!require_gates || res.gate_failures.is_empty())
}

/// Computes the exact minimum uniform score needed across `pending_vars` to reach `target`.
///
/// - Uses **exact binary search** ONLY when `analyze_monotonicity` proves `MonotonicNonDecreasing`.
/// - Uses **bounded exhaustive lattice scan** when `PotentiallyNonMonotonic`, explicitly reporting
///   `ComputationalLimitReached` if the discrete grid exceeds `max_scan_points`.
pub fn solve_uniform_target(
    validated: &ValidatedSchema,
    inputs: &EvalInputs,
    target: Decimal,
    require_gates: bool,
    max_scan_points: usize,
) -> Result<FeasibilityStatus, SimError> {
    validate_inputs(validated, inputs).map_err(EvalError::InvalidInputs)?;
    let scale = &validated.schema().scale;
    let pending_vars = collect_pending_evals(validated, inputs);

    if pending_vars.is_empty() {
        return match evaluate_unchecked(validated, &inputs.grades, EvalMode::Projected, false) {
            Ok(res) => {
                if satisfies_target(&res, target, require_gates) {
                    Ok(FeasibilityStatus::AlreadyAchieved {
                        guaranteed_min: res.final_value,
                    })
                } else {
                    Ok(FeasibilityStatus::MathematicallyImpossible {
                        max_possible: Some(res.final_value),
                        deficit: Some((target - res.final_value).max(Decimal::ZERO)),
                        reason: "No pending evaluations remain to improve the final grade."
                            .to_owned(),
                    })
                }
            }
            Err(EvalError::InsufficientData { .. } | EvalError::ZeroDenominator { .. }) => {
                Ok(FeasibilityStatus::Indeterminate {
                    reason: "No active evaluations available to compute a final grade.".to_owned(),
                })
            }
            Err(e) => Err(SimError::Eval(e)),
        };
    }

    let pending_set: BTreeSet<EvalId> = pending_vars.iter().cloned().collect();
    let monotonicity = analyze_monotonicity(&validated.schema().root, &pending_set);

    let span = scale.max - scale.min;
    let steps_dec = (span / scale.step).floor();
    let total_steps = usize::try_from(steps_dec.trunc().mantissa()).unwrap_or(usize::MAX);

    let at_step = |idx: usize| -> Decimal {
        let candidate = scale.min + scale.step * Decimal::from(idx as u64);
        candidate.min(scale.max)
    };

    if monotonicity == MonotonicityClass::MonotonicNonDecreasing {
        let low_res = match eval_with_uniform_pending(
            validated,
            &inputs.grades,
            &pending_vars,
            scale.min,
        ) {
            Ok(r) => r,
            Err(EvalError::InsufficientData { .. } | EvalError::ZeroDenominator { .. }) => {
                return Ok(FeasibilityStatus::Indeterminate {
                    reason: "Formula yields an undefined denominator or insufficient data."
                        .to_owned(),
                });
            }
            Err(e) => return Err(SimError::Eval(e)),
        };

        if satisfies_target(&low_res, target, require_gates) {
            return Ok(FeasibilityStatus::AlreadyAchieved {
                guaranteed_min: low_res.final_value,
            });
        }

        let high_res = match eval_with_uniform_pending(
            validated,
            &inputs.grades,
            &pending_vars,
            scale.max,
        ) {
            Ok(r) => r,
            Err(EvalError::InsufficientData { .. } | EvalError::ZeroDenominator { .. }) => {
                return Ok(FeasibilityStatus::Indeterminate {
                    reason: "Formula yields an undefined denominator or insufficient data."
                        .to_owned(),
                });
            }
            Err(e) => return Err(SimError::Eval(e)),
        };

        if !satisfies_target(&high_res, target, require_gates) {
            let reason = if !high_res.gate_failures.is_empty() && require_gates {
                format!(
                    "Blocked by minimum score gate '{}'.",
                    high_res.gate_failures[0].label
                )
            } else {
                format!(
                    "Maximum possible final grade ({}) is below target ({}).",
                    high_res.final_value, target
                )
            };
            return Ok(FeasibilityStatus::MathematicallyImpossible {
                max_possible: Some(high_res.final_value),
                deficit: Some((target - high_res.final_value).max(Decimal::ZERO)),
                reason,
            });
        }

        // Provably sound binary search on [0..=total_steps]
        let mut lo: usize = 0;
        let mut hi: usize = total_steps;
        let mut best_idx = total_steps;
        let mut best_final = high_res.final_value;

        while lo <= hi {
            let mid = lo + (hi - lo) / 2;
            let x = at_step(mid);
            let res = eval_with_uniform_pending(validated, &inputs.grades, &pending_vars, x)?;
            if satisfies_target(&res, target, require_gates) {
                best_idx = mid;
                best_final = res.final_value;
                if mid == 0 {
                    break;
                }
                hi = mid - 1;
            } else {
                lo = mid + 1;
            }
        }

        let required_score = at_step(best_idx);
        return Ok(FeasibilityStatus::Feasible {
            solution: RequiredGradeSolution {
                required_score,
                resulting_final_grade: best_final,
                method: SolverMethod::ExactBinarySearch,
                explanation: format!(
                    "Formula is statically monotonic non-decreasing; exact binary search over step {} found minimum uniform score {} yielding final grade {}.",
                    scale.step, required_score, best_final
                ),
            },
        });
    }

    // Non-monotonic formula: NEVER use binary search; perform bounded exhaustive lattice scan.
    let total_points = total_steps.saturating_add(1);
    let limit = max_scan_points.max(1);
    let scan_count = total_points.min(limit);

    let mut any_defined = false;
    let mut max_seen: Option<Decimal> = None;

    for idx in 0..scan_count {
        let x = at_step(idx);
        match eval_with_uniform_pending(validated, &inputs.grades, &pending_vars, x) {
            Ok(res) => {
                any_defined = true;
                max_seen = Some(max_seen.map_or(res.final_value, |m| m.max(res.final_value)));
                if satisfies_target(&res, target, require_gates) {
                    return Ok(FeasibilityStatus::Feasible {
                        solution: RequiredGradeSolution {
                            required_score: x,
                            resulting_final_grade: res.final_value,
                            method: SolverMethod::BoundedExhaustiveScan,
                            explanation: format!(
                                "Formula is potentially non-monotonic; bounded exhaustive lattice scan (step {}) found exact minimum score {} yielding final grade {}.",
                                scale.step, x, res.final_value
                            ),
                        },
                    });
                }
            }
            Err(EvalError::ZeroDenominator { .. } | EvalError::InsufficientData { .. }) => {
                // Skip undefined isolated point; continue scanning remaining lattice
            }
            Err(e) => return Err(SimError::Eval(e)),
        }
    }

    if total_points > limit {
        return Ok(FeasibilityStatus::ComputationalLimitReached {
            evaluated_points: scan_count,
            limit,
            best_found: max_seen,
        });
    }

    if !any_defined {
        return Ok(FeasibilityStatus::Indeterminate {
            reason: "Formula is undefined across the entire grade scale.".to_owned(),
        });
    }

    Ok(FeasibilityStatus::MathematicallyImpossible {
        max_possible: max_seen,
        deficit: max_seen.map(|m| (target - m).max(Decimal::ZERO)),
        reason: format!(
            "Exhaustive scan of all {} discrete scores proved target {} is unreachable.",
            total_points, target
        ),
    })
}

/// Runs the full deterministic academic simulation report for a course.
pub fn simulate(
    validated: &ValidatedSchema,
    inputs: &EvalInputs,
    query: &SimulationQuery,
) -> Result<SimulationReport, SimError> {
    validate_inputs(validated, inputs).map_err(EvalError::InvalidInputs)?;
    let scale = &validated.schema().scale;

    let pending_vars = collect_pending_evals(validated, inputs);
    let pending_set: BTreeSet<EvalId> = pending_vars.iter().cloned().collect();
    let monotonicity = analyze_monotonicity(&validated.schema().root, &pending_set);

    let current_average =
        match evaluate_unchecked(validated, &inputs.grades, EvalMode::CurrentOnly, false) {
            Ok(res) => Some(res.raw_value),
            Err(EvalError::InsufficientData { .. } | EvalError::ZeroDenominator { .. }) => None,
            Err(e) => return Err(SimError::Eval(e)),
        };

    let accumulated_points =
        match evaluate_unchecked(validated, &inputs.grades, EvalMode::PendingAsMin, false) {
            Ok(res) => Some(res.raw_value),
            Err(EvalError::InsufficientData { .. } | EvalError::ZeroDenominator { .. }) => None,
            Err(e) => return Err(SimError::Eval(e)),
        };

    let normalized_projection =
        match evaluate_unchecked(validated, &inputs.grades, EvalMode::Projected, false) {
            Ok(res) => Some(res.final_value),
            Err(EvalError::InsufficientData { .. } | EvalError::ZeroDenominator { .. }) => None,
            Err(e) => return Err(SimError::Eval(e)),
        };

    let carry_forward_projection = if let Some(curr) = current_average {
        let clamped_curr = curr.clamp(scale.min, scale.max);
        match eval_with_uniform_pending(validated, &inputs.grades, &pending_vars, clamped_curr) {
            Ok(res) => Some(res.final_value),
            Err(EvalError::InsufficientData { .. } | EvalError::ZeroDenominator { .. }) => None,
            Err(e) => return Err(SimError::Eval(e)),
        }
    } else {
        None
    };

    let (best_case, worst_case) = if monotonicity == MonotonicityClass::MonotonicNonDecreasing {
        let best = match evaluate_unchecked(validated, &inputs.grades, EvalMode::PendingAsMax, false)
        {
            Ok(res) => Some(res.final_value),
            Err(EvalError::InsufficientData { .. } | EvalError::ZeroDenominator { .. }) => None,
            Err(e) => return Err(SimError::Eval(e)),
        };
        let worst =
            match evaluate_unchecked(validated, &inputs.grades, EvalMode::PendingAsMin, false) {
                Ok(res) => Some(res.final_value),
                Err(EvalError::InsufficientData { .. } | EvalError::ZeroDenominator { .. }) => None,
                Err(e) => return Err(SimError::Eval(e)),
            };
        (best, worst)
    } else {
        // For non-monotonic formulas, scan uniformly to find extrema within scan budget.
        let span = scale.max - scale.min;
        let steps_dec = (span / scale.step).floor();
        let total_steps = usize::try_from(steps_dec.trunc().mantissa()).unwrap_or(usize::MAX);
        let scan_count = total_steps.saturating_add(1).min(query.max_scan_points.max(1));
        let mut best: Option<Decimal> = None;
        let mut worst: Option<Decimal> = None;
        for idx in 0..scan_count {
            let x = (scale.min + scale.step * Decimal::from(idx as u64)).min(scale.max);
            if let Ok(res) = eval_with_uniform_pending(validated, &inputs.grades, &pending_vars, x)
            {
                best = Some(best.map_or(res.final_value, |b| b.max(res.final_value)));
                worst = Some(worst.map_or(res.final_value, |w| w.min(res.final_value)));
            }
        }
        (best, worst)
    };

    let (evaluated_pct, pending_pct) = compute_weight_progress(validated, inputs);

    let min_grade_to_pass = solve_uniform_target(
        validated,
        inputs,
        scale.passing_grade,
        true,
        query.max_scan_points,
    )?;

    let custom_target_feasibility = match query.custom_target {
        Some(t) => Some(solve_uniform_target(
            validated,
            inputs,
            t,
            true,
            query.max_scan_points,
        )?),
        None => None,
    };

    let sensitivity = if query.include_sensitivity {
        compute_sensitivity(validated, inputs, &pending_vars, current_average)?
    } else {
        Vec::new()
    };

    Ok(SimulationReport {
        monotonicity,
        current_average,
        accumulated_points,
        evaluated_pct,
        pending_pct,
        projected_final: ProjectedResult {
            normalized_projection,
            carry_forward_projection,
        },
        best_case,
        worst_case,
        min_grade_to_pass,
        custom_target_feasibility,
        sensitivity,
    })
}

fn compute_sensitivity(
    validated: &ValidatedSchema,
    inputs: &EvalInputs,
    pending_vars: &[EvalId],
    current_average: Option<Decimal>,
) -> Result<Vec<EvalSensitivity>, SimError> {
    let scale = &validated.schema().scale;
    let baseline = current_average
        .unwrap_or_else(|| (scale.min + scale.max) / Decimal::from(2))
        .clamp(scale.min, scale.max);
    let mut gate_evals = BTreeSet::new();
    collect_gate_evals(&validated.schema().root, &mut gate_evals);

    let mut results = Vec::with_capacity(pending_vars.len());
    for target_id in pending_vars {
        let mut base_env = inputs.grades.clone();
        for other in pending_vars {
            base_env.insert(other.clone(), GradeStatus::Hypothetical(baseline));
        }

        let mut env_min = base_env.clone();
        env_min.insert(target_id.clone(), GradeStatus::Hypothetical(scale.min));
        let mut env_max = base_env.clone();
        env_max.insert(target_id.clone(), GradeStatus::Hypothetical(scale.max));

        let min_val =
            evaluate_unchecked(validated, &env_min, EvalMode::Projected, false).ok();
        let max_val =
            evaluate_unchecked(validated, &env_max, EvalMode::Projected, false).ok();
        let max_swing = match (max_val, min_val) {
            (Some(hi), Some(lo)) => Some(hi.raw_value - lo.raw_value),
            _ => None,
        };

        let delta = Decimal::ONE.min(scale.max - baseline);
        let marginal = if delta > Decimal::ZERO {
            let mut env_plus = base_env.clone();
            env_plus.insert(
                target_id.clone(),
                GradeStatus::Hypothetical(baseline + delta),
            );
            match (
                evaluate_unchecked(validated, &env_plus, EvalMode::Projected, false),
                evaluate_unchecked(validated, &base_env, EvalMode::Projected, false),
            ) {
                (Ok(hi), Ok(lo)) => Some((hi.raw_value - lo.raw_value) / delta),
                _ => None,
            }
        } else {
            None
        };

        results.push(EvalSensitivity {
            eval_id: target_id.clone(),
            max_swing,
            marginal_impact_per_point: marginal,
            is_critical_gate: gate_evals.contains(target_id),
        });
    }
    Ok(results)
}

/// Generates feasible future grade combinations when multiple evaluations are pending,
/// explicitly documenting the optimization criterion for each returned scenario.
pub fn solve_multi_pending(
    validated: &ValidatedSchema,
    inputs: &EvalInputs,
    query: &MultiPendingQuery,
) -> Result<MultiPendingReport, SimError> {
    validate_inputs(validated, inputs).map_err(EvalError::InvalidInputs)?;
    let pending_vars = collect_pending_evals(validated, inputs);
    let scale = &validated.schema().scale;

    if pending_vars.len() > MAX_SOLVER_PENDING_VARS {
        return Ok(MultiPendingReport {
            status: FeasibilityStatus::ComputationalLimitReached {
                evaluated_points: 0,
                limit: MAX_SOLVER_PENDING_VARS,
                best_found: None,
            },
            scenarios: Vec::new(),
        });
    }

    match &query.strategy {
        MultiPendingStrategy::UniformMinimum => {
            let status = solve_uniform_target(
                validated,
                inputs,
                query.target,
                true,
                query.max_scan_points,
            )?;
            let mut scenarios = Vec::new();
            if let FeasibilityStatus::Feasible { ref solution } = status {
                let assignments = pending_vars
                    .iter()
                    .map(|id| (id.clone(), solution.required_score))
                    .collect();
                scenarios.push(FeasibleScenario {
                    label: "Uniform Minimum".to_owned(),
                    optimization_criterion:
                        "Minimizes the maximum required score across all pending evaluations (equal effort)."
                            .to_owned(),
                    assignments,
                    resulting_final_grade: solution.resulting_final_grade,
                    pass_status: if solution.resulting_final_grade >= scale.passing_grade {
                        PassStatus::Passed
                    } else {
                        PassStatus::Failed
                    },
                });
            }
            Ok(MultiPendingReport { status, scenarios })
        }

        MultiPendingStrategy::AnchoredRemaining { pinned } => {
            let mut merged = inputs.clone();
            for (k, v) in pinned {
                merged.set(k.clone(), GradeStatus::Hypothetical(*v));
            }
            let status = solve_uniform_target(
                validated,
                &merged,
                query.target,
                true,
                query.max_scan_points,
            )?;
            let mut scenarios = Vec::new();
            if let FeasibilityStatus::Feasible { ref solution } = status {
                let mut assignments = pinned.clone();
                for id in &pending_vars {
                    assignments.entry(id.clone()).or_insert(solution.required_score);
                }
                scenarios.push(FeasibleScenario {
                    label: "Anchored Remaining".to_owned(),
                    optimization_criterion:
                        "Holds user-pinned evaluations fixed and minimizes the score on unpinned pending evaluations."
                            .to_owned(),
                    assignments,
                    resulting_final_grade: solution.resulting_final_grade,
                    pass_status: if solution.resulting_final_grade >= scale.passing_grade {
                        PassStatus::Passed
                    } else {
                        PassStatus::Failed
                    },
                });
            }
            Ok(MultiPendingReport { status, scenarios })
        }

        MultiPendingStrategy::CornerBounds => {
            let mut scenarios = Vec::new();
            for focus_id in &pending_vars {
                let mut pinned_max = inputs.clone();
                for other in &pending_vars {
                    if other != focus_id {
                        pinned_max.set(other.clone(), GradeStatus::Hypothetical(scale.max));
                    }
                }
                if let FeasibilityStatus::Feasible { solution } = solve_uniform_target(
                    validated,
                    &pinned_max,
                    query.target,
                    true,
                    query.max_scan_points,
                )? {
                    let mut assignments = BTreeMap::new();
                    for other in &pending_vars {
                        if other == focus_id {
                            assignments.insert(other.clone(), solution.required_score);
                        } else {
                            assignments.insert(other.clone(), scale.max);
                        }
                    }
                    scenarios.push(FeasibleScenario {
                        label: format!("Minimum on {focus_id} (others at max)"),
                        optimization_criterion: format!(
                            "Minimizes {focus_id} assuming all other pending evaluations achieve scale maximum ({}).",
                            scale.max
                        ),
                        assignments,
                        resulting_final_grade: solution.resulting_final_grade,
                        pass_status: if solution.resulting_final_grade >= scale.passing_grade {
                            PassStatus::Passed
                        } else {
                            PassStatus::Failed
                        },
                    });
                }
            }
            let overall_status = if scenarios.is_empty() {
                solve_uniform_target(validated, inputs, query.target, true, query.max_scan_points)?
            } else {
                FeasibilityStatus::Feasible {
                    solution: RequiredGradeSolution {
                        required_score: scenarios[0]
                            .assignments
                            .values()
                            .copied()
                            .min()
                            .unwrap_or(scale.min),
                        resulting_final_grade: scenarios[0].resulting_final_grade,
                        method: SolverMethod::DirectEvaluation,
                        explanation: "Per-evaluation corner bounds computed.".to_owned(),
                    },
                }
            };
            Ok(MultiPendingReport {
                status: overall_status,
                scenarios,
            })
        }

        MultiPendingStrategy::ProportionalEffort { relative_weights } => {
            // Parameterize pending scores as x_i(t) = clamp(min + r_i * t, min, max)
            // and scan t in [0, (max - min) / min_r] with step `scale.step`.
            let mut ratios: BTreeMap<EvalId, Decimal> = BTreeMap::new();
            for id in &pending_vars {
                let r = relative_weights
                    .get(id)
                    .copied()
                    .unwrap_or(Decimal::ONE);
                if r <= Decimal::ZERO {
                    return Err(SimError::InvalidConfig(format!(
                        "relative weight for '{id}' must be > 0"
                    )));
                }
                ratios.insert(id.clone(), r);
            }
            let min_r = ratios
                .values()
                .copied()
                .min()
                .unwrap_or(Decimal::ONE);
            let max_t = (scale.max - scale.min) / min_r;
            let steps_dec = (max_t / scale.step).ceil();
            let total_points = usize::try_from(steps_dec.trunc().mantissa())
                .unwrap_or(usize::MAX)
                .saturating_add(1);
            let limit = query.max_scan_points.max(1);
            let scan_count = total_points.min(limit);

            for idx in 0..scan_count {
                let t = scale.step * Decimal::from(idx as u64);
                let mut env = inputs.grades.clone();
                let mut assignments = BTreeMap::new();
                for (id, r) in &ratios {
                    let raw = (scale.min + (*r * t)).min(scale.max);
                    // Snap to step grid
                    let snapped = ((raw / scale.step).ceil() * scale.step).min(scale.max);
                    env.insert(id.clone(), GradeStatus::Hypothetical(snapped));
                    assignments.insert(id.clone(), snapped);
                }
                if let Ok(res) = evaluate_unchecked(validated, &env, EvalMode::Projected, false) {
                    if satisfies_target(&res, query.target, true) {
                        let max_assigned = assignments
                            .values()
                            .copied()
                            .max()
                            .unwrap_or(scale.min);
                        let scenario = FeasibleScenario {
                            label: "Proportional Effort".to_owned(),
                            optimization_criterion:
                                "Distributes scores proportionally to user-supplied relative effort weights with clamping to [min, max]."
                                    .to_owned(),
                            assignments,
                            resulting_final_grade: res.final_value,
                            pass_status: res.pass_status,
                        };
                        return Ok(MultiPendingReport {
                            status: FeasibilityStatus::Feasible {
                                solution: RequiredGradeSolution {
                                    required_score: max_assigned,
                                    resulting_final_grade: res.final_value,
                                    method: SolverMethod::BoundedExhaustiveScan,
                                    explanation: scenario.optimization_criterion.clone(),
                                },
                            },
                            scenarios: vec![scenario],
                        });
                    }
                }
            }

            let status = if total_points > limit {
                FeasibilityStatus::ComputationalLimitReached {
                    evaluated_points: scan_count,
                    limit,
                    best_found: None,
                }
            } else {
                FeasibilityStatus::MathematicallyImpossible {
                    max_possible: None,
                    deficit: None,
                    reason: "No proportional allocation satisfies the target within [min, max]."
                        .to_owned(),
                }
            };
            Ok(MultiPendingReport {
                status,
                scenarios: Vec::new(),
            })
        }
    }
}

/// Computes exact credit-weighted term averages (current and projected), excluding withdrawn,
/// pass/fail-only, and zero-credit courses.
pub fn term_weighted_average(
    courses: &[CourseSummary],
    rounding: Option<RoundingPolicy>,
) -> Result<TermWeightedAverage, EvalError> {
    let mut cur_num = Decimal::ZERO;
    let mut cur_den = Decimal::ZERO;
    let mut proj_num = Decimal::ZERO;
    let mut proj_den = Decimal::ZERO;
    let mut excluded = Decimal::ZERO;

    let dummy_node = gradecore_common::NodeId::new("term_weighted_average");

    for c in courses {
        if c.credits <= Decimal::ZERO
            || matches!(
                c.status,
                TermCourseStatus::Withdrawn | TermCourseStatus::PassFailOnly
            )
        {
            if c.credits > Decimal::ZERO {
                excluded = excluded
                    .checked_add(c.credits)
                    .ok_or_else(|| EvalError::DecimalOverflow {
                        node_id: dummy_node.clone(),
                    })?;
            }
            continue;
        }

        if let Some(g) = c.current_grade {
            let prod = c
                .credits
                .checked_mul(g)
                .ok_or_else(|| EvalError::DecimalOverflow {
                    node_id: dummy_node.clone(),
                })?;
            cur_num = cur_num
                .checked_add(prod)
                .ok_or_else(|| EvalError::DecimalOverflow {
                    node_id: dummy_node.clone(),
                })?;
            cur_den = cur_den
                .checked_add(c.credits)
                .ok_or_else(|| EvalError::DecimalOverflow {
                    node_id: dummy_node.clone(),
                })?;
        }

        if let Some(g) = c.projected_grade.or(c.current_grade) {
            let prod = c
                .credits
                .checked_mul(g)
                .ok_or_else(|| EvalError::DecimalOverflow {
                    node_id: dummy_node.clone(),
                })?;
            proj_num = proj_num
                .checked_add(prod)
                .ok_or_else(|| EvalError::DecimalOverflow {
                    node_id: dummy_node.clone(),
                })?;
            proj_den = proj_den
                .checked_add(c.credits)
                .ok_or_else(|| EvalError::DecimalOverflow {
                    node_id: dummy_node.clone(),
                })?;
        }
    }

    let apply_round = |v: Decimal| rounding.map_or(v, |r| r.apply(v));
    let current_average = if cur_den > Decimal::ZERO {
        Some(apply_round(cur_num / cur_den))
    } else {
        None
    };
    let projected_average = if proj_den > Decimal::ZERO {
        Some(apply_round(proj_num / proj_den))
    } else {
        None
    };

    Ok(TermWeightedAverage {
        current_average,
        projected_average,
        counted_credits_current: cur_den,
        counted_credits_projected: proj_den,
        excluded_credits: excluded,
    })
}
