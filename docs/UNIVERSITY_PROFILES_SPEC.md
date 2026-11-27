# GradeCore — University Profiles Specification

> **Crate:** `crates/gradecore-academic`  
> **Profile Directory:** `resources/universities/`  
> **Owner:** Agent 3 — Academic Data  
> **Initial Institution:** Universidad de Lima (Peru)

---

## 1. Architectural Principles

1. **Zero Engine Changes for New Universities:** `gradecore-engine` executes purely against declarative JSON profiles (`UniversityProfile`) and per-course `CourseEvaluationPolicy` trees. Adding a new institution never requires modifying Rust mathematical code.
2. **Course-Level Autonomy:** Never assume all courses in a university share the same evaluation formula. `UniversityProfile` supplies institutional constants (scale, credit system, GPA aggregation, repeat-course rules) and optional defaults; every course owns its own evaluation tree (published in Week 1 per RGE Art. 44) and may override course-level defaults.
3. **Immutable Historical Pinning:** Academic terms pin `(profile_id, profile_version)` at creation time so future regulatory changes never retroactively alter past GPAs.
4. **Epistemic Auditability:** Every profile rule carries `verification_status` (`verified | partial | unverified`) and `source_refs[]` linking to `official_sources[]`. Rules not explicitly specified in official sources remain `unverified`.

## 2. Universidad de Lima (ULima) Official Regulatory Audit

- **Official Source Verified:** *Reglamento General de Estudios (RGE)* — Universidad de Lima, April 2026.
  - **Approval:** Acuerdo de Consejo Directivo de `18-03-2026`, **R.R. N.° 166/2026 de 18-03-2026**.
  - **Effective Date:** **6 de abril de 2026** (Disposición Final Segunda).
  - **Official Public URL:** `https://www.ulima.edu.pe/sites/default/files/section_web/files/reglamento_general_de_estudios_cd_18_marzo_2026_vigente_06-abril-2026.pdf`

| Rule Domain | Status | Verified Official Rule | Official Article / Source | Unverified / Course-Specific Details |
| :--- | :--- | :--- | :--- | :--- |
| **RGE Identity & Effective Date** | `verified` | *Reglamento General de Estudios*, R.R. N.° 166/2026 (2026-03-18), effective **2026-04-06** | RGE 2026, Disposición Final Segunda (p. 17) | None |
| **Grading Scale (Vigesimal)** | `verified` | Unique grading system for all courses: **00 to 20 points** | **RGE 2026, Art. 45** (p. 8) | Exact administrative non-numeric codes (e.g., `NSP`) not enumerated in RGE (`unverified`) |
| **Minimum Passing Grade** | `verified` | Minimum passing grade is **11 points** | **RGE 2026, Art. 45** (p. 8) | None |
| **Rounding Rule (Final Grade)** | `verified` | Every fraction **>= 0.5** rounds up to the next integer (`HalfUp` to 0 decimals: `10.49 -> 10` failed, `10.50 -> 11` passed) | **RGE 2026, Art. 45** (p. 8) | Whether **intermediate/partial sub-averages** are rounded or kept with decimals is not explicitly stated in Art. 45 (`unverified`; configurable per course) |
| **Evaluation System & Course Autonomy** | `verified` | Continuous evaluation system; final result is the **weighted average of evaluations**. Professor must present, explain, and publish evaluation structure in Week 1 | **RGE 2026, Art. 42 & Art. 44** (p. 8) | Specific weights/components vary per course syllabus |
| **No Evaluations Taken / Plagiarism** | `verified` | Taking no evaluations fails the course with **00** (Art. 50). Plagiarism in an evaluation is graded **00** without prejudice to disciplinary proceedings (Art. 51) | **RGE 2026, Art. 50 & Art. 51** (p. 9) | None |
| **Attendance Limits (*Inasistencias*)** | `verified` | Exceeding max absences results in **00** on all evaluations applied from that date onward. Pregrado: **25%** (levels 1–5), **35%** (level 6 to end). Posgrado: **35%**. Attendance is not an evaluation criterion | **RGE 2026, Art. 41** (pp. 7–8) | None |
| **Credits & Credit Loads** | `verified` | 1 credit = **16 theory hours** or **32 practice hours** (50 min lecture hour, Art. 10). Regular student >= **12 credits** (Art. 3). Max **23** regular (up to **27** exceptional), **11** summer (Art. 18). With 3rd-attempt mandatory course pending: max **15** regular / **8** summer (Art. 24) | **RGE 2026, Art. 3, 10, 18, 24** & Ley 30220 Art. 39 | None |
| **Course Withdrawal (*Retiro*)** | `verified` | **No ordinary course withdrawal exists** (Art. 26). Exceptionally, medical/psychopedagogical total or partial withdrawal up to Week 12 (Art. 27–28), in which neither grade nor attempt counts (Art. 29) | **RGE 2026, Art. 26–29** (pp. 5–6) | None |
| **Repeated Courses & Enrollment Cancellation** | `verified` | **Art. 31:** Failing a mandatory career course for the **3rd time** cancels enrollment **in that career** (may change career per Art. 33b). **Art. 30:** Enrollment **in the University** is cancelled upon: (a) 3rd fail in a mandatory course common to all careers, (b) 3rd fail in a mandatory career course after prior career cancellation, or (c) not completing study plan within **20 regular terms** | **RGE 2026, Art. 30 & Art. 31** (p. 6) | **PPA impact of repeated courses** (whether a retaken passing grade replaces the prior failed attempt in PPA or keeps all attempts) is NOT specified in RGE (`unverified`) |
| **Weighted Averages (PPS & PPA)** | `partial` | ULima uses credit-weighted averages (e.g., Art. 15 uses weighted average of last 3 regular periods for enrollment priority; DUSAR tracks PPS & PPA) | **RGE 2026, Art. 15** & `ulima.edu.pe` DUSAR | Exact PPS/PPA decimal precision (2 vs 3 decimals, round vs truncate) and repeated-course PPA formula remain `unverified` |
| **Substitutory / Makeup Exams** | `unverified` | Not regulated in RGE 2026 | None in RGE 2026 | Remains `unverified` / course-specific per syllabus |

## 3. Versioned JSON Profile Schema (`schemas/university-profile.schema.json`)

Every profile file (`resources/universities/<country>-<slug>.json`, e.g., `pe-ulima.json`) validates against JSON Schema Draft 2020-12 (`additionalProperties: false`) and contains:
- **Versioning & Provenance:** `schema_version`, `profile_version`, `id` (`pe-ulima`), `institution`, `effective_from` (`2026-04-06`), `verified_at`, `official_sources[]` (including `R.R. N.° 166/2026`).
- **`grading_scale`:** `0`–`20`, `passing_grade: "11"` (`verified`, Art. 45).
- **`rounding_policy`:** `mode: "half_up"`, `course_final_decimals: 0` (`verified`, Art. 45); `intermediate_decimals` & `gpa_decimals` marked `unverified` until confirmed by an official DUSAR directive.
- **`gpa_policy`:** Credit-weighted; `repeat_course_policy` marked `unverified` pending official DUSAR confirmation.
- **`credit_system` & `academic_standing_rules`:** Art. 3, 10, 18, 24, 30, 31, 41 (`verified`).
- **`course_defaults`:** `withdrawal_allowed: false` (Art. 26), `attendance_max_absence_pct` by level (25% / 35%, Art. 41).

## 4. Community Contribution Workflow

Community contributors can add or update university profiles via GitHub Pull Requests:
1. Add `resources/universities/<country>-<slug>.json` + mandatory golden test fixtures `tests/fixtures/profiles/<country>-<slug>.fixtures.json`.
2. Automated CI runs a 3-stage gate: JSON Schema Draft 2020-12 validation, semantic & provenance linter (blocking non-official mirror domains for `verified` rules), and golden fixture execution in `gradecore-engine`.
