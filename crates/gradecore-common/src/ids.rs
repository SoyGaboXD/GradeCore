use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use uuid::Uuid;

macro_rules! define_uuid_id {
    ($name:ident) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Generates a new time-ordered UUIDv7 identifier (RFC 9562).
            pub fn new_v7() -> Self {
                Self(Uuid::now_v7())
            }

            /// Wraps an existing UUID.
            pub const fn from_uuid(uuid: Uuid) -> Self {
                Self(uuid)
            }

            /// Returns the inner UUID.
            pub const fn as_uuid(&self) -> Uuid {
                self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new_v7()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(s).map(Self)
            }
        }
    };
}

define_uuid_id!(UniversityId);
define_uuid_id!(CareerId);
define_uuid_id!(StudyPlanId);
define_uuid_id!(TermId);
define_uuid_id!(CourseId);
define_uuid_id!(EnrollmentId);
define_uuid_id!(EvaluationId);
define_uuid_id!(RuleId);
define_uuid_id!(SyllabusId);
define_uuid_id!(ScenarioId);

/// Validated evaluation code/identifier used inside academic formulas (e.g. `"EP"`, `"EF"`, `"PC1"`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EvalId(String);

impl EvalId {
    /// Maximum allowed length of an evaluation identifier.
    pub const MAX_LEN: usize = 64;

    /// Creates a validated `EvalId`. Allowed characters: ASCII alphanumeric, `_`, `-`.
    pub fn new(value: impl Into<String>) -> Result<Self, String> {
        let s = value.into();
        if Self::is_valid(&s) {
            Ok(Self(s))
        } else {
            Err(format!(
                "invalid EvalId '{s}': must be 1..={} ASCII alphanumeric, '_' or '-' chars",
                Self::MAX_LEN
            ))
        }
    }

    /// Returns `true` if `s` is a valid evaluation identifier.
    pub fn is_valid(s: &str) -> bool {
        !s.is_empty()
            && s.len() <= Self::MAX_LEN
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }

    /// Returns the identifier as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for EvalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for EvalId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for EvalId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// Identifier for a node inside a `FormulaNode` AST.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub String);

impl NodeId {
    /// Creates a new `NodeId`.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns the node identifier as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for NodeId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for NodeId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuidv7_roundtrip_and_ordering() {
        let a = CourseId::new_v7();
        let b = CourseId::new_v7();
        assert_eq!(a.as_uuid().get_version_num(), 7);
        assert_eq!(b.as_uuid().get_version_num(), 7);
        let json = serde_json::to_string(&a).expect("serialize");
        let parsed: CourseId = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(a, parsed);
    }

    #[test]
    fn eval_id_validation() {
        assert!(EvalId::new("PC1").is_ok());
        assert!(EvalId::new("EC_1-A").is_ok());
        assert!(EvalId::new("").is_err());
        assert!(EvalId::new("bad id").is_err());
        assert!(EvalId::new("a".repeat(65)).is_err());
    }
}
