use crate::ast::{
    BinaryOpKind, CmpOp, Condition, DropAggregation, DropDirection, FormulaNode,
    GateFailureAction, SubstitutePolicy,
};
use crate::error::EvalError;
use crate::model::{EvalInputs, RoundingPolicy, RoundingScope};
use crate::validate::{validate_inputs, ValidatedSchema};
use gradecore_common::decimal::opt_decimal_str;
use gradecore_common::{EvalId, GradeStatus, NodeId};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Controls which grade statuses are treated as active during AST evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EvalMode {
    /// Uses `Recorded` and `Zero` only (`Pending` and `Hypothetical` are omitted).
    CurrentOnly,
    /// Uses `Recorded`, `Zero`, and `Hypothetical` (`Pending` is omitted).
    Projected,
    /// Treats `Pending` as `scale.min` (used for accumulated points / worst case).
    PendingAsMin,
    /// Treats `Pending` as `scale.max` (used for best case).
    PendingAsMax,
}

/// Pass/fail determination after rounding and gate checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PassStatus {
    Passed,
    Failed,
}

/// Record of a `MinScoreGate` that was not satisfied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateFailure {
    pub node_id: NodeId,
    pub label: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub actual: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub min_required: Decimal,
    pub action: GateFailureAction,
}

/// Single input entry inside an `EvaluationTrace` node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceInput {
    pub label: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub value: Decimal,
    #[serde(default, with = "opt_decimal_str")]
    pub weight: Option<Decimal>,
    pub status_note: String,
}

/// Record of an evaluation dropped or replaced during evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceExclusion {
    pub label: String,
    #[serde(default, with = "opt_decimal_str")]
    pub value: Option<Decimal>,
    pub reason: String,
}

/// Explainability trace node capturing how each AST node computed its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceNode {
    pub node_id: NodeId,
    pub label: String,
    pub operation: String,
    pub inputs: Vec<TraceInput>,
    pub dropped_or_replaced: Vec<TraceExclusion>,
    #[serde(with = "rust_decimal::serde::str")]
    pub raw_value: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub rounded_value: Decimal,
    pub rounding_applied: Option<RoundingPolicy>,
    pub children: Vec<TraceNode>,
}

/// Complete deterministic result of evaluating a validated course schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalResult {
    #[serde(with = "rust_decimal::serde::str")]
    pub raw_value: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub final_value: Decimal,
    pub pass_status: PassStatus,
    pub gate_failures: Vec<GateFailure>,
    pub trace: Option<TraceNode>,
}

struct NodeEvalOut {
    value: Option<Decimal>,
    trace: Option<TraceNode>,
}

struct Evaluator<'a> {
    validated: &'a ValidatedSchema,
    mode: EvalMode,
    with_trace: bool,
    gate_failures: Vec<GateFailure>,
}

fn checked_add(a: Decimal, b: Decimal, nid: &NodeId) -> Result<Decimal, EvalError> {
    a.checked_add(b).ok_or_else(|| EvalError::DecimalOverflow {
        node_id: nid.clone(),
    })
}

fn checked_sub(a: Decimal, b: Decimal, nid: &NodeId) -> Result<Decimal, EvalError> {
    a.checked_sub(b).ok_or_else(|| EvalError::DecimalOverflow {
        node_id: nid.clone(),
    })
}

fn checked_mul(a: Decimal, b: Decimal, nid: &NodeId) -> Result<Decimal, EvalError> {
    a.checked_mul(b).ok_or_else(|| EvalError::DecimalOverflow {
        node_id: nid.clone(),
    })
}

fn checked_div(a: Decimal, b: Decimal, nid: &NodeId) -> Result<Decimal, EvalError> {
    if b.is_zero() {
        return Err(EvalError::ZeroDenominator {
            node_id: nid.clone(),
        });
    }
    a.checked_div(b).ok_or_else(|| EvalError::DecimalOverflow {
        node_id: nid.clone(),
    })
}

impl<'a> Evaluator<'a> {
    fn resolve_leaf(&self, status: &GradeStatus) -> (Option<Decimal>, &'static str) {
        let scale = &self.validated.schema().scale;
        match status {
            GradeStatus::Recorded(v) => (Some(*v), "Recorded"),
            GradeStatus::Zero => (Some(Decimal::ZERO), "Zero"),
            GradeStatus::Hypothetical(v) => match self.mode {
                EvalMode::CurrentOnly => (None, "Hypothetical(ignored)"),
                EvalMode::Projected | EvalMode::PendingAsMin | EvalMode::PendingAsMax => {
                    (Some(*v), "Hypothetical")
                }
            },
            GradeStatus::Pending => match self.mode {
                EvalMode::CurrentOnly | EvalMode::Projected => (None, "Pending"),
                EvalMode::PendingAsMin => (Some(scale.min), "Pending(min)"),
                EvalMode::PendingAsMax => (Some(scale.max), "Pending(max)"),
            },
            GradeStatus::Annulled => (None, "Annulled"),
            GradeStatus::Substituted { .. } => (None, "Substituted"),
        }
    }

    fn apply_stage_rounding(
        &self,
        raw: Decimal,
        policy: Option<RoundingPolicy>,
        is_explicit_round_node: bool,
    ) -> (Decimal, Option<RoundingPolicy>) {
        match (self.validated.schema().rounding_scope, policy) {
            (RoundingScope::PerStage, Some(p)) => (p.apply(raw), Some(p)),
            (RoundingScope::Hybrid, Some(p)) if is_explicit_round_node => (p.apply(raw), Some(p)),
            _ => (raw, None),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn eval_node(
        &mut self,
        node: &FormulaNode,
        env: &BTreeMap<EvalId, GradeStatus>,
    ) -> Result<NodeEvalOut, EvalError> {
        match node {
            FormulaNode::EvalRef { id, eval_id } => {
                let status = env
                    .get(eval_id)
                    .cloned()
                    .unwrap_or(GradeStatus::Pending);
                let (val, note) = self.resolve_leaf(&status);
                let trace = if self.with_trace {
                    val.map(|v| TraceNode {
                        node_id: id.clone(),
                        label: eval_id.to_string(),
                        operation: "EvalRef".to_owned(),
                        inputs: vec![TraceInput {
                            label: eval_id.to_string(),
                            value: v,
                            weight: None,
                            status_note: note.to_owned(),
                        }],
                        dropped_or_replaced: Vec::new(),
                        raw_value: v,
                        rounded_value: v,
                        rounding_applied: None,
                        children: Vec::new(),
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut { value: val, trace })
            }
            FormulaNode::OptionalEval { id, eval_id, .. } => {
                let status = env
                    .get(eval_id)
                    .cloned()
                    .unwrap_or(GradeStatus::Pending);
                // Optional evaluations are never penalized when Pending or Annulled
                let (val, note) = match status {
                    GradeStatus::Recorded(v) => (Some(v), "Optional(Recorded)"),
                    GradeStatus::Hypothetical(v) if self.mode != EvalMode::CurrentOnly => {
                        (Some(v), "Optional(Hypothetical)")
                    }
                    GradeStatus::Zero => (Some(Decimal::ZERO), "Optional(Zero)"),
                    _ => (None, "Optional(Omitted)"),
                };
                let trace = if self.with_trace {
                    val.map(|v| TraceNode {
                        node_id: id.clone(),
                        label: eval_id.to_string(),
                        operation: "OptionalEval".to_owned(),
                        inputs: vec![TraceInput {
                            label: eval_id.to_string(),
                            value: v,
                            weight: None,
                            status_note: note.to_owned(),
                        }],
                        dropped_or_replaced: Vec::new(),
                        raw_value: v,
                        rounded_value: v,
                        rounding_applied: None,
                        children: Vec::new(),
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut { value: val, trace })
            }
            FormulaNode::Constant { id, value } => {
                let trace = if self.with_trace {
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: value.to_string(),
                        operation: "Constant".to_owned(),
                        inputs: Vec::new(),
                        dropped_or_replaced: Vec::new(),
                        raw_value: *value,
                        rounded_value: *value,
                        rounding_applied: None,
                        children: Vec::new(),
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(*value),
                    trace,
                })
            }
            FormulaNode::WeightedAverage {
                id,
                label,
                items,
                normalize_weights,
                expected_weight_sum,
                rounding,
            } => {
                let mut weighted_sum = Decimal::ZERO;
                let mut active_weight_sum = Decimal::ZERO;
                let mut trace_inputs = Vec::new();
                let mut child_traces = Vec::new();
                let mut exclusions = Vec::new();

                for item in items {
                    let out = self.eval_node(&item.node, env)?;
                    if let Some(val) = out.value {
                        let prod = checked_mul(item.weight, val, id)?;
                        weighted_sum = checked_add(weighted_sum, prod, id)?;
                        active_weight_sum = checked_add(active_weight_sum, item.weight, id)?;
                        if self.with_trace {
                            trace_inputs.push(TraceInput {
                                label: item.node.node_id().to_string(),
                                value: val,
                                weight: Some(item.weight),
                                status_note: "Active".to_owned(),
                            });
                            if let Some(t) = out.trace {
                                child_traces.push(t);
                            }
                        }
                    } else if self.with_trace {
                        exclusions.push(TraceExclusion {
                            label: item.node.node_id().to_string(),
                            value: None,
                            reason: "Inactive/Pending/Annulled".to_owned(),
                        });
                    }
                }

                if active_weight_sum.is_zero() {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                }

                let denom = if *normalize_weights {
                    active_weight_sum
                } else {
                    expected_weight_sum.unwrap_or(active_weight_sum)
                };
                let raw = checked_div(weighted_sum, denom, id)?;
                let (rounded, applied) = self.apply_stage_rounding(raw, *rounding, false);
                let trace = if self.with_trace {
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: label.clone(),
                        operation: "WeightedAverage".to_owned(),
                        inputs: trace_inputs,
                        dropped_or_replaced: exclusions,
                        raw_value: raw,
                        rounded_value: rounded,
                        rounding_applied: applied,
                        children: child_traces,
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(rounded),
                    trace,
                })
            }
            FormulaNode::SimpleAverage {
                id,
                label,
                items,
                rounding,
            } => {
                let mut sum = Decimal::ZERO;
                let mut count: u64 = 0;
                let mut trace_inputs = Vec::new();
                let mut child_traces = Vec::new();
                let mut exclusions = Vec::new();

                for child in items {
                    let out = self.eval_node(child, env)?;
                    if let Some(val) = out.value {
                        sum = checked_add(sum, val, id)?;
                        count += 1;
                        if self.with_trace {
                            trace_inputs.push(TraceInput {
                                label: child.node_id().to_string(),
                                value: val,
                                weight: None,
                                status_note: "Active".to_owned(),
                            });
                            if let Some(t) = out.trace {
                                child_traces.push(t);
                            }
                        }
                    } else if self.with_trace {
                        exclusions.push(TraceExclusion {
                            label: child.node_id().to_string(),
                            value: None,
                            reason: "Inactive/Pending/Annulled".to_owned(),
                        });
                    }
                }

                if count == 0 {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                }
                let raw = checked_div(sum, Decimal::from(count), id)?;
                let (rounded, applied) = self.apply_stage_rounding(raw, *rounding, false);
                let trace = if self.with_trace {
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: label.clone(),
                        operation: "SimpleAverage".to_owned(),
                        inputs: trace_inputs,
                        dropped_or_replaced: exclusions,
                        raw_value: raw,
                        rounded_value: rounded,
                        rounding_applied: applied,
                        children: child_traces,
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(rounded),
                    trace,
                })
            }
            FormulaNode::Group {
                id,
                label,
                child,
                rounding,
            } => {
                let out = self.eval_node(child, env)?;
                let Some(raw) = out.value else {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                };
                let (rounded, applied) = self.apply_stage_rounding(raw, *rounding, false);
                let trace = if self.with_trace {
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: label.clone(),
                        operation: "Group".to_owned(),
                        inputs: vec![TraceInput {
                            label: child.node_id().to_string(),
                            value: raw,
                            weight: None,
                            status_note: "GroupChild".to_owned(),
                        }],
                        dropped_or_replaced: Vec::new(),
                        raw_value: raw,
                        rounded_value: rounded,
                        rounding_applied: applied,
                        children: out.trace.into_iter().collect(),
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(rounded),
                    trace,
                })
            }
            FormulaNode::DropExtremes {
                id,
                label,
                direction,
                count,
                items,
                min_remaining,
                aggregation,
                rounding,
            } => {
                let mut active: Vec<(usize, Decimal, Decimal, String, Option<TraceNode>)> =
                    Vec::new();
                for (idx, item) in items.iter().enumerate() {
                    let out = self.eval_node(&item.node, env)?;
                    if let Some(val) = out.value {
                        active.push((
                            idx,
                            val,
                            item.weight,
                            item.node.node_id().to_string(),
                            out.trace,
                        ));
                    }
                }
                if active.is_empty() {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                }

                let min_rem = (*min_remaining).max(1);
                let drop_n = (*count).min(active.len().saturating_sub(min_rem));

                // Deterministic ordering by value, then original index
                active.sort_by(|a, b| match direction {
                    DropDirection::Lowest => a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)),
                    DropDirection::Highest => b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)),
                });

                let dropped = &active[..drop_n];
                let kept = &active[drop_n..];

                let raw = match aggregation {
                    DropAggregation::SimpleAverage => {
                        let mut sum = Decimal::ZERO;
                        for entry in kept {
                            sum = checked_add(sum, entry.1, id)?;
                        }
                        checked_div(sum, Decimal::from(kept.len() as u64), id)?
                    }
                    DropAggregation::WeightedAverage => {
                        let mut wsum = Decimal::ZERO;
                        let mut wtot = Decimal::ZERO;
                        for entry in kept {
                            let prod = checked_mul(entry.2, entry.1, id)?;
                            wsum = checked_add(wsum, prod, id)?;
                            wtot = checked_add(wtot, entry.2, id)?;
                        }
                        checked_div(wsum, wtot, id)?
                    }
                };
                let (rounded, applied) = self.apply_stage_rounding(raw, *rounding, false);

                let trace = if self.with_trace {
                    let reason = match direction {
                        DropDirection::Lowest => "DroppedLowest",
                        DropDirection::Highest => "DroppedHighest",
                    };
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: label.clone(),
                        operation: format!("DropExtremes({direction:?}, {drop_n})"),
                        inputs: kept
                            .iter()
                            .map(|e| TraceInput {
                                label: e.3.clone(),
                                value: e.1,
                                weight: Some(e.2),
                                status_note: "Kept".to_owned(),
                            })
                            .collect(),
                        dropped_or_replaced: dropped
                            .iter()
                            .map(|e| TraceExclusion {
                                label: e.3.clone(),
                                value: Some(e.1),
                                reason: reason.to_owned(),
                            })
                            .collect(),
                        raw_value: raw,
                        rounded_value: rounded,
                        rounding_applied: applied,
                        children: kept.iter().filter_map(|e| e.4.clone()).collect(),
                    })
                } else {
                    None
                };

                Ok(NodeEvalOut {
                    value: Some(rounded),
                    trace,
                })
            }
            FormulaNode::Substitute {
                id,
                label,
                substitute_eval,
                targets,
                policy,
                condition,
                inner,
            } => {
                let mut effective_env = env.clone();
                let mut exclusions = Vec::new();

                let cond_ok = match condition {
                    Some(c) => self.eval_condition(c, env)?,
                    None => true,
                };

                let sub_status = env
                    .get(substitute_eval)
                    .cloned()
                    .unwrap_or(GradeStatus::Pending);
                let (sub_val, _) = self.resolve_leaf(&sub_status);

                if cond_ok {
                    if let Some(sv) = sub_val {
                        let chosen_target: Option<(EvalId, Option<Decimal>)> = match policy {
                            SubstitutePolicy::ReplaceSpecific(t) => {
                                let t_status =
                                    env.get(t).cloned().unwrap_or(GradeStatus::Pending);
                                let (tv, _) = self.resolve_leaf(&t_status);
                                Some((t.clone(), tv))
                            }
                            SubstitutePolicy::ReplaceLowest
                            | SubstitutePolicy::ReplaceLowestIfHigher => {
                                let mut best: Option<(EvalId, Decimal)> = None;
                                for t in targets {
                                    let t_status =
                                        env.get(t).cloned().unwrap_or(GradeStatus::Pending);
                                    if matches!(t_status, GradeStatus::Annulled) {
                                        continue;
                                    }
                                    if let (Some(tv), _) = self.resolve_leaf(&t_status) {
                                        if best.as_ref().is_none_or(|(_, cur)| tv < *cur) {
                                            best = Some((t.clone(), tv));
                                        }
                                    }
                                }
                                best.and_then(|(tid, tv)| {
                                    if matches!(policy, SubstitutePolicy::ReplaceLowestIfHigher)
                                        && sv <= tv
                                    {
                                        None
                                    } else {
                                        Some((tid, Some(tv)))
                                    }
                                })
                            }
                        };

                        if let Some((target_id, orig)) = chosen_target {
                            effective_env.insert(target_id.clone(), GradeStatus::Recorded(sv));
                            if self.with_trace {
                                exclusions.push(TraceExclusion {
                                    label: target_id.to_string(),
                                    value: orig,
                                    reason: format!("SubstitutedBy({substitute_eval}={sv})"),
                                });
                            }
                        }
                    }
                }

                let out = self.eval_node(inner, &effective_env)?;
                let Some(val) = out.value else {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                };
                let trace = if self.with_trace {
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: label.clone(),
                        operation: format!("Substitute({policy:?})"),
                        inputs: vec![TraceInput {
                            label: inner.node_id().to_string(),
                            value: val,
                            weight: None,
                            status_note: "PostSubstitution".to_owned(),
                        }],
                        dropped_or_replaced: exclusions,
                        raw_value: val,
                        rounded_value: val,
                        rounding_applied: None,
                        children: out.trace.into_iter().collect(),
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(val),
                    trace,
                })
            }
            FormulaNode::Adjustment {
                id,
                label,
                base,
                delta,
                clamp_min,
                clamp_max,
            } => {
                let base_out = self.eval_node(base, env)?;
                let Some(b_val) = base_out.value else {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                };
                let delta_out = self.eval_node(delta, env)?;
                let d_val = delta_out.value.unwrap_or(Decimal::ZERO);
                let mut result = checked_add(b_val, d_val, id)?;
                if let Some(lo) = clamp_min {
                    if result < *lo {
                        result = *lo;
                    }
                }
                if let Some(hi) = clamp_max {
                    if result > *hi {
                        result = *hi;
                    }
                }
                let trace = if self.with_trace {
                    let mut children = Vec::new();
                    if let Some(t) = base_out.trace {
                        children.push(t);
                    }
                    if let Some(t) = delta_out.trace {
                        children.push(t);
                    }
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: label.clone(),
                        operation: "Adjustment".to_owned(),
                        inputs: vec![
                            TraceInput {
                                label: "base".to_owned(),
                                value: b_val,
                                weight: None,
                                status_note: "Base".to_owned(),
                            },
                            TraceInput {
                                label: "delta".to_owned(),
                                value: d_val,
                                weight: None,
                                status_note: "Delta".to_owned(),
                            },
                        ],
                        dropped_or_replaced: Vec::new(),
                        raw_value: checked_add(b_val, d_val, id)?,
                        rounded_value: result,
                        rounding_applied: None,
                        children,
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(result),
                    trace,
                })
            }
            FormulaNode::Clamp { id, child, min, max } => {
                let out = self.eval_node(child, env)?;
                let Some(raw) = out.value else {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                };
                let clamped = raw.clamp(*min, *max);
                let trace = if self.with_trace {
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: format!("Clamp[{min}, {max}]"),
                        operation: "Clamp".to_owned(),
                        inputs: vec![TraceInput {
                            label: child.node_id().to_string(),
                            value: raw,
                            weight: None,
                            status_note: "Raw".to_owned(),
                        }],
                        dropped_or_replaced: Vec::new(),
                        raw_value: raw,
                        rounded_value: clamped,
                        rounding_applied: None,
                        children: out.trace.into_iter().collect(),
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(clamped),
                    trace,
                })
            }
            FormulaNode::Round { id, child, policy } => {
                let out = self.eval_node(child, env)?;
                let Some(raw) = out.value else {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                };
                let (rounded, applied) = self.apply_stage_rounding(raw, Some(*policy), true);
                let trace = if self.with_trace {
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: format!("Round({:?}, {})", policy.mode, policy.scale),
                        operation: "Round".to_owned(),
                        inputs: vec![TraceInput {
                            label: child.node_id().to_string(),
                            value: raw,
                            weight: None,
                            status_note: "Raw".to_owned(),
                        }],
                        dropped_or_replaced: Vec::new(),
                        raw_value: raw,
                        rounded_value: rounded,
                        rounding_applied: applied,
                        children: out.trace.into_iter().collect(),
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(rounded),
                    trace,
                })
            }
            FormulaNode::MinScoreGate {
                id,
                label,
                target,
                min_required,
                subject,
                on_fail,
            } => {
                let subj_out = self.eval_node(subject, env)?;
                let Some(mut val) = subj_out.value else {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                };
                let targ_out = self.eval_node(target, env)?;
                let raw = val;

                if let Some(t_val) = targ_out.value {
                    if t_val < *min_required {
                        self.gate_failures.push(GateFailure {
                            node_id: id.clone(),
                            label: label.clone(),
                            actual: t_val,
                            min_required: *min_required,
                            action: on_fail.clone(),
                        });
                        match on_fail {
                            GateFailureAction::CapAt(cap) => {
                                if val > *cap {
                                    val = *cap;
                                }
                            }
                            GateFailureAction::ForceFail(forced) => {
                                val = *forced;
                            }
                            GateFailureAction::FlagOnly => {}
                        }
                    }
                }

                let trace = if self.with_trace {
                    let mut children = Vec::new();
                    if let Some(t) = subj_out.trace {
                        children.push(t);
                    }
                    if let Some(t) = targ_out.trace {
                        children.push(t);
                    }
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: label.clone(),
                        operation: format!("MinScoreGate(>= {min_required})"),
                        inputs: vec![TraceInput {
                            label: subject.node_id().to_string(),
                            value: raw,
                            weight: None,
                            status_note: "Subject".to_owned(),
                        }],
                        dropped_or_replaced: Vec::new(),
                        raw_value: raw,
                        rounded_value: val,
                        rounding_applied: None,
                        children,
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(val),
                    trace,
                })
            }
            FormulaNode::Conditional {
                id,
                condition,
                then_branch,
                else_branch,
            } => {
                let branch = if self.eval_condition(condition, env)? {
                    then_branch
                } else {
                    else_branch
                };
                let out = self.eval_node(branch, env)?;
                let Some(val) = out.value else {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                };
                let trace = if self.with_trace {
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: "Conditional".to_owned(),
                        operation: "Conditional".to_owned(),
                        inputs: vec![TraceInput {
                            label: branch.node_id().to_string(),
                            value: val,
                            weight: None,
                            status_note: "SelectedBranch".to_owned(),
                        }],
                        dropped_or_replaced: Vec::new(),
                        raw_value: val,
                        rounded_value: val,
                        rounding_applied: None,
                        children: out.trace.into_iter().collect(),
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(val),
                    trace,
                })
            }
            FormulaNode::BinaryOp { id, op, lhs, rhs } => {
                let l_out = self.eval_node(lhs, env)?;
                let r_out = self.eval_node(rhs, env)?;
                let (Some(lv), Some(rv)) = (l_out.value, r_out.value) else {
                    return Ok(NodeEvalOut {
                        value: None,
                        trace: None,
                    });
                };
                let res = match op {
                    BinaryOpKind::Add => checked_add(lv, rv, id)?,
                    BinaryOpKind::Sub => checked_sub(lv, rv, id)?,
                    BinaryOpKind::Mul => checked_mul(lv, rv, id)?,
                    BinaryOpKind::Div => checked_div(lv, rv, id)?,
                    BinaryOpKind::Min => lv.min(rv),
                    BinaryOpKind::Max => lv.max(rv),
                };
                let trace = if self.with_trace {
                    let mut children = Vec::new();
                    if let Some(t) = l_out.trace {
                        children.push(t);
                    }
                    if let Some(t) = r_out.trace {
                        children.push(t);
                    }
                    Some(TraceNode {
                        node_id: id.clone(),
                        label: format!("{op:?}"),
                        operation: format!("BinaryOp({op:?})"),
                        inputs: vec![
                            TraceInput {
                                label: lhs.node_id().to_string(),
                                value: lv,
                                weight: None,
                                status_note: "Lhs".to_owned(),
                            },
                            TraceInput {
                                label: rhs.node_id().to_string(),
                                value: rv,
                                weight: None,
                                status_note: "Rhs".to_owned(),
                            },
                        ],
                        dropped_or_replaced: Vec::new(),
                        raw_value: res,
                        rounded_value: res,
                        rounding_applied: None,
                        children,
                    })
                } else {
                    None
                };
                Ok(NodeEvalOut {
                    value: Some(res),
                    trace,
                })
            }
        }
    }

    fn eval_condition(
        &mut self,
        cond: &Condition,
        env: &BTreeMap<EvalId, GradeStatus>,
    ) -> Result<bool, EvalError> {
        match cond {
            Condition::Compare { lhs, op, rhs } => {
                let l = self.eval_node(lhs, env)?.value;
                let r = self.eval_node(rhs, env)?.value;
                let (Some(lv), Some(rv)) = (l, r) else {
                    return Ok(false);
                };
                Ok(match op {
                    CmpOp::Lt => lv < rv,
                    CmpOp::Lte => lv <= rv,
                    CmpOp::Eq => lv == rv,
                    CmpOp::Neq => lv != rv,
                    CmpOp::Gte => lv >= rv,
                    CmpOp::Gt => lv > rv,
                })
            }
            Condition::StatusIs {
                eval_id,
                status_kind,
            } => {
                let st = env
                    .get(eval_id)
                    .cloned()
                    .unwrap_or(GradeStatus::Pending);
                Ok(st.kind() == *status_kind)
            }
            Condition::And(list) => {
                for c in list {
                    if !self.eval_condition(c, env)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Condition::Or(list) => {
                for c in list {
                    if self.eval_condition(c, env)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Condition::Not(inner) => Ok(!self.eval_condition(inner, env)?),
        }
    }
}

/// Deterministically evaluates a validated `CourseSchema` with exact `Decimal` arithmetic.
pub fn evaluate(
    validated: &ValidatedSchema,
    inputs: &EvalInputs,
    mode: EvalMode,
    with_trace: bool,
) -> Result<EvalResult, EvalError> {
    validate_inputs(validated, inputs).map_err(EvalError::InvalidInputs)?;
    evaluate_unchecked(validated, &inputs.grades, mode, with_trace)
}

/// Internal evaluator used by the simulator after inputs have already been validated.
pub(crate) fn evaluate_unchecked(
    validated: &ValidatedSchema,
    env: &BTreeMap<EvalId, GradeStatus>,
    mode: EvalMode,
    with_trace: bool,
) -> Result<EvalResult, EvalError> {
    let mut evaluator = Evaluator {
        validated,
        mode,
        with_trace,
        gate_failures: Vec::new(),
    };
    let out = evaluator.eval_node(&validated.schema().root, env)?;
    let Some(raw) = out.value else {
        return Err(EvalError::InsufficientData {
            node_id: validated.schema().root.node_id().clone(),
        });
    };

    let final_value = match validated.schema().final_rounding {
        Some(policy) => policy.apply(raw),
        None => raw,
    };

    let gate_blocked = !evaluator.gate_failures.is_empty();
    let pass_status = if !gate_blocked && final_value >= validated.schema().scale.passing_grade {
        PassStatus::Passed
    } else {
        PassStatus::Failed
    };

    Ok(EvalResult {
        raw_value: raw,
        final_value,
        pass_status,
        gate_failures: evaluator.gate_failures,
        trace: out.trace,
    })
}
