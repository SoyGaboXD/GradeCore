use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Exact base-10 decimal wrapper that always serializes and deserializes as a JSON string.
///
/// This prevents IEEE-754 floating-point precision loss across Tauri IPC and JSON storage.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct DecimalStr(#[serde(with = "rust_decimal::serde::str")] pub Decimal);

impl DecimalStr {
    /// Creates a `DecimalStr` from a `Decimal`.
    pub const fn new(value: Decimal) -> Self {
        Self(value)
    }

    /// Returns the underlying `Decimal`.
    pub const fn value(self) -> Decimal {
        self.0
    }
}

impl From<Decimal> for DecimalStr {
    fn from(value: Decimal) -> Self {
        Self(value)
    }
}

impl From<DecimalStr> for Decimal {
    fn from(value: DecimalStr) -> Self {
        value.0
    }
}

impl FromStr for DecimalStr {
    type Err = rust_decimal::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Decimal::from_str(s).map(Self)
    }
}

impl fmt::Display for DecimalStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Serde helper module for `Option<Decimal>` serialized strictly as `Option<String>`.
pub mod opt_decimal_str {
    use rust_decimal::Decimal;
    use serde::{Deserialize, Deserializer, Serializer};
    use std::str::FromStr;

    pub fn serialize<S>(value: &Option<Decimal>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match value {
            Some(d) => serializer.serialize_some(&d.to_string()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<Decimal>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let opt = Option::<String>::deserialize(deserializer)?;
        opt.map(|s| Decimal::from_str(&s).map_err(serde::de::Error::custom))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_decimal_strictly_as_json_string() {
        let d = DecimalStr::from_str("10.50").expect("valid decimal");
        let json = serde_json::to_string(&d).expect("serialize");
        assert_eq!(json, "\"10.50\"");
        let back: DecimalStr = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, d);
    }
}
