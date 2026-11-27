# GradeCore — Testing & Quality Assurance Strategy

> **Policy:** Every critical mathematical result, rounding boundary, and syllabus parsing rule must have deterministic, reproducible test cases. Never use real private student records or copyrighted private syllabi as public test fixtures.

---

## 1. Testing Pyramid & Tooling

| Layer | Scope | Tooling | Execution Cadence |
| :--- | :--- | :--- | :--- |
| **Rust Unit Tests** | AST evaluation, rounding modes, grade statuses, validation errors, SQLite repos | `cargo test --workspace` | Every commit & PR |
| **Property-Based Tests** | Mathematical monotonicity, solver soundness, bound invariants (`worst <= proj <= best`), AST fuzzing | `proptest` (`1.12.x`) | Every PR (256+ cases/prop) |
| **Golden Academic Fixtures** | Peruvian 0–20 (`10.49` vs `10.50` half-up), substitutorio, drop-lowest-N, repeated-course GPA, US 0–100/4.0 | JSON fixtures in `tests/fixtures/` | Every PR |
| **SQLite & Migration Tests** | `Migrations::validate()`, `PRAGMA foreign_key_check`, WAL concurrency, hot backup/restore, JSON export round-trip, secure wipe | `rusqlite` in-memory + tempdir tests | Every PR |
| **Synthetic Syllabus Tests** | Synthetic/anonymized PDFs, pasted text, manual formulas, Spanish diacritics (`áéíóúñü`), conflict detection, Stage 0 limits (oversized/corrupt PDFs) | `cargo test -p gradecore-syllabus` | Every PR |
| **Frontend Unit & Component** | Screens, `inputMode="decimal"` normalization, simulator store, accessibility roles (`getByRole`), IPC mocks | `vitest` + `@testing-library/react` + `@tauri-apps/api/mocks` | Every PR |
| **Frontend E2E & Responsive** | User flows across Compact (`360×800` touch), Tablet (`768×1024`), Desktop (`1280×800`) viewports | `@playwright/test` | PRs touching `src/` & `main` |
| **Static Analysis & Audits** | Formatting, lints, license allowlist, RustSec & npm CVEs | `rustfmt`, `clippy -D warnings`, `cargo-deny`, `cargo-audit`, `osv-scanner`, `license-checker-rseidelsohn` | Every PR |
| **Real Device & Platform QA** | Physical Android ARM64 (cold start, RAM, SAF, TalkBack, 16 KB page alignment); Windows 11 x64 (Alpha 0.7+) | Manual QA checklist + `adb` profilers + Criterion.rs | Pre-milestone & Release |

## 2. Mandatory Mathematical Invariants (`proptest`)

1. **Monotonicity:** Increasing any `Recorded` grade never decreases the final grade (absent explicit penalty nodes).
2. **Bound Consistency:** `worst_case <= projected_final <= best_case` and `accumulated_points <= final_grade`.
3. **Solver Soundness:** Whenever `grade_needed_for_target(T)` returns `Feasible(x)`, evaluating the AST with pending = `x` yields `>= T`, and evaluating at `x - scale.step` yields `< T` (when `x > scale.min`).
4. **Weight Partition:** `evaluated_pct + pending_pct == 100` whenever at least one non-annulled evaluation exists.
5. **Determinism:** Evaluating the same `(CourseSchema, EvalInputs)` twice produces bit-identical `Decimal` and `EvaluationTrace` outputs.
6. **Zero Panic Guarantee:** Arbitrary malformed formulas, zero denominators, out-of-range grades, and adversarial PDF byte streams return structured `Err(...)` values—never panics.
