# GradeCore — Open-Source Project Research & Comparative Analysis

> **Status:** Phase 0 Audit (Executed by Agent 1 — Core Engine Architect)  
> **Policy:** Only repositories with verified, Apache-2.0-compatible permissive licenses may be considered for code reuse. Unlicensed or copyleft (GPL/AGPL) code is strictly excluded.

---

## 1. Comparative Matrix — Candidate Repositories

| Repository | Exists? | License | Activity / Maintenance | Stack & Architecture | Android / Windows Compat | Reusable Components | Adaptation Cost | Verdict |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| [`H3rmt/grades`](https://github.com/H3rmt/grades) | **No (404)** | N/A | Unavailable (author `H3rmt` has other Rust/C Linux repos, no public `grades` repo) | N/A | N/A | None | N/A | **Unavailable** (cannot audit or base on it) |
| [`nstr-dev/grade-calculator`](https://github.com/nstr-dev/grade-calculator) | **Yes** | `Apache-2.0` | Active (created Jan 2024; ~18–20 stars, ~4–5 forks) | TypeScript, Next.js, Tailwind, shadcn/ui, Drizzle ORM, Docker | Web/Cloud only (not native offline Rust) | UX/domain inspiration only (grade scales, passing-grade indicators, i18n) | Very High (full language & architecture rewrite) | **Reference only** (UX inspiration; do not fork) |
| [`jacksonrakena/gradekeeper`](https://github.com/jacksonrakena/gradekeeper) (+ `gradekeeper-server`) | **Yes** | **None (All Rights Reserved)** | Low–Moderate (~12 stars; exact last commit date not directly indexed) | React/Vite SPA + Rust 2021/Axum/PostgreSQL SaaS API (JWT + Google OAuth) | Web/Server only (requires PostgreSQL) | **None (Legal Blocker)** | Prohibitive + legally blocked | **Reject** (no OSI license file + server-coupled) |
| [`bayardlouis470/rust-grade-calculator`](https://github.com/bayardlouis470/rust-grade-calculator) | **Yes** | `MIT` | Static/minimal (~0 stars, ~6 commits) | Small Rust library reading CSV files | Pure Rust (compiles cross-platform) | None (rudimentary linear CSV math, <100 LOC) | Higher than greenfield | **Reject** (too minimal; no Decimal, AST, or simulator) |

## 2. Additional Rust Formula & Academic Projects Audited

| Project | Crates.io / Repo | License | Activity | Key Strengths | Key Limitations for GradeCore | Verdict |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **`exmex`** | `bertiqwerty/exmex` | `MIT OR Apache-2.0` | Active (`v0.21.0`, May 2026; ~50 stars) | Generic over numeric types; clean math parser | General algebraic evaluator; no `GradeStatus`, `DropLowest`, `Substitute`, per-stage rounding, or explainability trace | **Reference only** (custom domain AST is simpler and safer) |
| **`XLFormula-Engine`** | `jiradaherbst/XLFormula-Engine` | `MIT OR Apache-2.0` | Low velocity (~39 stars) | Spreadsheet formula AST | Uses `f32` internally (unacceptable precision loss at `10.499999` vs `10.50`) | **Reject** |
| **`mathexpr`** | `wiremine/mathexpr` | `MIT` | Published | `no_std`, `#![forbid(unsafe_code)]` bytecode math | Floating-point only; no academic domain operations | **Reject** |
| **`evalexpr`** | `ISibboI/evalexpr` | **`AGPL-3.0-only`** | Active (`v13.1.0`) | Feature-rich expression evaluator | **Relicensed from MIT to AGPL-3.0-only at v12.0.0**; `f64`/`i64`-only | **Strictly Rejected (License)** |

## 3. Verification Boundaries (What Could Not Be Directly Verified)

- Exact transitive dependency trees (`package-lock.json` / `Cargo.lock`) and CVE counts of `nstr-dev/grade-calculator`, `jacksonrakena/gradekeeper`, and `bayardlouis470/rust-grade-calculator` were not audited via local clones because none of these repositories qualified as a reusable codebase.
- `H3rmt/grades` returned 404 on GitHub; if the repository was renamed or made private, an updated URL would be required for any future review.

## 4. Build vs. Reuse Recommendation

### Build from Scratch (Core Domain)
- **`gradecore-engine`:** Custom declarative safe AST (`FormulaNode`), minimal formula DSL parser, `rust_decimal` evaluator with `EvaluationTrace`, and deterministic multi-pending simulator. No existing OSS Rust library covers exact decimal academic semantics, non-linear rules (`DropExtremes`, `Substitute`, `MinScoreGate`), and step-by-step explainability under a permissive license.
- **`gradecore-syllabus`:** Deterministic Peruvian/LatAm syllabus extractor, table grid reconstructor, provenance citation tracker, and conflict detector.
- **`gradecore-academic` & `gradecore-storage`:** Versioned university profile schema/loader and sync-ready SQLite persistence layer.
- **`src/` (UI):** Mobile-first Material Design 3 React + TypeScript interface and custom SVG charts.

### Reuse via Permissive OSS Crates & Packages (Infrastructure)
- **Framework & Persistence:** `tauri` 2 (MIT/Apache-2.0), `rusqlite` (MIT) + `rusqlite_migration` (Apache-2.0).
- **Math, Parsing & Safety:** `rust_decimal` (MIT), `serde` / `serde_json` (MIT/Apache-2.0), `thiserror` (MIT/Apache-2.0), `pdf_oxide` (MIT/Apache-2.0), `sha2` (MIT/Apache-2.0), `uuid` (MIT/Apache-2.0), `proptest` (MIT/Apache-2.0).
- **Frontend Primitives:** `react` (MIT), `tailwindcss` (MIT), `zustand` (MIT), `wouter` (Unlicense), `lucide-react` (ISC), `@material/material-color-utilities` (Apache-2.0).
