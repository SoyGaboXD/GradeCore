#![forbid(unsafe_code)]

pub mod citation;
pub mod decimal;
pub mod error;
pub mod ids;
pub mod status;

pub use citation::{ConfidenceLevel, NormalizedRect, SourceCitation, SourceKind};
pub use decimal::DecimalStr;
pub use error::{AppError, ErrorCode};
pub use ids::{
    CareerId, CourseId, EnrollmentId, EvalId, EvaluationId, NodeId, RuleId, ScenarioId,
    StudyPlanId, SyllabusId, TermId, UniversityId,
};
pub use status::{GradeStatus, StatusKind};
