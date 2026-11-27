# GradeCore Engine — Mathematical & Simulator Specification

> **Crate:** `crates/gradecore-engine`  
> **Owner:** Agent 1 — Core Engine  
> **Guarantees:** Pure Rust, `#![forbid(unsafe_code)]`, zero OS/UI/Tauri/SQLite dependencies, 100% deterministic `rust_decimal::Decimal` arithmetic.

---

## 1. Design Principles

1. **Exact Base-10 Arithmetic:** All grades, weights, credits, and thresholds use `rust_decimal::Decimal` (128-bit fixed-point, 28–29 significant digits). IEEE-754 floating-point types (`f32`/`f64`) are prohibited in grading calculations to eliminate rounding boundary errors (e.g., `10.499999999999998` vs `10.50`).
2. **Zero Arbitrary Code Execution:** Academic formulas are represented as a closed, validated, declarative AST (`FormulaNode`). There are no loops, no recursion at runtime, no reflection, and no I/O.
3. **Full Explainability:** Every evaluation can emit a structured `EvaluationTrace` tree showing exact inputs, weights, dropped/substituted evaluations, raw decimal values, and rounding steps.
4. **No Unfounded Statistics:** The simulator reports exact mathematical bounds, required scores, and sensitivity deltas—never fabricated pass probabilities.

## 2. Core Domain Types

### 2.1 Strict Grade Status Model

```rust
pub enum GradeStatus {
    /// Officially graded evaluation. Counts in numerator and evaluated weight.
    Recorded(Decimal),
    /// Not yet graded. Excluded from current average; solved by Simulator.
    Pending,
    /// User what-if value. Included in projections, isolated from Recorded grades.
    Hypothetical(Decimal),
    /// Explicit 0.0 (e.g., missed exam / NSP). Counts as 0 in numerator AND evaluated weight.
    Zero,
    /// Voided / excused evaluation. Excluded from numerator AND denominator.
    Annulled,
    /// Replaced by a substitutory exam. Original preserved for audit; excluded from sum.
    Substituted {
        original: Option<Decimal>,
        replaced_by: EvalId,
    },
}
```

### 2.2 Scale & Rounding Configuration

- **`GradeScale`:** `{ min: Decimal, max: Decimal, passing_grade: Decimal, allow_extra_credit: bool, step: Decimal }`.
- **`RoundingMode`:** `HalfUp` (`MidpointAwayFromZero`), `HalfEven` (`MidpointNearestEven`), `Floor`, `Ceiling`, `Truncate`.
- **`RoundingPolicy`:** `{ mode: RoundingMode, scale: u32 }`.
- **`RoundingScope`:** `PerStage` (round each group/stage), `FinalOnly` (full precision internally, round once at root), or `Hybrid` (explicit `FormulaNode::Round` nodes apply).

## 3. Declarative Safe AST (`FormulaNode`)

```mermaid
flowchart TD
    Root["CourseSchema.root (FormulaNode)"]
    WA["WeightedAverage\n(weights, normalize, rounding)"]
    SA["SimpleAverage"]
    GRP["Group (nested hierarchy)"]
    DROP["DropExtremes\n(Lowest/Highest N, min_remaining)"]
    SUB["Substitute\n(Sustitutorio: ReplaceLowest / Specific / IfHigher)"]
    ADJ["Adjustment\n(Bonus / Penalty + clamp)"]
    GATE["MinScoreGate\n(min_required -> CapAt / ForceFail / FlagOnly)"]
    OPT["OptionalEval\n(include_if_improves)"]
    COND["Conditional\n(Compare / StatusIs / And / Or / Not)"]
    BIN["BinaryOp\n(Add, Sub, Mul, Div, Min, Max)"]
    LEAF["EvalRef / Constant / Clamp / Round"]

    Root --> WA & SA & GRP & DROP & SUB & ADJ & GATE & OPT & COND & BIN & LEAF
```

- **Optional Formula DSL Parser:** A ~200-LOC recursive-descent parser compiles human-readable expressions (e.g., `0.30*EP + 0.30*EF + 0.40*DROP_LOWEST(1, PC1, PC2, PC3, PC4)`) directly into `FormulaNode`. All validation, evaluation, and simulation operate exclusively on the validated AST.

## 4. Validation & Anti-DoS Guardrails

Pre-flight validation returns `Result<ValidatedSchema, Vec<ValidationError>>` collecting all errors:
- **Weight Integrity:** Weights must be `>= 0`; `WeightedAverage` verifies `|sum(weights) - expected_sum| <= 0.0001`.
- **Division by Zero:** Static check for constant zero divisors; runtime check returns structured `EvalOutcome::InsufficientData` or `EvalError::ZeroDenominator` (never panics).
- **Range Checks:** `Recorded(v)` and `Hypothetical(v)` must lie in `[scale.min, scale.max]` unless `allow_extra_credit` is true.
- **Referential Integrity & Cycle Detection:** All `EvalRef` and `Substitute` targets must exist; `substitute_eval` cannot target itself; 3-color DFS prevents cyclic graphs.
- **Complexity Caps:** `MAX_AST_DEPTH = 16`, `MAX_AST_NODES = 512`, `MAX_EVALUATIONS = 256`, `MAX_SOLVER_PENDING_VARS = 12`, `drop.count <= items.len() - min_remaining`.

## 5. Grade Simulator Specification

### 5.1 Computed Metrics (`SimulationReport`)
1. **`current_average: Option<Decimal>`:** Evaluates `Recorded` + `Zero` + active `Substituted` with weights normalized over evaluated items (`None` if 0% evaluated).
2. **`accumulated_points: Decimal`:** Evaluates AST with all `Pending`/`Hypothetical` set to `scale.min` (points already locked in).
3. **`evaluated_pct` & `pending_pct`:** Effective weight percentages excluding `Annulled` (`evaluated_pct + pending_pct == 100`).
4. **`projected_final_average`:** Evaluates `Recorded` + `Zero` + `Substituted` + `Hypothetical` (exposing both normalized projection and carry-forward projection when `Pending` items remain).
5. **`best_case` & `worst_case`:** AST evaluated with all remaining `Pending` at `scale.max` vs `scale.min`.
6. **`feasibility_check(target)`:** Returns `AlreadyAchieved`, `Feasible { required }`, `MathematicallyImpossible { max_possible, deficit }`, or `BlockedByGate { gate_id, reason }`.

### 5.2 Exact Required-Grade Solver (Single & Multi-Pending)
- **Single-Pending / Uniform Target Solver:**
  - *Affine Fast Path:* When no non-linear nodes affect pending variables, solves $x_{\text{req}} = (T - \text{accumulated\_points}) / W_{\text{pending}}$ rounded up to `scale.step`, verified against the rounding policy.
  - *General Non-Linear Path:* Runs exact `Decimal` binary search over the discrete `scale.step` lattice ($\le 15$ AST evaluations, sub-millisecond). Accurately handles rounding cliffs (e.g., `10.50 -> 11`), `DropExtremes` transitions, `Substitute` activation, and `MinScoreGate` thresholds.
- **Multi-Pending Strategies ($k \ge 2$ pending evaluations):**
  - `Uniform`: Identical minimum score $x$ across all $k$ pending items.
  - `Anchored`: User pins $k-1$ items as `Hypothetical`; solver computes exact required score on the single remaining `Pending` item.
  - `CornerBounds`: For each pending item $e_i$, reports minimum needed if all other pending items achieve `scale.max`, and score needed if others match `current_average`.
  - `ProportionalEffort`: Distributes target according to user-chosen relative weights with iterative water-filling clamping to `[scale.min, scale.max]`.
- **Sensitivity / Impact Analysis:** Computes `max_swing` (`eval(max) - eval(min)`), `marginal_impact_per_point`, and `is_critical_gate` for each pending evaluation.
- **Term Weighted Average:** Computes $\sum (c_i \cdot g_i) / \sum c_i$ over credit-bearing courses (excluding withdrawn/zero-credit courses), supporting both current and projected term averages.

### 5.3 Explainability Trace (`EvaluationTrace`)
Every calculation produces a tree of `TraceNode { node_id, label, operation, inputs, dropped_or_replaced, raw_value, rounded_value, rounding_applied, children }` so the UI can explain *why* a grade or required score has its exact value.
