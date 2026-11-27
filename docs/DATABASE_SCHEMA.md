# GradeCore — Database Schema & Storage Specification

> **Crate:** `crates/gradecore-storage`  
> **Owner:** Agent 4 — Storage  
> **Engine:** SQLite 3 via `rusqlite` (`0.43.x`, MIT, `features = ["bundled", "backup", "modern_sqlite"]`) + `rusqlite_migration` (`2.7.x`, Apache-2.0)

---

## 1. Storage Architecture Decisions

1. **Why `rusqlite` (bundled) over `sqlx` and `tauri-plugin-sql`:**
   - Identical SQLite version across Android ARM64 and Windows x64 via `libsqlite3-sys` + NDK `clang` (zero reliance on OEM Android `libsqlite.so`).
   - Stripped release binary impact ~0.5–1.5 MB vs ~2–4+ MB for `sqlx`/`tauri-plugin-sql`.
   - Native online backup API (`rusqlite::backup::Backup`), explicit `TransactionBehavior::Immediate` (`BEGIN IMMEDIATE`), and zero raw SQL exposed to TypeScript.
2. **Primary Keys — UUIDv7 (`TEXT`, RFC 9562):** Time-ordered 48-bit millisecond prefix preserves SQLite B-tree write locality on mobile flash while guaranteeing globally unique IDs for future offline-first sync.
3. **Exact Decimals as Canonical `TEXT`:** Zero IEEE-754 `REAL` arithmetic in SQLite. Grades, weights, and credits are stored as canonical decimal strings (`"14.75"`, `"0.33333333"`) mapped 1:1 to `rust_decimal::Decimal` in `gradecore-engine`.
4. **External Content-Addressed Syllabus PDFs:** Original PDFs are stored in app-private storage (`<app_local_data_dir>/syllabi/<sha256[0..2]>/<sha256>.pdf`), **never** as SQLite BLOBs. This avoids WAL write amplification, keeps `gradecore.db` under ~5 MB, enables automatic deduplication, and avoids Android `VACUUM` 2× free-space failures.
5. **Sync-Ready Metadata (Zero Server in Phase 1):** Every mutable table carries `created_at`, `updated_at`, `deleted_at` (soft-delete tombstone), `sync_version`, and `origin_device_id`.

## 2. Mandatory Connection Pragmas

Executed on every connection open (invoked inside `tauri::async_runtime::spawn_blocking` to prevent Android ANRs):

```sql
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;
PRAGMA temp_store = MEMORY;
PRAGMA cache_size = -16000;   -- Bounded 16 MB cache for mobile RAM
PRAGMA trusted_schema = OFF;  -- Defense-in-depth for imported DBs
```

## 3. Entity-Relationship Diagram

```mermaid
erDiagram
    UNIVERSITIES ||--o{ CAREERS : offers
    CAREERS ||--o{ STUDY_PLANS : defines
    CAREERS ||--o{ ACADEMIC_TERMS : schedules
    STUDY_PLANS ||--o{ COURSES : contains
    COURSES ||--o{ ENROLLMENTS : taken_in
    ACADEMIC_TERMS ||--o{ ENROLLMENTS : groups
    ACADEMIC_RULES ||--o{ ENROLLMENTS : governs
    ENROLLMENTS ||--o{ EVALUATIONS : structures
    EVALUATIONS ||--o{ EVALUATIONS : nests
    EVALUATIONS ||--o| GRADES : records
    COURSES ||--o{ SYLLABI : documented_by
    ENROLLMENTS ||--o{ SIMULATION_SCENARIOS : explores
    SIMULATION_SCENARIOS ||--o{ SIMULATION_OVERRIDES : sets
    EVALUATIONS ||--o{ SIMULATION_OVERRIDES : overrides
    ACADEMIC_TERMS ||--o{ ACADEMIC_TERM_SNAPSHOTS : archives
```

## 4. Core Relational Tables (`V001__initial_schema.sql`, `STRICT`)

All tables use SQLite `STRICT` mode, `CHECK` constraints, and partial indexes (`WHERE deleted_at IS NULL`):

| Table | Purpose | Key Columns & Constraints |
| :--- | :--- | :--- |
| `app_metadata` | Local device ID (`UUIDv4`), sync clock, format version | `key PK`, `value`, `updated_at` |
| `universities` | Institutions & default scale/passing thresholds | `id PK`, `name`, `country_code`, `scale_min/max`, `passing_grade`, `default_rule_id FK` |
| `careers` | Academic programs per university | `id PK`, `university_id FK`, `name`, `total_required_credits`, `is_active` |
| `study_plans` | Versioned curricula (e.g., `Plan 2023`) | `id PK`, `career_id FK`, `code`, `effective_year`, `total_credits` |
| `academic_rules` | Immutable versioned JSON AST rules (`FormulaNode`) | `id PK`, `rule_group_id`, `version`, `scope`, `ast_json CHECK(json_valid)`, `ast_sha256`, `rounding_mode`, `rounding_decimals`, `UNIQUE(rule_group_id, version)` |
| `academic_terms` | Cycles/semesters (`2026-I`) | `id PK`, `career_id FK`, `code`, `status (planned/active/completed/archived)`, `sort_order`, `gpa_rule_id FK` |
| `courses` | Course catalog entries | `id PK`, `study_plan_id FK`, `code`, `name`, `credits`, `cycle_number`, `is_elective` |
| `enrollments` | Student course instances (supports repeated attempts) | `id PK`, `course_id FK`, `academic_term_id FK`, `attempt_number >= 1`, `status (planned/in_progress/passed/failed/pending/withdrawn)`, frozen `credits/scale/passing` snapshots, `final_grade_cached`, `UNIQUE(course_id, academic_term_id, attempt_number) WHERE deleted_at IS NULL` |
| `syllabi` | External PDF metadata & integrity hashes | `id PK`, `enrollment_id FK`, `course_id FK`, `storage_rel_path`, `sha256_hex (len 64)`, `file_size_bytes`, `page_count`, `extraction_status` |
| `evaluations` | Hierarchical evaluation tree (`group` / `item`) | `id PK`, `enrollment_id FK`, `parent_evaluation_id FK`, `node_type`, `code`, `weight`, `is_optional`, `is_substitutory`, `provenance_syllabus_id FK`, `provenance_page`, `provenance_quote` |
| `grades` | Real grades strictly separated from simulations | `id PK`, `evaluation_id FK`, `status (recorded/pending/hypothetical/zero/annulled/substituted)`, `score`, `substituted_by_grade_id FK`, `UNIQUE(evaluation_id) WHERE deleted_at IS NULL` |
| `simulation_scenarios` | Isolated "what-if" scenarios (`enrollment`/`term`/`career`) | `id PK`, `scope_type`, target FKs, `name`, `target_grade`, `is_pinned` |
| `simulation_overrides` | Hypothetical grades per scenario | `id PK`, `scenario_id FK`, `evaluation_id FK`, `hypothetical_status`, `hypothetical_score`, `UNIQUE(scenario_id, evaluation_id) WHERE deleted_at IS NULL` |
| `academic_term_snapshots` | Immutable historical GPA & credit snapshots | `id PK`, `career_id FK`, `academic_term_id FK`, `term_gpa`, `cumulative_gpa`, `credits_attempted/earned/failed/withdrawn`, `rule_version_hash`, `snapshot_payload_json` |

## 5. Migrations, Backups, Recovery & Secure Deletion

- **Migrations (`rusqlite_migration`):** Atomic per-version upgrades tracked via `PRAGMA user_version`, validated in CI with `Migrations::validate()`. Before applying any migration, an automatic hot backup is saved to `<app_local_data_dir>/backups/pre_v<N>_<timestamp>.db` (retaining last 3).
- **Corruption Recovery:** `PRAGMA quick_check(1)` runs on app launch. If corruption is detected, run `PRAGMA integrity_check`, preserve the corrupted file untouched, and prompt restore from latest clean backup or JSON export.
- **Export / Import:**
  1. **Full Portable Archive (`.gradecore.zip`):** Hot-backed-up `gradecore.db` (via `rusqlite::backup::Backup`, never raw `fs::copy` on WAL), referenced `syllabi/` PDFs, and `manifest.json` with SHA-256 checksums.
  2. **Canonical JSON (`gradecore-export-v1.json`):** Human-readable lossless export with exact decimal strings.
- **Secure In-App Wipe:** `PRAGMA secure_delete = ON` -> `DELETE` rows in transaction -> `PRAGMA wal_checkpoint(TRUNCATE)` -> `VACUUM` (when free disk > 2.2× DB size) -> unlink all unreferenced external syllabus PDFs.
