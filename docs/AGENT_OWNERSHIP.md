# GradeCore — Multi-Agent Ownership & Orchestration Matrix

> **Phase 0 Execution Verification:** All 6 specialized agents were genuinely invoked as parallel Antigravity subagents during Phase 0 to conduct domain research and architectural specification. Their reports were synthesized and reconciled by the Main Orchestrator.

---

## 1. Roles, Branches & File Ownership

| Role | Future Branch | Owned Paths | Core Responsibilities |
| :--- | :--- | :--- | :--- |
| **Main Orchestrator** (Principal Architect) | `main`, `develop`, `planning/architecture` | `Cargo.toml`, `docs/ARCHITECTURE.md`, `docs/CONTRACTS.md`, `docs/PROJECT_PLAN.md`, `docs/ROADMAP.md`, `docs/SECURITY.md`, `docs/OPEN_SOURCE_COMPLIANCE.md`, `crates/gradecore-common/`, root governance files | Architecture, cross-crate contracts, license & security sign-off, PR integration, conflict resolution |
| **Agent 1 — Core Engine** | `agent/core-engine` | `crates/gradecore-engine/`, `docs/GRADING_ENGINE_SPEC.md`, `docs/OSS_RESEARCH.md` | Pure Rust math, `FormulaNode` AST, formula DSL parser, validator, `Decimal` evaluator, `EvaluationTrace`, simulator, `proptest` invariants |
| **Agent 2 — Syllabus Engine** | `agent/syllabus-engine` | `crates/gradecore-syllabus/`, `tests/fixtures/syllabi/`, `docs/SYLLABUS_PARSER_SPEC.md` | `PdfExtractor` trait (`pdf_oxide`), plain-text/manual parsers, table grid reconstruction, provenance `SourceCitation`, Stage 4 conflict detector, Stage 0 guardrails |
| **Agent 3 — Academic Data** | `agent/academic-data` | `crates/gradecore-academic/`, `resources/universities/`, `resources/schemas/`, `tests/fixtures/profiles/`, `docs/UNIVERSITY_PROFILES_SPEC.md` | University JSON profile schema, ULima official rule verification, standing/GPA policies, community profile validator |
| **Agent 4 — Storage** | `agent/storage` | `crates/gradecore-storage/`, `docs/DATABASE_SCHEMA.md` | `rusqlite` schema, `rusqlite_migration`, transactions, external content-addressed PDF store, backup/restore, JSON export/import, secure wipe |
| **Agent 5 — Frontend** | `agent/frontend` | `src/`, `resources/locales/`, `docs/UI_UX_SPEC.md` | React 19 + TS UI, Tailwind v4 MD3 tokens, 12 screens, custom SVG charts, Zustand stores, Wouter routing, Spanish i18n, accessibility, Vitest/Playwright |
| **Agent 6 — Platform** | `agent/platform` | `src-tauri/`, `.github/workflows/`, `scripts/`, `docs/ANDROID_PLATFORM_SPEC.md`, `docs/WINDOWS_PLATFORM_SPEC.md`, `docs/PERFORMANCE_TARGETS.md`, `docs/CI_CD_STRATEGY.md` | Tauri 2 host, IPC command glue, Android ARM64 & Windows x64 adapters, SAF, 16 KB alignment, capabilities/CSP, APK/AAB/NSIS packaging, CI/CD |

## 2. Dependency & Handoff Rules

1. **Contract-First Changes:** Any modification to `crates/gradecore-common` or Tauri IPC DTOs (`docs/CONTRACTS.md`) requires Main Orchestrator approval before downstream agents consume it.
2. **Strict Crate Isolation:** Agents may only edit files inside their owned directories unless explicitly coordinated through a joint PR.
3. **No Direct Cross-Boundary Shortcuts:**
   - Agent 5 (Frontend) never writes raw SQL or performs authoritative grading math; it invokes typed Tauri commands exposed by Agent 6.
   - Agent 2 (Syllabus) never writes to SQLite directly; it returns `SyllabusDraft` for review before Agent 4 persists `ConfirmedSyllabus`.
   - Agent 1 (Core Engine) never imports `tauri`, `rusqlite`, or OS APIs.
