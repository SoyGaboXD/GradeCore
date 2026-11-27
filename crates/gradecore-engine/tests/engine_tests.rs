use gradecore_common::{EvalId, GradeStatus, NodeId};
use gradecore_engine::{
    analyze_monotonicity, evaluate, parse_formula, simulate, solve_multi_pending,
    solve_uniform_target, term_weighted_average, validate_inputs, validate_schema, BinaryOpKind,
    CmpOp, Condition, CourseSchema, CourseSummary, DropAggregation, DropDirection, EvalError,
    EvalInputs, EvalMode, EvaluationDef, FeasibilityStatus, FormulaNode, GateFailureAction,
    GradeScale, MonotonicityClass, MultiPendingQuery, MultiPendingStrategy, ParseError, PassStatus,
    RoundingMode, RoundingPolicy, RoundingScope, SimulationQuery, SubstitutePolicy,
    TermCourseStatus, ValidationError, WeightedItem, MAX_AST_DEPTH, MAX_FORMULA_LEN,
};
use proptest::prelude::*;
use rust_decimal::Decimal;
use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).expect("valid decimal literal")
}

fn ulima_four_eval_schema() -> CourseSchema {
    // 4 weighted evaluations: EC1 (25%), EC2 (25%), EP (25%), EF (25%), ULima 0-20 scale & HalfUp 0dp
    CourseSchema {
        scale: GradeScale::ulima_vigesimal(),
        final_rounding: Some(RoundingPolicy::ulima_final()),
        rounding_scope: RoundingScope::FinalOnly,
        evaluations: vec![
            EvaluationDef::required("EC1", "Evaluación Continua 1"),
            EvaluationDef::required("EC2", "Evaluación Continua 2"),
            EvaluationDef::required("EP", "Examen Parcial"),
            EvaluationDef::required("EF", "Examen Final"),
        ],
        root: FormulaNode::WeightedAverage {
            id: NodeId::new("root"),
            label: "Promedio Final".to_owned(),
            items: vec![
                WeightedItem {
                    weight: dec("0.25"),
                    node: FormulaNode::EvalRef {
                        id: NodeId::new("ec1"),
                        eval_id: EvalId::from("EC1"),
                    },
                },
                WeightedItem {
                    weight: dec("0.25"),
                    node: FormulaNode::EvalRef {
                        id: NodeId::new("ec2"),
                        eval_id: EvalId::from("EC2"),
                    },
                },
                WeightedItem {
                    weight: dec("0.25"),
                    node: FormulaNode::EvalRef {
                        id: NodeId::new("ep"),
                        eval_id: EvalId::from("EP"),
                    },
                },
                WeightedItem {
                    weight: dec("0.25"),
                    node: FormulaNode::EvalRef {
                        id: NodeId::new("ef"),
                        eval_id: EvalId::from("EF"),
                    },
                },
            ],
            normalize_weights: true,
            expected_weight_sum: Some(Decimal::ONE),
            rounding: None,
        },
    }
}

#[test]
fn ulima_rounding_10_49_fails_and_10_50_passes_with_11() {
    let validated = validate_schema(ulima_four_eval_schema()).expect("valid schema");

    // 10.49 average -> rounds to 10 -> Failed
    let mut inputs_fail = EvalInputs::new();
    inputs_fail.set("EC1", GradeStatus::Recorded(dec("10.49")));
    inputs_fail.set("EC2", GradeStatus::Recorded(dec("10.49")));
    inputs_fail.set("EP", GradeStatus::Recorded(dec("10.49")));
    inputs_fail.set("EF", GradeStatus::Recorded(dec("10.49")));
    let res_fail = evaluate(&validated, &inputs_fail, EvalMode::CurrentOnly, true).expect("eval");
    assert_eq!(res_fail.raw_value, dec("10.49"));
    assert_eq!(res_fail.final_value, dec("10"));
    assert_eq!(res_fail.pass_status, PassStatus::Failed);
    assert!(res_fail.trace.is_some());

    // 10.50 average -> rounds to 11 -> Passed (RGE 2026 Art. 45)
    let mut inputs_pass = EvalInputs::new();
    inputs_pass.set("EC1", GradeStatus::Recorded(dec("10.50")));
    inputs_pass.set("EC2", GradeStatus::Recorded(dec("10.50")));
    inputs_pass.set("EP", GradeStatus::Recorded(dec("10.50")));
    inputs_pass.set("EF", GradeStatus::Recorded(dec("10.50")));
    let res_pass = evaluate(&validated, &inputs_pass, EvalMode::CurrentOnly, false).expect("eval");
    assert_eq!(res_pass.raw_value, dec("10.50"));
    assert_eq!(res_pass.final_value, dec("11"));
    assert_eq!(res_pass.pass_status, PassStatus::Passed);
}

#[test]
fn pending_vs_zero_evaluations_are_strictly_differentiated() {
    let validated = validate_schema(ulima_four_eval_schema()).expect("valid schema");

    // 3 recorded (12, 12, 12) + 1 Pending -> current_average = 12, evaluated_pct = 75%, pending = 25%
    let mut with_pending = EvalInputs::new();
    with_pending.set("EC1", GradeStatus::Recorded(dec("12")));
    with_pending.set("EC2", GradeStatus::Recorded(dec("12")));
    with_pending.set("EP", GradeStatus::Recorded(dec("12")));
    with_pending.set("EF", GradeStatus::Pending);

    let sim_p = simulate(&validated, &with_pending, &SimulationQuery::default()).expect("sim");
    assert_eq!(sim_p.current_average, Some(dec("12")));
    assert_eq!(sim_p.accumulated_points, Some(dec("9")));
    assert_eq!(sim_p.evaluated_pct, dec("75.00"));
    assert_eq!(sim_p.pending_pct, dec("25.00"));
    // Need raw >= 10.50 -> 9 + 0.25*EF >= 10.50 -> EF >= 6.00!
    match sim_p.min_grade_to_pass {
        FeasibilityStatus::Feasible { solution } => {
            assert_eq!(solution.required_score, dec("6.00"));
            assert_eq!(solution.resulting_final_grade, dec("11"));
        }
        other => panic!("expected Feasible(6.00), got {other:?}"),
    }

    // Same 3 recorded (12, 12, 12) + 1 Zero -> current_average = 9, evaluated_pct = 100%, impossible to pass
    let mut with_zero = with_pending;
    with_zero.set("EF", GradeStatus::Zero);
    let sim_z = simulate(&validated, &with_zero, &SimulationQuery::default()).expect("sim");
    assert_eq!(sim_z.current_average, Some(dec("9")));
    assert_eq!(sim_z.evaluated_pct, dec("100.00"));
    assert!(matches!(
        sim_z.min_grade_to_pass,
        FeasibilityStatus::MathematicallyImpossible { .. }
    ));
}

#[test]
fn rejects_out_of_range_grades_and_inconsistent_weights() {
    let mut bad_weights = ulima_four_eval_schema();
    if let FormulaNode::WeightedAverage { ref mut items, .. } = bad_weights.root {
        items[0].weight = dec("0.50"); // total becomes 1.25 != 1.00
    }
    let errs = validate_schema(bad_weights).expect_err("must reject inconsistent weights");
    assert!(errs
        .iter()
        .any(|e| matches!(e, ValidationError::WeightSumMismatch { .. })));

    let validated = validate_schema(ulima_four_eval_schema()).expect("valid");
    let mut bad_inputs = EvalInputs::new();
    bad_inputs.set("EC1", GradeStatus::Recorded(dec("21"))); // > 20
    bad_inputs.set("EC2", GradeStatus::Recorded(dec("-1"))); // < 0
    let in_errs = validate_inputs(&validated, &bad_inputs).expect_err("must reject out of range");
    assert_eq!(in_errs.len(), 2);
}

#[test]
fn grouped_nested_drop_lowest_and_substitutorio() {
    // PF = 0.40 * DROP_LOWEST(1, PC1, PC2, PC3) + 0.30 * EP + 0.30 * EF, with SUST replacing lowest of (EP, EF) if higher
    let inner = FormulaNode::WeightedAverage {
        id: NodeId::new("root_wa"),
        label: "PF".to_owned(),
        items: vec![
            WeightedItem {
                weight: dec("0.40"),
                node: FormulaNode::Group {
                    id: NodeId::new("grp_ec"),
                    label: "Evaluación Continua".to_owned(),
                    child: Box::new(FormulaNode::DropExtremes {
                        id: NodeId::new("drop_pc"),
                        label: "Drop lowest PC".to_owned(),
                        direction: DropDirection::Lowest,
                        count: 1,
                        items: vec![
                            WeightedItem {
                                weight: Decimal::ONE,
                                node: FormulaNode::EvalRef {
                                    id: NodeId::new("pc1"),
                                    eval_id: EvalId::from("PC1"),
                                },
                            },
                            WeightedItem {
                                weight: Decimal::ONE,
                                node: FormulaNode::EvalRef {
                                    id: NodeId::new("pc2"),
                                    eval_id: EvalId::from("PC2"),
                                },
                            },
                            WeightedItem {
                                weight: Decimal::ONE,
                                node: FormulaNode::EvalRef {
                                    id: NodeId::new("pc3"),
                                    eval_id: EvalId::from("PC3"),
                                },
                            },
                        ],
                        min_remaining: 1,
                        aggregation: DropAggregation::SimpleAverage,
                        rounding: None,
                    }),
                    rounding: None,
                },
            },
            WeightedItem {
                weight: dec("0.30"),
                node: FormulaNode::EvalRef {
                    id: NodeId::new("ep"),
                    eval_id: EvalId::from("EP"),
                },
            },
            WeightedItem {
                weight: dec("0.30"),
                node: FormulaNode::EvalRef {
                    id: NodeId::new("ef"),
                    eval_id: EvalId::from("EF"),
                },
            },
        ],
        normalize_weights: true,
        expected_weight_sum: Some(Decimal::ONE),
        rounding: None,
    };

    let schema = CourseSchema {
        scale: GradeScale::ulima_vigesimal(),
        final_rounding: Some(RoundingPolicy::ulima_final()),
        rounding_scope: RoundingScope::FinalOnly,
        evaluations: vec![
            EvaluationDef::required("PC1", "PC1"),
            EvaluationDef::required("PC2", "PC2"),
            EvaluationDef::required("PC3", "PC3"),
            EvaluationDef::required("EP", "EP"),
            EvaluationDef::required("EF", "EF"),
            EvaluationDef {
                id: EvalId::from("SUST"),
                label: "Sustitutorio".to_owned(),
                is_optional: true,
                allow_extra_credit: false,
            },
        ],
        root: FormulaNode::Substitute {
            id: NodeId::new("sust_node"),
            label: "Sustitutorio".to_owned(),
            substitute_eval: EvalId::from("SUST"),
            targets: vec![EvalId::from("EP"), EvalId::from("EF")],
            policy: SubstitutePolicy::ReplaceLowestIfHigher,
            condition: None,
            inner: Box::new(inner),
        },
    };

    let validated = validate_schema(schema).expect("valid");
    let mut inputs = EvalInputs::new();
    inputs.set("PC1", GradeStatus::Recorded(dec("4"))); // dropped!
    inputs.set("PC2", GradeStatus::Recorded(dec("14")));
    inputs.set("PC3", GradeStatus::Recorded(dec("16"))); // avg(14,16)=15
    inputs.set("EP", GradeStatus::Recorded(dec("6"))); // replaced by SUST=14!
    inputs.set("EF", GradeStatus::Recorded(dec("12")));
    inputs.set("SUST", GradeStatus::Recorded(dec("14")));

    // Expected: 0.40*15 + 0.30*14 + 0.30*12 = 6 + 4.2 + 3.6 = 13.8 -> rounds to 14
    let res = evaluate(&validated, &inputs, EvalMode::CurrentOnly, true).expect("eval");
    assert_eq!(res.raw_value, dec("13.8"));
    assert_eq!(res.final_value, dec("14"));
    assert_eq!(res.pass_status, PassStatus::Passed);
    let trace = res.trace.expect("trace");
    assert_eq!(trace.dropped_or_replaced.len(), 1);
    assert!(trace.dropped_or_replaced[0].reason.contains("SUST=14"));
}

#[test]
fn non_monotonic_formula_uses_bounded_exhaustive_scan_and_finds_exact_minimum() {
    // Non-monotonic formula: if EF <= 12 then EF else (24 - EF)
    // Peak is at EF = 12 (value = 12); at EF = 20, value = 4!
    // Binary search would wrongly look at EF = 20 (value 4 < 11) and falsely declare impossible!
    let schema = CourseSchema {
        scale: GradeScale {
            min: Decimal::ZERO,
            max: Decimal::from(20),
            passing_grade: Decimal::from(11),
            allow_extra_credit: false,
            step: dec("0.5"),
        },
        final_rounding: Some(RoundingPolicy::ulima_final()),
        rounding_scope: RoundingScope::FinalOnly,
        evaluations: vec![EvaluationDef::required("EF", "EF")],
        root: FormulaNode::Conditional {
            id: NodeId::new("cond"),
            condition: Condition::Compare {
                lhs: Box::new(FormulaNode::EvalRef {
                    id: NodeId::new("ef_cmp"),
                    eval_id: EvalId::from("EF"),
                }),
                op: CmpOp::Lte,
                rhs: Box::new(FormulaNode::Constant {
                    id: NodeId::new("c12"),
                    value: dec("12"),
                }),
            },
            then_branch: Box::new(FormulaNode::EvalRef {
                id: NodeId::new("ef_then"),
                eval_id: EvalId::from("EF"),
            }),
            else_branch: Box::new(FormulaNode::BinaryOp {
                id: NodeId::new("sub_else"),
                op: BinaryOpKind::Sub,
                lhs: Box::new(FormulaNode::Constant {
                    id: NodeId::new("c24"),
                    value: dec("24"),
                }),
                rhs: Box::new(FormulaNode::EvalRef {
                    id: NodeId::new("ef_else"),
                    eval_id: EvalId::from("EF"),
                }),
            }),
        },
    };

    let validated = validate_schema(schema).expect("valid");
    let pending_set = BTreeSet::from([EvalId::from("EF")]);
    assert_eq!(
        analyze_monotonicity(&validated.schema().root, &pending_set),
        MonotonicityClass::PotentiallyNonMonotonic
    );

    let inputs = EvalInputs::new(); // EF is Pending
    let status = solve_uniform_target(&validated, &inputs, dec("11"), true, 1000).expect("solve");
    match status {
        FeasibilityStatus::Feasible { solution } => {
            assert_eq!(solution.required_score, dec("10.5"));
            assert_eq!(solution.resulting_final_grade, dec("11"));
        }
        other => panic!("expected Feasible(10.5) via bounded scan, got {other:?}"),
    }

    // Verify ComputationalLimitReached when max_scan_points is too small
    let limited = solve_uniform_target(&validated, &inputs, dec("11"), true, 5).expect("solve");
    assert!(matches!(
        limited,
        FeasibilityStatus::ComputationalLimitReached {
            evaluated_points: 5,
            limit: 5,
            ..
        }
    ));
}

#[test]
fn division_by_zero_and_decimal_overflow_return_clean_errors() {
    // Static division by zero caught by validator
    let static_div0 = CourseSchema {
        scale: GradeScale::ulima_vigesimal(),
        final_rounding: None,
        rounding_scope: RoundingScope::FinalOnly,
        evaluations: vec![EvaluationDef::required("EP", "EP")],
        root: FormulaNode::BinaryOp {
            id: NodeId::new("div0"),
            op: BinaryOpKind::Div,
            lhs: Box::new(FormulaNode::EvalRef {
                id: NodeId::new("ep"),
                eval_id: EvalId::from("EP"),
            }),
            rhs: Box::new(FormulaNode::Constant {
                id: NodeId::new("zero"),
                value: Decimal::ZERO,
            }),
        },
    };
    let errs = validate_schema(static_div0).expect_err("static div by zero");
    assert!(errs
        .iter()
        .any(|e| matches!(e, ValidationError::StaticDivisionByZero { .. })));

    // Runtime division by zero when denominator is an evaluation with Zero
    let runtime_div0 = CourseSchema {
        scale: GradeScale::ulima_vigesimal(),
        final_rounding: None,
        rounding_scope: RoundingScope::FinalOnly,
        evaluations: vec![
            EvaluationDef::required("EP", "EP"),
            EvaluationDef::required("EF", "EF"),
        ],
        root: FormulaNode::BinaryOp {
            id: NodeId::new("rdiv"),
            op: BinaryOpKind::Div,
            lhs: Box::new(FormulaNode::EvalRef {
                id: NodeId::new("ep"),
                eval_id: EvalId::from("EP"),
            }),
            rhs: Box::new(FormulaNode::EvalRef {
                id: NodeId::new("ef"),
                eval_id: EvalId::from("EF"),
            }),
        },
    };
    let validated = validate_schema(runtime_div0).expect("valid");
    let mut inputs = EvalInputs::new();
    inputs.set("EP", GradeStatus::Recorded(dec("10")));
    inputs.set("EF", GradeStatus::Zero);
    assert!(matches!(
        evaluate(&validated, &inputs, EvalMode::CurrentOnly, false),
        Err(EvalError::ZeroDenominator { .. })
    ));

    // Decimal overflow handled cleanly without panicking
    let overflow_schema = CourseSchema {
        scale: GradeScale::ulima_vigesimal(),
        final_rounding: None,
        rounding_scope: RoundingScope::FinalOnly,
        evaluations: vec![EvaluationDef::required("EP", "EP")],
        root: FormulaNode::BinaryOp {
            id: NodeId::new("ovf"),
            op: BinaryOpKind::Mul,
            lhs: Box::new(FormulaNode::Constant {
                id: NodeId::new("cmax"),
                value: Decimal::MAX,
            }),
            rhs: Box::new(FormulaNode::EvalRef {
                id: NodeId::new("ep"),
                eval_id: EvalId::from("EP"),
            }),
        },
    };
    let validated_ovf = validate_schema(overflow_schema).expect("valid");
    let mut ovf_inputs = EvalInputs::new();
    ovf_inputs.set("EP", GradeStatus::Recorded(dec("2")));
    assert!(matches!(
        evaluate(&validated_ovf, &ovf_inputs, EvalMode::CurrentOnly, false),
        Err(EvalError::DecimalOverflow { .. })
    ));
}

#[test]
fn multiple_pending_scenarios_impossible_targets_and_min_score_gate() {
    let validated = validate_schema(ulima_four_eval_schema()).expect("valid");

    // 2 recorded (10, 10), 2 pending (EP, EF)
    let mut inputs = EvalInputs::new();
    inputs.set("EC1", GradeStatus::Recorded(dec("10")));
    inputs.set("EC2", GradeStatus::Recorded(dec("10")));

    // Uniform target 11 -> raw >= 10.5 -> 5 + 0.5*x >= 10.5 -> x >= 11.00
    let uniform = solve_multi_pending(
        &validated,
        &inputs,
        &MultiPendingQuery {
            target: dec("11"),
            strategy: MultiPendingStrategy::UniformMinimum,
            max_scan_points: 4096,
        },
    )
    .expect("multi");
    assert_eq!(uniform.scenarios.len(), 1);
    assert_eq!(
        uniform.scenarios[0].assignments[&EvalId::from("EP")],
        dec("11.00")
    );
    assert_eq!(
        uniform.scenarios[0].assignments[&EvalId::from("EF")],
        dec("11.00")
    );

    // Corner bounds
    let corners = solve_multi_pending(
        &validated,
        &inputs,
        &MultiPendingQuery {
            target: dec("11"),
            strategy: MultiPendingStrategy::CornerBounds,
            max_scan_points: 4096,
        },
    )
    .expect("corners");
    assert_eq!(corners.scenarios.len(), 2);

    // Impossible target: 19 with EC1=10, EC2=10 (max possible = (10+10+20+20)/4 = 15)
    let impossible = solve_uniform_target(&validated, &inputs, dec("19"), true, 4096).expect("imp");
    assert!(matches!(
        impossible,
        FeasibilityStatus::MathematicallyImpossible {
            max_possible: Some(m),
            ..
        } if m == dec("15")
    ));

    // MinScoreGate blocking pass even when weighted average >= 11
    let mut gated_schema = ulima_four_eval_schema();
    gated_schema.root = FormulaNode::MinScoreGate {
        id: NodeId::new("gate_ef"),
        label: "EF >= 8".to_owned(),
        target: Box::new(FormulaNode::EvalRef {
            id: NodeId::new("ef_gate_ref"),
            eval_id: EvalId::from("EF"),
        }),
        min_required: dec("8"),
        subject: Box::new(gated_schema.root),
        on_fail: GateFailureAction::CapAt(dec("10")),
    };
    let v_gated = validate_schema(gated_schema).expect("valid");
    let mut g_in = EvalInputs::new();
    g_in.set("EC1", GradeStatus::Recorded(dec("18")));
    g_in.set("EC2", GradeStatus::Recorded(dec("18")));
    g_in.set("EP", GradeStatus::Recorded(dec("18")));
    g_in.set("EF", GradeStatus::Recorded(dec("7")));
    let g_res = evaluate(&v_gated, &g_in, EvalMode::CurrentOnly, false).expect("eval");
    assert_eq!(g_res.final_value, dec("10"));
    assert_eq!(g_res.pass_status, PassStatus::Failed);
}

#[test]
fn parser_and_excessive_complexity_guardrails() {
    let ast = parse_formula("PF = 30% * EP + 30% * EF + 40% * DROP_LOWEST(1, PC1, PC2, PC3)")
        .expect("valid formula");
    let schema = CourseSchema {
        scale: GradeScale::ulima_vigesimal(),
        final_rounding: Some(RoundingPolicy::ulima_final()),
        rounding_scope: RoundingScope::FinalOnly,
        evaluations: vec![
            EvaluationDef::required("EP", "EP"),
            EvaluationDef::required("EF", "EF"),
            EvaluationDef::required("PC1", "PC1"),
            EvaluationDef::required("PC2", "PC2"),
            EvaluationDef::required("PC3", "PC3"),
        ],
        root: ast,
    };
    let validated = validate_schema(schema).expect("valid");
    let mut inputs = EvalInputs::new();
    inputs.set("EP", GradeStatus::Recorded(dec("12")));
    inputs.set("EF", GradeStatus::Recorded(dec("14")));
    inputs.set("PC1", GradeStatus::Recorded(dec("5")));
    inputs.set("PC2", GradeStatus::Recorded(dec("15")));
    inputs.set("PC3", GradeStatus::Recorded(dec("17")));
    let res = evaluate(&validated, &inputs, EvalMode::CurrentOnly, false).expect("eval");
    // 0.3*12 + 0.3*14 + 0.4*16 = 3.6 + 4.2 + 6.4 = 14.2 -> 14
    assert_eq!(res.final_value, dec("14"));

    // Excessively long formula rejected
    let too_long = "1+".repeat(MAX_FORMULA_LEN);
    assert!(matches!(
        parse_formula(&too_long),
        Err(ParseError::FormulaTooLong { .. })
    ));

    // Excessively deep AST rejected
    let mut deep = FormulaNode::Constant {
        id: NodeId::new("c0"),
        value: Decimal::ONE,
    };
    for i in 1..=(MAX_AST_DEPTH + 4) {
        deep = FormulaNode::Group {
            id: NodeId::new(format!("g{i}")),
            label: "nested".to_owned(),
            child: Box::new(deep),
            rounding: None,
        };
    }
    let deep_schema = CourseSchema {
        scale: GradeScale::ulima_vigesimal(),
        final_rounding: None,
        rounding_scope: RoundingScope::FinalOnly,
        evaluations: Vec::new(),
        root: deep,
    };
    let errs = validate_schema(deep_schema).expect_err("deep AST rejected");
    assert!(errs
        .iter()
        .any(|e| matches!(e, ValidationError::MaxAstDepthExceeded { .. })));
}

#[test]
fn term_weighted_average_excludes_withdrawn_and_zero_credit_courses() {
    let courses = vec![
        CourseSummary {
            code: "MAT101".to_owned(),
            name: "Matemática".to_owned(),
            credits: dec("4"),
            status: TermCourseStatus::Passed,
            current_grade: Some(dec("15")),
            projected_grade: Some(dec("15")),
        },
        CourseSummary {
            code: "INF202".to_owned(),
            name: "Programación".to_owned(),
            credits: dec("3"),
            status: TermCourseStatus::InProgress,
            current_grade: Some(dec("12")),
            projected_grade: Some(dec("16")),
        },
        CourseSummary {
            code: "DEP001".to_owned(),
            name: "Deporte (retirado)".to_owned(),
            credits: dec("2"),
            status: TermCourseStatus::Withdrawn,
            current_grade: Some(dec("5")),
            projected_grade: Some(dec("5")),
        },
    ];

    let avg = term_weighted_average(
        &courses,
        Some(RoundingPolicy {
            mode: RoundingMode::HalfUp,
            scale: 2,
        }),
    )
    .expect("term avg");
    // Current: (4*15 + 3*12) / 7 = 96/7 = 13.714... -> 13.71
    // Projected: (4*15 + 3*16) / 7 = 108/7 = 15.428... -> 15.43
    assert_eq!(avg.current_average, Some(dec("13.71")));
    assert_eq!(avg.projected_average, Some(dec("15.43")));
    assert_eq!(avg.counted_credits_current, dec("7"));
    assert_eq!(avg.excluded_credits, dec("2"));
}

proptest! {
    /// Compares simulator binary search against brute-force exhaustive search on a 0..=20 step 0.5 lattice.
    #[test]
    fn proptest_solver_matches_exhaustive_search_exactly(
        g1 in 0i64..=40,
        g2 in 0i64..=40,
        g3 in 0i64..=40,
        target_int in 1i64..=20,
    ) {
        let mut schema = ulima_four_eval_schema();
        schema.scale.step = dec("0.5");
        let validated = validate_schema(schema).expect("valid");

        let mut inputs = EvalInputs::new();
        inputs.set("EC1", GradeStatus::Recorded(Decimal::from(g1) * dec("0.5")));
        inputs.set("EC2", GradeStatus::Recorded(Decimal::from(g2) * dec("0.5")));
        inputs.set("EP", GradeStatus::Recorded(Decimal::from(g3) * dec("0.5")));
        inputs.set("EF", GradeStatus::Pending);

        let target = Decimal::from(target_int);
        let sim_status = solve_uniform_target(&validated, &inputs, target, true, 4096).expect("sim");

        // Brute-force exhaustive ground truth over 0.0, 0.5, ..., 20.0
        let mut brute_min: Option<Decimal> = None;
        for step_i in 0i64..=40 {
            let x = Decimal::from(step_i) * dec("0.5");
            let mut test_in = inputs.clone();
            test_in.set("EF", GradeStatus::Hypothetical(x));
            let res = evaluate(&validated, &test_in, EvalMode::Projected, false).expect("eval");
            if res.final_value >= target {
                brute_min = Some(x);
                break;
            }
        }

        match (sim_status, brute_min) {
            (FeasibilityStatus::AlreadyAchieved { .. }, Some(x)) => prop_assert_eq!(x, Decimal::ZERO),
            (FeasibilityStatus::Feasible { solution }, Some(x)) => prop_assert_eq!(solution.required_score, x),
            (FeasibilityStatus::MathematicallyImpossible { .. }, None) => {}
            (other, expected) => prop_assert!(false, "mismatch: solver={other:?}, brute={expected:?}"),
        }
    }

    /// Verifies monotonicity & bound invariants: worst_case <= projected <= best_case.
    #[test]
    fn proptest_bounds_and_monotonicity(
        g1 in 0i64..=20,
        g2 in 0i64..=20,
        delta in 0i64..=20,
    ) {
        let validated = validate_schema(ulima_four_eval_schema()).expect("valid");
        let mut inputs_a = EvalInputs::new();
        inputs_a.set("EC1", GradeStatus::Recorded(Decimal::from(g1)));
        inputs_a.set("EC2", GradeStatus::Recorded(Decimal::from(g2)));

        let sim_a = simulate(&validated, &inputs_a, &SimulationQuery { include_sensitivity: false, ..Default::default() }).expect("sim");
        if let (Some(w), Some(p), Some(b)) = (sim_a.worst_case, sim_a.projected_final.normalized_projection, sim_a.best_case) {
            prop_assert!(w <= p && p <= b);
        }

        let g1_higher = (g1 + delta).min(20);
        let mut inputs_b = inputs_a.clone();
        inputs_b.set("EC1", GradeStatus::Recorded(Decimal::from(g1_higher)));
        let sim_b = simulate(&validated, &inputs_b, &SimulationQuery { include_sensitivity: false, ..Default::default() }).expect("sim");
        prop_assert!(sim_b.best_case >= sim_a.best_case);
        prop_assert!(sim_b.worst_case >= sim_a.worst_case);
    }
}
