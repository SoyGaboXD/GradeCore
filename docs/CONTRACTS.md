# GradeCore — Cross-Crate & IPC Contracts

> **Owner:** Main Orchestrator  
> **Shared Crate:** `crates/gradecore-common`  
> **Serialization Rule:** All `rust_decimal::Decimal` values MUST serialize as JSON **strings** (`"14.75"`) across IPC and storage to prevent IEEE-754 precision loss in JavaScript (`number`).

---

## 1. End-to-End Syllabus Import & Simulation Flow

```mermaid
sequenceDiagram
    actor Student
    participant UI as React Frontend (src/)
    participant IPC as Tauri 2 Commands (src-tauri/)
    participant Syl as gradecore-syllabus
    participant Eng as gradecore-engine
    participant DB as gradecore-storage

    Student->>UI: Select PDF syllabus (Android SAF / File Dialog)
    UI->>IPC: invoke("syllabus_parse_pdf", { uri_or_path })
    IPC->>Syl: parse_pdf(stream, SecurityLimits) [worker thread]
    Syl->>Eng: validate_formula_ast(ast)
    Syl-->>IPC: SyllabusDraft (fields, SourceCitations, Conflicts)
    IPC-->>UI: SyllabusDraft JSON
    UI-->>Student: Screen 8 — Review, resolve conflicts & confirm
    Student->>UI: Confirm & Save Course
    UI->>IPC: invoke("course_commit_syllabus", { confirmed_draft })
    IPC->>DB: BEGIN IMMEDIATE -> save PDF (SHA-256), rule, evaluations
    DB-->>IPC: EnrollmentId
    IPC-->>UI: Saved CourseDetailDTO
    Student->>UI: Move Simulator slider (ephemeral)
    UI->>IPC: invoke("engine_simulate_course", { enrollment_id, overrides })
    IPC->>Eng: simulate(schema, merged_grades, target)
    Eng-->>IPC: SimulationReport + EvaluationTrace
    IPC-->>UI: SimulationReport JSON (zero DB writes)
```

## 2. Shared Domain Types (`gradecore-common`)

- **IDs:** Strongly-typed UUIDv7 wrappers (`UniversityId`, `CareerId`, `StudyPlanId`, `TermId`, `CourseId`, `EnrollmentId`, `EvaluationId`, `RuleId`, `SyllabusId`, `ScenarioId`).
- **`DecimalStr`:** Wrapper enforcing `rust_decimal::serde::str` serialization.
- **`SourceCitation`:** `{ source_kind, page_number, bounding_box, char_range, verbatim_snippet, extractor_rule_id, confidence }`.
- **`GradeStatus`:** Tagged enum (`Recorded(Decimal)`, `Pending`, `Hypothetical(Decimal)`, `Zero`, `Annulled`, `Substituted { original, replaced_by }`).
- **`AppError` (IPC Error Envelope):** Structured `{ code: ErrorCode, message_key: String, details: Option<serde_json::Value> }` so the frontend renders localized Spanish error messages without exposing raw stack traces or internal file paths.

## 3. Core Rust Trait Boundaries

- **`gradecore-engine`:**
  - `validate_schema(schema: &CourseSchema) -> Result<ValidatedSchema, Vec<ValidationError>>`
  - `evaluate(schema: &ValidatedSchema, inputs: &EvalInputs, with_trace: bool) -> Result<EvalResult, EvalError>`
  - `simulate(schema: &ValidatedSchema, inputs: &EvalInputs, query: &SimulationQuery) -> Result<SimulationReport, EvalError>`
- **`gradecore-syllabus`:**
  - `trait PdfExtractor { fn extract(&self, reader: &mut dyn ReadSeek, limits: &SecurityLimits, cancel: &AtomicBool) -> Result<RawDocument, SyllabusError>; }`
  - `parse_syllabus(input: SyllabusInput, limits: &SecurityLimits, cancel: &AtomicBool) -> Result<SyllabusDraft, SyllabusError>`
- **`gradecore-academic`:**
  - `load_profile(json: &str) -> Result<UniversityProfile, ProfileError>`
  - `validate_profile(profile: &UniversityProfile) -> Vec<ProfileDiagnostic>`
  - `compute_term_and_cumulative_gpa(policy: &GpaPolicy, enrollments: &[EnrollmentSummary]) -> Result<GpaReport, AcademicError>`
- **`gradecore-storage`:**
  - Transactional repository methods (`UniversityRepo`, `TermRepo`, `EnrollmentRepo`, `GradeRepo`, `SyllabusRepo`, `SimulationRepo`, `BackupRepo`) taking `&mut Connection` or `StorageEngine`.

## 4. Tauri 2 IPC Command Surface (`src-tauri/src/commands/`)

| Namespace | Commands | Notes |
| :--- | :--- | :--- |
| `academic_*` | `list_universities`, `save_university`, `list_careers`, `save_career`, `list_terms`, `set_active_term`, `list_profiles` | Validated against `gradecore-academic` |
| `course_*` | `list_courses`, `get_course_detail`, `save_course`, `commit_syllabus`, `record_grade`, `delete_course` | Single `BEGIN IMMEDIATE` transaction per write |
| `engine_*` | `simulate_course`, `solve_target_grade`, `compute_term_stats`, `get_evaluation_trace` | Pure read + compute; never mutates real grades |
| `syllabus_*` | `parse_pdf`, `parse_plain_text`, `parse_manual_formula`, `cancel_parse` | Runs on cancellable worker thread with 10s timeout |
| `storage_*` | `export_archive`, `import_archive`, `export_json`, `import_json`, `secure_wipe_all` | Requires explicit user confirmation for destructive ops |
| `platform_*` | `get_dynamic_palette`, `get_platform_info` | Android Material You & OS capability detection |
