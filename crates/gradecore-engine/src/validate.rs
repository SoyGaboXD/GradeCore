use crate::ast::{BinaryOpKind, Condition, FormulaNode, SubstitutePolicy};
use crate::error::ValidationError;
use crate::model::{CourseSchema, EvalInputs};
use gradecore_common::{EvalId, GradeStatus, NodeId};
use rust_decimal::Decimal;
use std::collections::{BTreeMap, BTreeSet};

/// Maximum permitted nesting depth of a `FormulaNode` AST.
pub const MAX_AST_DEPTH: usize = 16;
/// Maximum permitted total nodes in a `FormulaNode` AST.
pub const MAX_AST_NODES: usize = 512;
/// Maximum permitted evaluations in a single course schema.
pub const MAX_EVALUATIONS: usize = 256;
/// Maximum permitted character length of a formula DSL string.
pub const MAX_FORMULA_LEN: usize = 2048;

const WEIGHT_TOLERANCE: Decimal = Decimal::from_parts(1, 0, 0, false, 4); // 0.0001

/// A `CourseSchema` that has passed all static structural, referential, and complexity checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedSchema {
    schema: CourseSchema,
    eval_map: BTreeMap<EvalId, usize>,
}

impl ValidatedSchema {
    /// Returns the inner validated `CourseSchema`.
    pub const fn schema(&self) -> &CourseSchema {
        &self.schema
    }

    /// Returns the `EvaluationDef` for `eval_id`, if present.
    pub fn evaluation_def(&self, eval_id: &EvalId) -> Option<&crate::model::EvaluationDef> {
        self.eval_map
            .get(eval_id)
            .and_then(|&idx| self.schema.evaluations.get(idx))
    }
}

struct WalkCtx<'a> {
    eval_ids: &'a BTreeSet<EvalId>,
    seen_nodes: BTreeSet<NodeId>,
    node_count: usize,
    max_depth: usize,
    errors: Vec<ValidationError>,
}

impl<'a> WalkCtx<'a> {
    fn visit_node(&mut self, node: &FormulaNode, depth: usize) {
        self.node_count += 1;
        if depth > self.max_depth {
            self.max_depth = depth;
        }
        if depth > MAX_AST_DEPTH || self.node_count > MAX_AST_NODES {
            // Stop descending to avoid runaway recursion; exact limit errors emitted at end.
            return;
        }

        let nid = node.node_id().clone();
        if !self.seen_nodes.insert(nid.clone()) {
            self.errors
                .push(ValidationError::DuplicateNodeId { node_id: nid });
        }

        match node {
            FormulaNode::EvalRef { id, eval_id }
            | FormulaNode::OptionalEval { id, eval_id, .. } => {
                if !self.eval_ids.contains(eval_id) {
                    self.errors.push(ValidationError::UnknownEvalId {
                        node_id: id.clone(),
                        eval_id: eval_id.clone(),
                    });
                }
            }
            FormulaNode::Constant { .. } => {}
            FormulaNode::WeightedAverage {
                id,
                items,
                expected_weight_sum,
                ..
            } => {
                if items.is_empty() {
                    self.errors.push(ValidationError::EmptyItems {
                        node_id: id.clone(),
                    });
                    return;
                }
                let mut sum = Decimal::ZERO;
                for item in items {
                    if item.weight.is_sign_negative() {
                        self.errors.push(ValidationError::NegativeWeight {
                            node_id: id.clone(),
                            weight: item.weight,
                        });
                    }
                    sum = sum.saturating_add(item.weight);
                    self.visit_node(&item.node, depth + 1);
                }
                if let Some(expected) = expected_weight_sum {
                    if (sum - *expected).abs() > WEIGHT_TOLERANCE {
                        self.errors.push(ValidationError::WeightSumMismatch {
                            node_id: id.clone(),
                            actual: sum,
                            expected: *expected,
                        });
                    }
                }
            }
            FormulaNode::SimpleAverage { id, items, .. } => {
                if items.is_empty() {
                    self.errors.push(ValidationError::EmptyItems {
                        node_id: id.clone(),
                    });
                    return;
                }
                for child in items {
                    self.visit_node(child, depth + 1);
                }
            }
            FormulaNode::Group { child, .. } | FormulaNode::Round { child, .. } => {
                self.visit_node(child, depth + 1);
            }
            FormulaNode::Clamp {
                id,
                child,
                min,
                max,
            } => {
                if min > max {
                    self.errors.push(ValidationError::InvalidClampBounds {
                        node_id: id.clone(),
                        min: *min,
                        max: *max,
                    });
                }
                self.visit_node(child, depth + 1);
            }
            FormulaNode::DropExtremes {
                id,
                count,
                items,
                min_remaining,
                ..
            } => {
                if items.is_empty() {
                    self.errors.push(ValidationError::EmptyItems {
                        node_id: id.clone(),
                    });
                    return;
                }
                let min_rem = (*min_remaining).max(1);
                if items.len() < min_rem || *count > items.len().saturating_sub(min_rem) {
                    self.errors.push(ValidationError::InvalidDropCount {
                        node_id: id.clone(),
                        drop_count: *count,
                        min_remaining: min_rem,
                        total_items: items.len(),
                    });
                }
                for item in items {
                    if item.weight.is_sign_negative() {
                        self.errors.push(ValidationError::NegativeWeight {
                            node_id: id.clone(),
                            weight: item.weight,
                        });
                    }
                    self.visit_node(&item.node, depth + 1);
                }
            }
            FormulaNode::Substitute {
                id,
                substitute_eval,
                targets,
                policy,
                condition,
                inner,
                ..
            } => {
                if !self.eval_ids.contains(substitute_eval) {
                    self.errors.push(ValidationError::UnknownEvalId {
                        node_id: id.clone(),
                        eval_id: substitute_eval.clone(),
                    });
                }
                if targets.is_empty() {
                    self.errors.push(ValidationError::SubstituteEmptyTargets {
                        node_id: id.clone(),
                    });
                }
                for target in targets {
                    if target == substitute_eval {
                        self.errors.push(ValidationError::SubstituteSelfTarget {
                            node_id: id.clone(),
                            eval_id: target.clone(),
                        });
                    }
                    if !self.eval_ids.contains(target) {
                        self.errors.push(ValidationError::UnknownEvalId {
                            node_id: id.clone(),
                            eval_id: target.clone(),
                        });
                    }
                }
                if let SubstitutePolicy::ReplaceSpecific(target) = policy {
                    if !self.eval_ids.contains(target) {
                        self.errors.push(ValidationError::UnknownEvalId {
                            node_id: id.clone(),
                            eval_id: target.clone(),
                        });
                    }
                }
                if let Some(cond) = condition {
                    self.visit_condition(cond, id, depth + 1);
                }
                self.visit_node(inner, depth + 1);
            }
            FormulaNode::Adjustment {
                id,
                base,
                delta,
                clamp_min,
                clamp_max,
                ..
            } => {
                if let (Some(lo), Some(hi)) = (clamp_min, clamp_max) {
                    if lo > hi {
                        self.errors.push(ValidationError::InvalidClampBounds {
                            node_id: id.clone(),
                            min: *lo,
                            max: *hi,
                        });
                    }
                }
                self.visit_node(base, depth + 1);
                self.visit_node(delta, depth + 1);
            }
            FormulaNode::MinScoreGate {
                target, subject, ..
            } => {
                self.visit_node(target, depth + 1);
                self.visit_node(subject, depth + 1);
            }
            FormulaNode::Conditional {
                id,
                condition,
                then_branch,
                else_branch,
            } => {
                self.visit_condition(condition, id, depth + 1);
                self.visit_node(then_branch, depth + 1);
                self.visit_node(else_branch, depth + 1);
            }
            FormulaNode::BinaryOp { id, op, lhs, rhs } => {
                if *op == BinaryOpKind::Div {
                    if let FormulaNode::Constant { value, .. } = rhs.as_ref() {
                        if value.is_zero() {
                            self.errors.push(ValidationError::StaticDivisionByZero {
                                node_id: id.clone(),
                            });
                        }
                    }
                }
                self.visit_node(lhs, depth + 1);
                self.visit_node(rhs, depth + 1);
            }
        }
    }

    fn visit_condition(&mut self, cond: &Condition, owner: &NodeId, depth: usize) {
        if depth > MAX_AST_DEPTH {
            self.max_depth = depth;
            return;
        }
        match cond {
            Condition::Compare { lhs, rhs, .. } => {
                self.visit_node(lhs, depth + 1);
                self.visit_node(rhs, depth + 1);
            }
            Condition::StatusIs { eval_id, .. } => {
                if !self.eval_ids.contains(eval_id) {
                    self.errors.push(ValidationError::UnknownEvalId {
                        node_id: owner.clone(),
                        eval_id: eval_id.clone(),
                    });
                }
            }
            Condition::And(list) | Condition::Or(list) => {
                for c in list {
                    self.visit_condition(c, owner, depth + 1);
                }
            }
            Condition::Not(inner) => self.visit_condition(inner, owner, depth + 1),
        }
    }
}

/// Validates a `CourseSchema`, collecting all structural, referential, and complexity errors.
pub fn validate_schema(schema: CourseSchema) -> Result<ValidatedSchema, Vec<ValidationError>> {
    let mut errors = Vec::new();

    if schema.scale.min >= schema.scale.max
        || schema.scale.passing_grade < schema.scale.min
        || schema.scale.passing_grade > schema.scale.max
        || schema.scale.step <= Decimal::ZERO
    {
        errors.push(ValidationError::InvalidGradeScale {
            min: schema.scale.min,
            max: schema.scale.max,
            passing: schema.scale.passing_grade,
            step: schema.scale.step,
        });
    }

    if schema.evaluations.len() > MAX_EVALUATIONS {
        errors.push(ValidationError::MaxEvaluationsExceeded {
            actual: schema.evaluations.len(),
            max: MAX_EVALUATIONS,
        });
    }

    let mut eval_ids = BTreeSet::new();
    let mut eval_map = BTreeMap::new();
    for (idx, def) in schema.evaluations.iter().enumerate() {
        if !EvalId::is_valid(def.id.as_str()) {
            errors.push(ValidationError::InvalidEvalId {
                eval_id: def.id.as_str().to_owned(),
                reason: "must be 1..=64 ASCII alphanumeric, '_' or '-' chars".to_owned(),
            });
        }
        if !eval_ids.insert(def.id.clone()) {
            errors.push(ValidationError::DuplicateEvalId {
                eval_id: def.id.clone(),
            });
        } else {
            eval_map.insert(def.id.clone(), idx);
        }
    }

    let mut ctx = WalkCtx {
        eval_ids: &eval_ids,
        seen_nodes: BTreeSet::new(),
        node_count: 0,
        max_depth: 0,
        errors: Vec::new(),
    };
    ctx.visit_node(&schema.root, 1);

    if ctx.max_depth > MAX_AST_DEPTH {
        errors.push(ValidationError::MaxAstDepthExceeded {
            actual: ctx.max_depth,
            max: MAX_AST_DEPTH,
        });
    }
    if ctx.node_count > MAX_AST_NODES {
        errors.push(ValidationError::MaxAstNodesExceeded {
            actual: ctx.node_count,
            max: MAX_AST_NODES,
        });
    }
    errors.extend(ctx.errors);

    if errors.is_empty() {
        Ok(ValidatedSchema { schema, eval_map })
    } else {
        Err(errors)
    }
}

/// Validates that all grade inputs lie within valid scale bounds and reference known evaluations.
pub fn validate_inputs(
    validated: &ValidatedSchema,
    inputs: &EvalInputs,
) -> Result<(), Vec<ValidationError>> {
    let scale = &validated.schema().scale;
    let mut errors = Vec::new();

    for (eval_id, status) in &inputs.grades {
        let Some(def) = validated.evaluation_def(eval_id) else {
            errors.push(ValidationError::UnknownEvalId {
                node_id: NodeId::new("inputs"),
                eval_id: eval_id.clone(),
            });
            continue;
        };

        let allow_extra = scale.allow_extra_credit || def.allow_extra_credit;
        if let GradeStatus::Recorded(v) | GradeStatus::Hypothetical(v) = status {
            if *v < scale.min || (!allow_extra && *v > scale.max) {
                errors.push(ValidationError::GradeOutOfRange {
                    eval_id: eval_id.clone(),
                    value: *v,
                    min: scale.min,
                    max: scale.max,
                });
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
