#![forbid(unsafe_code)]

use gradecore_engine::{GradeScale, RoundingMode, RoundingPolicy};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Embedded official Universidad de Lima profile (RGE 2026, R.R. N.° 166/2026, effective 2026-04-06).
pub const ULIMA_PROFILE_JSON: &str = include_str!("../../../resources/universities/pe-ulima.json");

#[derive(Debug, Error)]
pub enum ProfileError {
    #[error("failed to parse university profile JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("invalid university profile: {0:?}")]
    ValidationFailed(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Verified,
    Partial,
    Unverified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstitutionInfo {
    pub name: String,
    pub short_name: String,
    pub country_code: String,
    pub locale: String,
    pub website: String,
    pub academic_authority: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfficialSource {
    pub id: String,
    pub title: String,
    pub authority: String,
    pub resolution_or_law: Option<String>,
    pub effective_date: Option<String>,
    pub url: String,
    pub access_level: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradingScaleProfile {
    #[serde(with = "rust_decimal::serde::str")]
    pub min: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub max: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub passing_grade: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub step: Decimal,
    pub verification_status: VerificationStatus,
    pub source_article: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundingProfile {
    pub mode: String,
    pub course_final_decimals: u32,
    pub intermediate_decimals: Option<u32>,
    pub gpa_decimals: u32,
    pub final_verification_status: VerificationStatus,
    pub intermediate_verification_status: VerificationStatus,
    pub gpa_verification_status: VerificationStatus,
    pub source_article: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreditSystemProfile {
    pub theory_hours_per_credit: u32,
    pub practice_hours_per_credit: u32,
    pub lecture_hour_minutes: u32,
    pub regular_min_credits: u32,
    pub regular_max_credits: u32,
    pub regular_overload_max_credits: u32,
    pub summer_max_credits: u32,
    pub third_attempt_regular_max_credits: u32,
    pub third_attempt_summer_max_credits: u32,
    pub verification_status: VerificationStatus,
    pub source_article: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcademicStandingProfile {
    pub max_failed_attempts_career: u32,
    pub max_failed_attempts_common_course: u32,
    pub max_regular_terms_to_complete: u32,
    pub attendance_limit_levels_1_to_5_pct: u32,
    pub attendance_limit_level_6_plus_pct: u32,
    pub ordinary_course_withdrawal_allowed: bool,
    #[serde(with = "rust_decimal::serde::str")]
    pub no_evaluations_grade: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    pub plagiarism_evaluation_grade: Decimal,
    pub repeat_course_gpa_policy: String,
    pub verification_status: VerificationStatus,
    pub source_article: String,
}

/// Versioned declarative university profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniversityProfile {
    pub schema_version: String,
    pub profile_version: String,
    pub id: String,
    pub institution: InstitutionInfo,
    pub effective_from: String,
    pub verified_at: Option<String>,
    pub official_sources: Vec<OfficialSource>,
    pub grading_scale: GradingScaleProfile,
    pub rounding_policy: RoundingProfile,
    pub credit_system: CreditSystemProfile,
    pub academic_standing: AcademicStandingProfile,
}

impl UniversityProfile {
    /// Converts this profile's grading scale into a `gradecore_engine::GradeScale`.
    pub fn to_grade_scale(&self) -> GradeScale {
        GradeScale {
            min: self.grading_scale.min,
            max: self.grading_scale.max,
            passing_grade: self.grading_scale.passing_grade,
            allow_extra_credit: false,
            step: self.grading_scale.step,
        }
    }

    /// Converts this profile's course-final rounding rule into a `gradecore_engine::RoundingPolicy`.
    pub fn to_final_rounding(&self) -> RoundingPolicy {
        let mode = match self.rounding_policy.mode.as_str() {
            "half_even" => RoundingMode::HalfEven,
            "floor" => RoundingMode::Floor,
            "ceil" | "ceiling" => RoundingMode::Ceiling,
            "truncate" => RoundingMode::Truncate,
            _ => RoundingMode::HalfUp,
        };
        RoundingPolicy {
            mode,
            scale: self.rounding_policy.course_final_decimals,
        }
    }
}

/// Parses and validates a university profile from a JSON string.
pub fn load_profile_from_str(json: &str) -> Result<UniversityProfile, ProfileError> {
    let profile: UniversityProfile = serde_json::from_str(json)?;
    let issues = validate_profile(&profile);
    if !issues.is_empty() {
        return Err(ProfileError::ValidationFailed(issues));
    }
    Ok(profile)
}

/// Validates structural and numeric invariants of a `UniversityProfile`.
pub fn validate_profile(profile: &UniversityProfile) -> Vec<String> {
    let mut errors = Vec::new();
    if profile.id.trim().is_empty() {
        errors.push("profile id must not be empty".to_owned());
    }
    if profile.institution.name.trim().is_empty() {
        errors.push("institution name must not be empty".to_owned());
    }
    if profile.grading_scale.min >= profile.grading_scale.max {
        errors.push("grading_scale.min must be < grading_scale.max".to_owned());
    }
    if profile.grading_scale.passing_grade < profile.grading_scale.min
        || profile.grading_scale.passing_grade > profile.grading_scale.max
    {
        errors.push("grading_scale.passing_grade must be within [min, max]".to_owned());
    }
    if profile.grading_scale.step <= Decimal::ZERO {
        errors.push("grading_scale.step must be > 0".to_owned());
    }
    errors
}

/// Returns the built-in Universidad de Lima profile (RGE 2026).
pub fn ulima_profile() -> UniversityProfile {
    load_profile_from_str(ULIMA_PROFILE_JSON).expect("embedded pe-ulima.json must be valid")
}

/// Returns all built-in university profiles bundled with GradeCore.
pub fn builtin_profiles() -> Vec<UniversityProfile> {
    vec![ulima_profile()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn ulima_rge_2026_profile_loads_and_matches_art_45() {
        let p = ulima_profile();
        assert_eq!(p.id, "pe-ulima");
        assert_eq!(p.effective_from, "2026-04-06");
        assert_eq!(p.grading_scale.min, Decimal::ZERO);
        assert_eq!(p.grading_scale.max, Decimal::from(20));
        assert_eq!(p.grading_scale.passing_grade, Decimal::from(11));
        assert_eq!(p.grading_scale.verification_status, VerificationStatus::Verified);
        assert_eq!(
            p.rounding_policy.intermediate_verification_status,
            VerificationStatus::Unverified
        );
        assert_eq!(
            p.academic_standing.attendance_limit_levels_1_to_5_pct,
            25
        );
        assert_eq!(
            p.academic_standing.attendance_limit_level_6_plus_pct,
            35
        );
        assert!(!p.academic_standing.ordinary_course_withdrawal_allowed);

        let rounding = p.to_final_rounding();
        assert_eq!(
            rounding.apply(Decimal::from_str("10.49").expect("dec")),
            Decimal::from(10)
        );
        assert_eq!(
            rounding.apply(Decimal::from_str("10.50").expect("dec")),
            Decimal::from(11)
        );
    }
}
