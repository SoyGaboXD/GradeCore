-- GradeCore V001 Initial Relational Schema (SQLite STRICT + WAL + Foreign Keys)

CREATE TABLE app_metadata (
    key         TEXT PRIMARY KEY NOT NULL,
    value       TEXT NOT NULL,
    updated_at  TEXT NOT NULL
) STRICT;

CREATE TABLE universities (
    id                  TEXT PRIMARY KEY NOT NULL,
    profile_id          TEXT,
    name                TEXT NOT NULL CHECK (length(trim(name)) > 0),
    short_name          TEXT,
    country_code        TEXT NOT NULL DEFAULT 'PE',
    scale_min           TEXT NOT NULL DEFAULT '0',
    scale_max           TEXT NOT NULL DEFAULT '20',
    passing_grade       TEXT NOT NULL DEFAULT '11',
    rounding_mode       TEXT NOT NULL DEFAULT 'half_up',
    rounding_decimals   INTEGER NOT NULL DEFAULT 0,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    deleted_at          TEXT,
    sync_version        INTEGER NOT NULL DEFAULT 0,
    origin_device_id    TEXT NOT NULL
) STRICT;

CREATE TABLE careers (
    id                  TEXT PRIMARY KEY NOT NULL,
    university_id       TEXT NOT NULL REFERENCES universities(id) ON DELETE RESTRICT,
    name                TEXT NOT NULL CHECK (length(trim(name)) > 0),
    is_active           INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    deleted_at          TEXT,
    sync_version        INTEGER NOT NULL DEFAULT 0,
    origin_device_id    TEXT NOT NULL
) STRICT;

CREATE TABLE academic_terms (
    id                  TEXT PRIMARY KEY NOT NULL,
    career_id           TEXT NOT NULL REFERENCES careers(id) ON DELETE RESTRICT,
    code                TEXT NOT NULL CHECK (length(trim(code)) > 0),
    name                TEXT NOT NULL,
    status              TEXT NOT NULL DEFAULT 'active'
                        CHECK (status IN ('planned', 'active', 'completed', 'archived')),
    is_current          INTEGER NOT NULL DEFAULT 0 CHECK (is_current IN (0, 1)),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    deleted_at          TEXT,
    sync_version        INTEGER NOT NULL DEFAULT 0,
    origin_device_id    TEXT NOT NULL
) STRICT;

CREATE TABLE courses (
    id                  TEXT PRIMARY KEY NOT NULL,
    academic_term_id    TEXT NOT NULL REFERENCES academic_terms(id) ON DELETE CASCADE,
    code                TEXT NOT NULL DEFAULT '',
    name                TEXT NOT NULL CHECK (length(trim(name)) > 0),
    credits             TEXT NOT NULL DEFAULT '4',
    attempt_number      INTEGER NOT NULL DEFAULT 1 CHECK (attempt_number >= 1),
    status              TEXT NOT NULL DEFAULT 'in_progress'
                        CHECK (status IN ('planned', 'in_progress', 'passed', 'failed', 'pending', 'withdrawn')),
    scale_min           TEXT NOT NULL DEFAULT '0',
    scale_max           TEXT NOT NULL DEFAULT '20',
    passing_grade       TEXT NOT NULL DEFAULT '11',
    rounding_mode       TEXT NOT NULL DEFAULT 'half_up',
    rounding_decimals   INTEGER NOT NULL DEFAULT 0,
    formula_text        TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    deleted_at          TEXT,
    sync_version        INTEGER NOT NULL DEFAULT 0,
    origin_device_id    TEXT NOT NULL
) STRICT;

CREATE TABLE evaluations (
    id                  TEXT PRIMARY KEY NOT NULL,
    course_id           TEXT NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    code                TEXT NOT NULL CHECK (length(trim(code)) > 0),
    label               TEXT NOT NULL CHECK (length(trim(label)) > 0),
    weight_pct          TEXT NOT NULL,
    display_order       INTEGER NOT NULL DEFAULT 0,
    provenance_page     INTEGER,
    provenance_snippet  TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    deleted_at          TEXT,
    sync_version        INTEGER NOT NULL DEFAULT 0,
    origin_device_id    TEXT NOT NULL
) STRICT;

CREATE TABLE grades (
    id                  TEXT PRIMARY KEY NOT NULL,
    evaluation_id       TEXT NOT NULL REFERENCES evaluations(id) ON DELETE CASCADE,
    status              TEXT NOT NULL DEFAULT 'pending'
                        CHECK (status IN ('recorded', 'pending', 'hypothetical', 'zero', 'annulled', 'substituted')),
    score               TEXT,
    recorded_at         TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    deleted_at          TEXT,
    sync_version        INTEGER NOT NULL DEFAULT 0,
    origin_device_id    TEXT NOT NULL
) STRICT;

CREATE TABLE syllabi (
    id                  TEXT PRIMARY KEY NOT NULL,
    course_id           TEXT NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    original_filename   TEXT NOT NULL,
    storage_rel_path    TEXT NOT NULL,
    sha256_hex          TEXT NOT NULL CHECK (length(sha256_hex) = 64),
    file_size_bytes     INTEGER NOT NULL CHECK (file_size_bytes > 0),
    page_count          INTEGER,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    deleted_at          TEXT,
    sync_version        INTEGER NOT NULL DEFAULT 0,
    origin_device_id    TEXT NOT NULL
) STRICT;

CREATE TABLE simulation_scenarios (
    id                  TEXT PRIMARY KEY NOT NULL,
    course_id           TEXT NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    name                TEXT NOT NULL CHECK (length(trim(name)) > 0),
    target_grade        TEXT,
    overrides_json      TEXT NOT NULL CHECK (json_valid(overrides_json)),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    deleted_at          TEXT,
    sync_version        INTEGER NOT NULL DEFAULT 0,
    origin_device_id    TEXT NOT NULL
) STRICT;

CREATE INDEX idx_careers_university ON careers(university_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_terms_career ON academic_terms(career_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_courses_term ON courses(academic_term_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_evaluations_course ON evaluations(course_id, display_order) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX uq_grades_active_eval ON grades(evaluation_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_syllabi_course ON syllabi(course_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_scenarios_course ON simulation_scenarios(course_id) WHERE deleted_at IS NULL;
