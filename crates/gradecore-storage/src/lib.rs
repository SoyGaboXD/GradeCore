#![forbid(unsafe_code)]

use chrono::Utc;
use gradecore_academic::ulima_profile;
use gradecore_common::decimal::opt_decimal_str;
use gradecore_common::{EvalId, GradeStatus, NodeId};
use gradecore_engine::{
    validate_schema, CourseSchema, EvalInputs, EvaluationDef, FormulaNode, GradeScale,
    RoundingMode, RoundingPolicy, RoundingScope, ValidatedSchema, WeightedItem,
};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use thiserror::Error;
use uuid::Uuid;

const MIGRATION_V1: &str = include_str!("../migrations/V001__initial_schema.sql");
const CURRENT_SCHEMA_VERSION: i32 = 1;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid decimal value in database: {0}")]
    InvalidDecimal(String),
    #[error("record not found: {0}")]
    NotFound(String),
    #[error("schema validation error: {0}")]
    InvalidDomain(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniversityRecord {
    pub id: String,
    pub profile_id: Option<String>,
    pub name: String,
    pub short_name: Option<String>,
    pub country_code: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub scale_min: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub scale_max: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub passing_grade: Decimal,
    pub rounding_mode: String,
    pub rounding_decimals: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CareerRecord {
    pub id: String,
    pub university_id: String,
    pub name: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermRecord {
    pub id: String,
    pub career_id: String,
    pub code: String,
    pub name: String,
    pub status: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationInput {
    pub code: String,
    pub label: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub weight_pct: Decimal,
    pub provenance_page: Option<u32>,
    pub provenance_snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationWithGrade {
    pub id: String,
    pub course_id: String,
    pub code: String,
    pub label: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub weight_pct: Decimal,
    pub display_order: i32,
    pub provenance_page: Option<u32>,
    pub provenance_snippet: Option<String>,
    pub grade_status: String,
    #[serde(default, with = "opt_decimal_str")]
    pub score: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseRecord {
    pub id: String,
    pub academic_term_id: String,
    pub code: String,
    pub name: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub credits: Decimal,
    pub attempt_number: u32,
    pub status: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub scale_min: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub scale_max: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub passing_grade: Decimal,
    pub rounding_mode: String,
    pub rounding_decimals: u32,
    pub formula_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseWithEvaluations {
    pub course: CourseRecord,
    pub evaluations: Vec<EvaluationWithGrade>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyllabusRecord {
    pub id: String,
    pub course_id: String,
    pub original_filename: String,
    pub storage_rel_path: String,
    pub sha256_hex: String,
    pub file_size_bytes: u64,
    pub page_count: Option<u32>,
}

/// Offline-first SQLite storage engine managing `gradecore.db` and external syllabus PDFs.
#[derive(Debug)]
pub struct StorageEngine {
    conn: Connection,
    app_data_dir: Option<PathBuf>,
    device_id: String,
}

fn now_utc() -> String {
    Utc::now().to_rfc3339()
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

fn parse_dec(s: &str) -> Result<Decimal, StorageError> {
    Decimal::from_str(s).map_err(|_| StorageError::InvalidDecimal(s.to_owned()))
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

impl StorageEngine {
    /// Opens or creates `<app_data_dir>/db/gradecore.db`, applies pragmas & migrations,
    /// and ensures app-private directories exist.
    pub fn open(app_data_dir: PathBuf) -> Result<Self, StorageError> {
        let db_dir = app_data_dir.join("db");
        fs::create_dir_all(&db_dir)?;
        fs::create_dir_all(app_data_dir.join("syllabi"))?;
        fs::create_dir_all(app_data_dir.join("backups"))?;

        let db_path = db_dir.join("gradecore.db");
        let mut conn = Connection::open(db_path)?;
        Self::configure_and_migrate(&mut conn)?;
        let device_id = Self::ensure_device_id(&conn)?;
        Ok(Self {
            conn,
            app_data_dir: Some(app_data_dir),
            device_id,
        })
    }

    /// Opens an in-memory SQLite database (for deterministic unit & integration tests).
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let mut conn = Connection::open_in_memory()?;
        Self::configure_and_migrate(&mut conn)?;
        let device_id = Self::ensure_device_id(&conn)?;
        Ok(Self {
            conn,
            app_data_dir: None,
            device_id,
        })
    }

    fn configure_and_migrate(conn: &mut Connection) -> Result<(), StorageError> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -16000;
             PRAGMA trusted_schema = OFF;",
        )?;

        let user_version: i32 = conn.query_row("PRAGMA user_version;", [], |row| row.get(0))?;
        if user_version < CURRENT_SCHEMA_VERSION {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch(MIGRATION_V1)?;
            tx.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)?;
            tx.commit()?;
        }
        Ok(())
    }

    fn ensure_device_id(conn: &Connection) -> Result<String, StorageError> {
        let existing: Option<String> = conn
            .query_row(
                "SELECT value FROM app_metadata WHERE key = 'device_id'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            return Ok(id);
        }
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO app_metadata (key, value, updated_at) VALUES ('device_id', ?1, ?2)",
            params![id, now_utc()],
        )?;
        Ok(id)
    }

    /// Ensures the default Universidad de Lima (RGE 2026) university, career, and active term
    /// exist if the database is empty so first-time users can immediately start.
    pub fn seed_default_ulima_if_empty(&mut self) -> Result<TermRecord, StorageError> {
        let terms = self.list_all_terms()?;
        if let Some(current) = terms.iter().find(|t| t.is_current) {
            return Ok(current.clone());
        }
        if let Some(first) = terms.into_iter().next() {
            return Ok(first);
        }

        let profile = ulima_profile();
        let uni = self.create_university(
            Some(profile.id.clone()),
            profile.institution.name.clone(),
            Some(profile.institution.short_name.clone()),
            profile.institution.country_code.clone(),
            profile.grading_scale.min,
            profile.grading_scale.max,
            profile.grading_scale.passing_grade,
            profile.rounding_policy.mode.clone(),
            profile.rounding_policy.course_final_decimals,
        )?;
        let career = self.create_career(&uni.id, "Pregrado General".to_owned())?;
        self.create_term(
            &career.id,
            "2026-1".to_owned(),
            "Ciclo 2026-1".to_owned(),
            true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_university(
        &mut self,
        profile_id: Option<String>,
        name: String,
        short_name: Option<String>,
        country_code: String,
        scale_min: Decimal,
        scale_max: Decimal,
        passing_grade: Decimal,
        rounding_mode: String,
        rounding_decimals: u32,
    ) -> Result<UniversityRecord, StorageError> {
        let id = new_id();
        let now = now_utc();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO universities (
                id, profile_id, name, short_name, country_code, scale_min, scale_max,
                passing_grade, rounding_mode, rounding_decimals, created_at, updated_at, origin_device_id
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                id,
                profile_id,
                name,
                short_name,
                country_code,
                scale_min.to_string(),
                scale_max.to_string(),
                passing_grade.to_string(),
                rounding_mode,
                i64::from(rounding_decimals),
                now,
                now,
                self.device_id
            ],
        )?;
        tx.commit()?;
        Ok(UniversityRecord {
            id,
            profile_id,
            name,
            short_name,
            country_code,
            scale_min,
            scale_max,
            passing_grade,
            rounding_mode,
            rounding_decimals,
        })
    }

    pub fn list_universities(&self) -> Result<Vec<UniversityRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, profile_id, name, short_name, country_code, scale_min, scale_max,
                    passing_grade, rounding_mode, rounding_decimals
             FROM universities WHERE deleted_at IS NULL ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, i64>(9)?,
            ))
        })?;
        let mut out = Vec::new();
        for r in rows {
            let (id, profile_id, name, short_name, country_code, smin, smax, pass, rmode, rdec) =
                r?;
            out.push(UniversityRecord {
                id,
                profile_id,
                name,
                short_name,
                country_code,
                scale_min: parse_dec(&smin)?,
                scale_max: parse_dec(&smax)?,
                passing_grade: parse_dec(&pass)?,
                rounding_mode: rmode,
                rounding_decimals: u32::try_from(rdec).unwrap_or(0),
            });
        }
        Ok(out)
    }

    pub fn create_career(
        &mut self,
        university_id: &str,
        name: String,
    ) -> Result<CareerRecord, StorageError> {
        let id = new_id();
        let now = now_utc();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO careers (id, university_id, name, is_active, created_at, updated_at, origin_device_id)
             VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6)",
            params![id, university_id, name, now, now, self.device_id],
        )?;
        tx.commit()?;
        Ok(CareerRecord {
            id,
            university_id: university_id.to_owned(),
            name,
            is_active: true,
        })
    }

    pub fn list_careers(&self, university_id: &str) -> Result<Vec<CareerRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, university_id, name, is_active FROM careers
             WHERE university_id = ?1 AND deleted_at IS NULL ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([university_id], |row| {
            Ok(CareerRecord {
                id: row.get(0)?,
                university_id: row.get(1)?,
                name: row.get(2)?,
                is_active: row.get::<_, i64>(3)? == 1,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn create_term(
        &mut self,
        career_id: &str,
        code: String,
        name: String,
        set_current: bool,
    ) -> Result<TermRecord, StorageError> {
        let id = new_id();
        let now = now_utc();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if set_current {
            tx.execute(
                "UPDATE academic_terms SET is_current = 0, updated_at = ?1 WHERE deleted_at IS NULL",
                params![now],
            )?;
        }
        tx.execute(
            "INSERT INTO academic_terms (id, career_id, code, name, status, is_current, created_at, updated_at, origin_device_id)
             VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?6, ?7, ?8)",
            params![
                id,
                career_id,
                code,
                name,
                i64::from(set_current),
                now,
                now,
                self.device_id
            ],
        )?;
        tx.commit()?;
        Ok(TermRecord {
            id,
            career_id: career_id.to_owned(),
            code,
            name,
            status: "active".to_owned(),
            is_current: set_current,
        })
    }

    pub fn list_all_terms(&self) -> Result<Vec<TermRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, career_id, code, name, status, is_current
             FROM academic_terms WHERE deleted_at IS NULL ORDER BY is_current DESC, created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(TermRecord {
                id: row.get(0)?,
                career_id: row.get(1)?,
                code: row.get(2)?,
                name: row.get(3)?,
                status: row.get(4)?,
                is_current: row.get::<_, i64>(5)? == 1,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn set_active_term(&mut self, term_id: &str) -> Result<(), StorageError> {
        let now = now_utc();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE academic_terms SET is_current = 0, updated_at = ?1 WHERE deleted_at IS NULL",
            params![now],
        )?;
        let updated = tx.execute(
            "UPDATE academic_terms SET is_current = 1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![now, term_id],
        )?;
        if updated == 0 {
            return Err(StorageError::NotFound(format!("term {term_id}")));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn create_course_with_evaluations(
        &mut self,
        academic_term_id: &str,
        code: String,
        name: String,
        credits: Decimal,
        formula_text: Option<String>,
        evaluations: Vec<EvaluationInput>,
    ) -> Result<CourseWithEvaluations, StorageError> {
        if evaluations.is_empty() {
            return Err(StorageError::InvalidDomain(
                "course must have at least one evaluation".to_owned(),
            ));
        }

        // Inherit scale/rounding from term's university
        let (scale_min, scale_max, passing_grade, rounding_mode, rounding_decimals): (
            String,
            String,
            String,
            String,
            i64,
        ) = self.conn.query_row(
            "SELECT u.scale_min, u.scale_max, u.passing_grade, u.rounding_mode, u.rounding_decimals
             FROM academic_terms t
             JOIN careers c ON c.id = t.career_id
             JOIN universities u ON u.id = c.university_id
             WHERE t.id = ?1 AND t.deleted_at IS NULL",
            [academic_term_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )?;

        let course_id = new_id();
        let now = now_utc();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO courses (
                id, academic_term_id, code, name, credits, attempt_number, status,
                scale_min, scale_max, passing_grade, rounding_mode, rounding_decimals,
                formula_text, created_at, updated_at, origin_device_id
             ) VALUES (?1, ?2, ?3, ?4, ?5, 1, 'in_progress', ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                course_id,
                academic_term_id,
                code,
                name,
                credits.to_string(),
                scale_min,
                scale_max,
                passing_grade,
                rounding_mode,
                rounding_decimals,
                formula_text,
                now,
                now,
                self.device_id
            ],
        )?;

        for (idx, ev) in evaluations.into_iter().enumerate() {
            let eval_id = new_id();
            let grade_id = new_id();
            tx.execute(
                "INSERT INTO evaluations (
                    id, course_id, code, label, weight_pct, display_order,
                    provenance_page, provenance_snippet, created_at, updated_at, origin_device_id
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    eval_id,
                    course_id,
                    ev.code,
                    ev.label,
                    ev.weight_pct.to_string(),
                    i32::try_from(idx).unwrap_or(0),
                    ev.provenance_page.map(i64::from),
                    ev.provenance_snippet,
                    now,
                    now,
                    self.device_id
                ],
            )?;
            tx.execute(
                "INSERT INTO grades (id, evaluation_id, status, score, created_at, updated_at, origin_device_id)
                 VALUES (?1, ?2, 'pending', NULL, ?3, ?4, ?5)",
                params![grade_id, eval_id, now, now, self.device_id],
            )?;
        }

        tx.commit()?;
        self.get_course_with_evaluations(&course_id)
    }

    pub fn list_courses_for_term(
        &self,
        academic_term_id: &str,
    ) -> Result<Vec<CourseWithEvaluations>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id FROM courses WHERE academic_term_id = ?1 AND deleted_at IS NULL ORDER BY created_at ASC",
        )?;
        let ids: Vec<String> = stmt
            .query_map([academic_term_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.push(self.get_course_with_evaluations(&id)?);
        }
        Ok(out)
    }

    pub fn get_course_with_evaluations(
        &self,
        course_id: &str,
    ) -> Result<CourseWithEvaluations, StorageError> {
        let course = self
            .conn
            .query_row(
                "SELECT id, academic_term_id, code, name, credits, attempt_number, status,
                        scale_min, scale_max, passing_grade, rounding_mode, rounding_decimals, formula_text
                 FROM courses WHERE id = ?1 AND deleted_at IS NULL",
                [course_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, String>(7)?,
                        row.get::<_, String>(8)?,
                        row.get::<_, String>(9)?,
                        row.get::<_, String>(10)?,
                        row.get::<_, i64>(11)?,
                        row.get::<_, Option<String>>(12)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| StorageError::NotFound(format!("course {course_id}")))?;

        let course_rec = CourseRecord {
            id: course.0,
            academic_term_id: course.1,
            code: course.2,
            name: course.3,
            credits: parse_dec(&course.4)?,
            attempt_number: u32::try_from(course.5).unwrap_or(1),
            status: course.6,
            scale_min: parse_dec(&course.7)?,
            scale_max: parse_dec(&course.8)?,
            passing_grade: parse_dec(&course.9)?,
            rounding_mode: course.10,
            rounding_decimals: u32::try_from(course.11).unwrap_or(0),
            formula_text: course.12,
        };

        let mut stmt = self.conn.prepare(
            "SELECT e.id, e.course_id, e.code, e.label, e.weight_pct, e.display_order,
                    e.provenance_page, e.provenance_snippet,
                    COALESCE(g.status, 'pending'), g.score
             FROM evaluations e
             LEFT JOIN grades g ON g.evaluation_id = e.id AND g.deleted_at IS NULL
             WHERE e.course_id = ?1 AND e.deleted_at IS NULL
             ORDER BY e.display_order ASC",
        )?;
        let rows = stmt.query_map([course_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, i32>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, Option<String>>(9)?,
            ))
        })?;

        let mut evaluations = Vec::new();
        for r in rows {
            let (id, cid, code, label, wpct, order, ppage, psnip, gstat, gscore) = r?;
            evaluations.push(EvaluationWithGrade {
                id,
                course_id: cid,
                code,
                label,
                weight_pct: parse_dec(&wpct)?,
                display_order: order,
                provenance_page: ppage.and_then(|v| u32::try_from(v).ok()),
                provenance_snippet: psnip,
                grade_status: gstat,
                score: gscore.as_deref().map(parse_dec).transpose()?,
            });
        }

        Ok(CourseWithEvaluations {
            course: course_rec,
            evaluations,
        })
    }

    pub fn set_evaluation_grade(
        &mut self,
        evaluation_id: &str,
        status: &str,
        score: Option<Decimal>,
    ) -> Result<(), StorageError> {
        let now = now_utc();
        let score_str = match status {
            "zero" => Some("0".to_owned()),
            "recorded" | "hypothetical" => score.map(|d| d.to_string()),
            _ => None,
        };
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let updated = tx.execute(
            "UPDATE grades SET status = ?1, score = ?2, recorded_at = ?3, updated_at = ?3
             WHERE evaluation_id = ?4 AND deleted_at IS NULL",
            params![status, score_str, now, evaluation_id],
        )?;
        if updated == 0 {
            tx.execute(
                "INSERT INTO grades (id, evaluation_id, status, score, recorded_at, created_at, updated_at, origin_device_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?5, ?6)",
                params![new_id(), evaluation_id, status, score_str, now, self.device_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn replace_course_evaluations(
        &mut self,
        course_id: &str,
        evaluations: Vec<EvaluationInput>,
    ) -> Result<CourseWithEvaluations, StorageError> {
        if evaluations.is_empty() {
            return Err(StorageError::InvalidDomain(
                "evaluations list must not be empty".to_owned(),
            ));
        }
        let now = now_utc();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE evaluations SET deleted_at = ?1, updated_at = ?1 WHERE course_id = ?2 AND deleted_at IS NULL",
            params![now, course_id],
        )?;
        for (idx, ev) in evaluations.into_iter().enumerate() {
            let eval_id = new_id();
            let grade_id = new_id();
            tx.execute(
                "INSERT INTO evaluations (
                    id, course_id, code, label, weight_pct, display_order,
                    provenance_page, provenance_snippet, created_at, updated_at, origin_device_id
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    eval_id,
                    course_id,
                    ev.code,
                    ev.label,
                    ev.weight_pct.to_string(),
                    i32::try_from(idx).unwrap_or(0),
                    ev.provenance_page.map(i64::from),
                    ev.provenance_snippet,
                    now,
                    now,
                    self.device_id
                ],
            )?;
            tx.execute(
                "INSERT INTO grades (id, evaluation_id, status, score, created_at, updated_at, origin_device_id)
                 VALUES (?1, ?2, 'pending', NULL, ?3, ?4, ?5)",
                params![grade_id, eval_id, now, now, self.device_id],
            )?;
        }
        tx.commit()?;
        self.get_course_with_evaluations(course_id)
    }

    pub fn delete_course(&mut self, course_id: &str) -> Result<(), StorageError> {
        let now = now_utc();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE courses SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now, course_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Stores a syllabus PDF as an external content-addressed file (`syllabi/<sha[0..2]>/<sha>.pdf`)
    /// and saves its SHA-256 metadata reference in SQLite.
    pub fn store_syllabus_pdf(
        &mut self,
        course_id: &str,
        original_filename: String,
        bytes: &[u8],
        page_count: Option<u32>,
    ) -> Result<SyllabusRecord, StorageError> {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let sha_hex = hex_encode(&hasher.finalize());
        let rel_path = format!("syllabi/{}/{sha_hex}.pdf", &sha_hex[..2]);

        if let Some(root) = &self.app_data_dir {
            let full_path = root.join(&rel_path);
            if let Some(parent) = full_path.parent() {
                fs::create_dir_all(parent)?;
            }
            if !full_path.exists() {
                fs::write(&full_path, bytes)?;
            }
        }

        let id = new_id();
        let now = now_utc();
        let size = i64::try_from(bytes.len()).unwrap_or(0);
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO syllabi (
                id, course_id, original_filename, storage_rel_path, sha256_hex,
                file_size_bytes, page_count, created_at, updated_at, origin_device_id
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                course_id,
                original_filename,
                rel_path,
                sha_hex,
                size,
                page_count.map(i64::from),
                now,
                now,
                self.device_id
            ],
        )?;
        tx.commit()?;

        Ok(SyllabusRecord {
            id,
            course_id: course_id.to_owned(),
            original_filename,
            storage_rel_path: rel_path,
            sha256_hex: sha_hex,
            file_size_bytes: bytes.len() as u64,
            page_count,
        })
    }

    /// Builds a validated `gradecore_engine::ValidatedSchema` and `EvalInputs` directly from a persisted course.
    pub fn build_engine_inputs(
        data: &CourseWithEvaluations,
    ) -> Result<(ValidatedSchema, EvalInputs), StorageError> {
        let rounding_mode = match data.course.rounding_mode.as_str() {
            "half_even" => RoundingMode::HalfEven,
            "floor" => RoundingMode::Floor,
            "ceil" | "ceiling" => RoundingMode::Ceiling,
            "truncate" => RoundingMode::Truncate,
            _ => RoundingMode::HalfUp,
        };

        let mut eval_defs = Vec::with_capacity(data.evaluations.len());
        let mut items = Vec::with_capacity(data.evaluations.len());
        let mut inputs = EvalInputs::new();
        let hundred = Decimal::from(100);

        for (idx, ev) in data.evaluations.iter().enumerate() {
            let eval_id = EvalId::from(ev.code.as_str());
            eval_defs.push(EvaluationDef::required(eval_id.clone(), ev.label.clone()));
            items.push(WeightedItem {
                weight: ev.weight_pct / hundred,
                node: FormulaNode::EvalRef {
                    id: NodeId::new(format!("ev_{idx}")),
                    eval_id: eval_id.clone(),
                },
            });
            let status = match ev.grade_status.as_str() {
                "recorded" => ev.score.map_or(GradeStatus::Pending, GradeStatus::Recorded),
                "hypothetical" => ev
                    .score
                    .map_or(GradeStatus::Pending, GradeStatus::Hypothetical),
                "zero" => GradeStatus::Zero,
                "annulled" => GradeStatus::Annulled,
                _ => GradeStatus::Pending,
            };
            inputs.set(eval_id, status);
        }

        let schema = CourseSchema {
            scale: GradeScale {
                min: data.course.scale_min,
                max: data.course.scale_max,
                passing_grade: data.course.passing_grade,
                allow_extra_credit: false,
                step: Decimal::new(1, 2),
            },
            final_rounding: Some(RoundingPolicy {
                mode: rounding_mode,
                scale: data.course.rounding_decimals,
            }),
            rounding_scope: RoundingScope::FinalOnly,
            evaluations: eval_defs,
            root: FormulaNode::WeightedAverage {
                id: NodeId::new("root"),
                label: "Promedio Final".to_owned(),
                items,
                normalize_weights: true,
                expected_weight_sum: None,
                rounding: None,
            },
        };

        let validated = validate_schema(schema)
            .map_err(|errs| StorageError::InvalidDomain(format!("{errs:?}")))?;
        Ok((validated, inputs))
    }

    /// Runs `PRAGMA quick_check(1)` to verify database integrity.
    pub fn quick_check(&self) -> Result<bool, StorageError> {
        let res: String = self
            .conn
            .query_row("PRAGMA quick_check(1);", [], |row| row.get(0))?;
        Ok(res.eq_ignore_ascii_case("ok"))
    }

    /// Exports all active academic data as a portable JSON string.
    pub fn export_json(&self) -> Result<String, StorageError> {
        let universities = self.list_universities()?;
        let terms = self.list_all_terms()?;
        let mut courses = Vec::new();
        for t in &terms {
            courses.extend(self.list_courses_for_term(&t.id)?);
        }
        let payload = serde_json::json!({
            "format": "gradecore-export-v1",
            "exported_at": now_utc(),
            "universities": universities,
            "terms": terms,
            "courses": courses,
        });
        Ok(serde_json::to_string_pretty(&payload)?)
    }

    /// Securely wipes all user academic data, checkpoints WAL, vacuums SQLite, and removes stored PDFs.
    pub fn secure_wipe_all(&mut self) -> Result<(), StorageError> {
        self.conn.execute_batch("PRAGMA secure_delete = ON;")?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(
            "DELETE FROM simulation_scenarios;
             DELETE FROM syllabi;
             DELETE FROM grades;
             DELETE FROM evaluations;
             DELETE FROM courses;
             DELETE FROM academic_terms;
             DELETE FROM careers;
             DELETE FROM universities;",
        )?;
        tx.commit()?;
        self.conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;

        if let Some(root) = &self.app_data_dir {
            let syllabi_dir = root.join("syllabi");
            if syllabi_dir.exists() {
                let _ = fs::remove_dir_all(&syllabi_dir);
                let _ = fs::create_dir_all(&syllabi_dir);
            }
        }
        Ok(())
    }

    /// Returns the path to the app data directory, if backed by disk.
    pub fn app_data_dir(&self) -> Option<&Path> {
        self.app_data_dir.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gradecore_engine::{simulate, FeasibilityStatus, SimulationQuery};

    #[test]
    fn persistence_roundtrip_and_engine_integration() {
        let tmp = std::env::temp_dir().join(format!("gradecore_test_{}", Uuid::new_v4()));
        let course_id;
        {
            let mut db = StorageEngine::open(tmp.clone()).expect("open db");
            assert!(db.quick_check().expect("quick check"));
            let term = db.seed_default_ulima_if_empty().expect("seed");
            let course = db
                .create_course_with_evaluations(
                    &term.id,
                    "MAT101".to_owned(),
                    "Cálculo I".to_owned(),
                    Decimal::from(4),
                    Some("PF = 0.25*EC1 + 0.25*EC2 + 0.25*EP + 0.25*EF".to_owned()),
                    vec![
                        EvaluationInput {
                            code: "EC1".to_owned(),
                            label: "EC1".to_owned(),
                            weight_pct: Decimal::from(25),
                            provenance_page: Some(3),
                            provenance_snippet: Some("EC1 25%".to_owned()),
                        },
                        EvaluationInput {
                            code: "EC2".to_owned(),
                            label: "EC2".to_owned(),
                            weight_pct: Decimal::from(25),
                            provenance_page: None,
                            provenance_snippet: None,
                        },
                        EvaluationInput {
                            code: "EP".to_owned(),
                            label: "EP".to_owned(),
                            weight_pct: Decimal::from(25),
                            provenance_page: None,
                            provenance_snippet: None,
                        },
                        EvaluationInput {
                            code: "EF".to_owned(),
                            label: "EF".to_owned(),
                            weight_pct: Decimal::from(25),
                            provenance_page: None,
                            provenance_snippet: None,
                        },
                    ],
                )
                .expect("create course");

            course_id = course.course.id.clone();
            db.set_evaluation_grade(
                &course.evaluations[0].id,
                "recorded",
                Some(Decimal::from(12)),
            )
            .expect("grade 1");
            db.set_evaluation_grade(
                &course.evaluations[1].id,
                "recorded",
                Some(Decimal::from(12)),
            )
            .expect("grade 2");
            db.set_evaluation_grade(
                &course.evaluations[2].id,
                "recorded",
                Some(Decimal::from(12)),
            )
            .expect("grade 3");
        }

        // Re-open database (simulates closing and reopening the app)
        let db2 = StorageEngine::open(tmp.clone()).expect("reopen db");
        let loaded = db2.get_course_with_evaluations(&course_id).expect("reload");
        assert_eq!(loaded.course.name, "Cálculo I");
        assert_eq!(loaded.evaluations[0].score, Some(Decimal::from(12)));
        assert_eq!(loaded.evaluations[3].grade_status, "pending");

        let (validated, inputs) = StorageEngine::build_engine_inputs(&loaded).expect("engine");
        let sim = simulate(&validated, &inputs, &SimulationQuery::default()).expect("sim");
        match sim.min_grade_to_pass {
            FeasibilityStatus::Feasible { solution } => {
                assert_eq!(
                    solution.required_score,
                    Decimal::from_str("6.00").expect("dec")
                );
            }
            other => panic!("expected Feasible(6.00), got {other:?}"),
        }

        let _ = fs::remove_dir_all(tmp);
    }
}
