//! Port of compute/pipeline/goaltypes.py (PIPE-003).
//!
//! Goal-type registry (lucidota-sched/1). Maps goal type ids to their traits
//! (currently: subdivision permission). Developer-populated; the scheduler
//! reads it, never infers types from goal text.
//!
//! Structural rules (faithful to the Python original):
//! - Seeded type "generic" (subdivisible=false): the default unit is atomic.
//! - Duplicate registration of the same type_id is rejected.
//! - Unknown type lookup is a plain error ("register it first"), never a guess.

use std::collections::BTreeMap;

/// A registered goal type. Immutable once created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalType {
    pub type_id: String,
    pub subdivisible: bool,
    pub description: String,
}

/// Registration/lookup failures. Display strings match the Python originals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalTypeError(pub String);

impl std::fmt::Display for GoalTypeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for GoalTypeError {}

/// Developer-populated registry of goal types.
pub struct GoalTypeRegistry {
    types: BTreeMap<String, GoalType>,
}

impl GoalTypeRegistry {
    /// New registry, seeded with "generic" (atomic, never subdivided).
    pub fn new() -> Self {
        let mut r = GoalTypeRegistry {
            types: BTreeMap::new(),
        };
        // Seeding cannot fail: fixed valid inputs.
        r.register_type("generic", false, "default goal type; atomic unit, never subdivided")
            .expect("seed generic");
        r
    }

    /// Register a new goal type. Duplicate type_id is rejected.
    pub fn register_type(
        &mut self,
        type_id: &str,
        subdivisible: bool,
        description: &str,
    ) -> Result<GoalType, GoalTypeError> {
        if type_id.is_empty() {
            return Err(GoalTypeError("type_id must be a non-empty string".into()));
        }
        if self.types.contains_key(type_id) {
            return Err(GoalTypeError(format!(
                "goal type '{}' already registered",
                type_id
            )));
        }
        let gt = GoalType {
            type_id: type_id.to_string(),
            subdivisible,
            description: description.to_string(),
        };
        self.types.insert(type_id.to_string(), gt.clone());
        Ok(gt)
    }

    /// JSON-value entry point used by the CLI (mirrors Python's runtime
    /// isinstance checks so invalid JSON types raise the same errors).
    pub fn register_value(
        &mut self,
        type_id: &serde_json::Value,
        subdivisible: &serde_json::Value,
        description: &serde_json::Value,
    ) -> Result<GoalType, GoalTypeError> {
        let tid = match type_id {
            serde_json::Value::String(s) if !s.is_empty() => s.as_str(),
            _ => return Err(GoalTypeError("type_id must be a non-empty string".into())),
        };
        let sub = match subdivisible {
            serde_json::Value::Bool(b) => *b,
            _ => return Err(GoalTypeError("subdivisible must be a bool".into())),
        };
        let desc = match description {
            serde_json::Value::String(s) => s.as_str(),
            _ => return Err(GoalTypeError("description must be a string".into())),
        };
        self.register_type(tid, sub, desc)
    }

    /// Look up a registered type. Unknown type -> plain error, never a guess.
    pub fn get(&self, type_id: &str) -> Result<&GoalType, GoalTypeError> {
        self.types.get(type_id).ok_or_else(|| {
            GoalTypeError(format!(
                "unknown goal type '{}': register it first",
                type_id
            ))
        })
    }

    /// All registered types, sorted by type_id (deterministic order).
    pub fn types(&self) -> Vec<&GoalType> {
        self.types.values().collect()
    }
}

impl Default for GoalTypeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_generic_is_atomic() {
        let r = GoalTypeRegistry::new();
        let g = r.get("generic").unwrap();
        assert!(!g.subdivisible);
        assert_eq!(r.types().len(), 1);
    }

    #[test]
    fn register_and_get() {
        let mut r = GoalTypeRegistry::new();
        let gt = r.register_type("kit", true, "full-context developer").unwrap();
        assert_eq!(gt.type_id, "kit");
        assert!(gt.subdivisible);
        assert_eq!(r.get("kit").unwrap(), &gt);
    }

    #[test]
    fn duplicate_rejected() {
        let mut r = GoalTypeRegistry::new();
        r.register_type("kit", true, "x").unwrap();
        let e = r.register_type("kit", false, "y").unwrap_err();
        assert_eq!(e.to_string(), "goal type 'kit' already registered");
    }

    #[test]
    fn unknown_lookup_is_plain_error() {
        let r = GoalTypeRegistry::new();
        let e = r.get("nope").unwrap_err();
        assert_eq!(e.to_string(), "unknown goal type 'nope': register it first");
    }

    #[test]
    fn validation_errors() {
        let mut r = GoalTypeRegistry::new();
        assert_eq!(
            r.register_value(&json_null(), &serde_json::json!(true), &serde_json::json!("d"))
                .unwrap_err()
                .to_string(),
            "type_id must be a non-empty string"
        );
        assert_eq!(
            r.register_value(&serde_json::json!(""), &serde_json::json!(true), &serde_json::json!("d"))
                .unwrap_err()
                .to_string(),
            "type_id must be a non-empty string"
        );
        assert_eq!(
            r.register_value(&serde_json::json!("t"), &serde_json::json!("yes"), &serde_json::json!("d"))
                .unwrap_err()
                .to_string(),
            "subdivisible must be a bool"
        );
        assert_eq!(
            r.register_value(&serde_json::json!("t"), &serde_json::json!(true), &serde_json::json!(7))
                .unwrap_err()
                .to_string(),
            "description must be a string"
        );
    }

    fn json_null() -> serde_json::Value {
        serde_json::Value::Null
    }

    #[test]
    fn types_sorted_by_type_id() {
        let mut r = GoalTypeRegistry::new();
        r.register_type("zebra", true, "z").unwrap();
        r.register_type("alpha", false, "a").unwrap();
        let ids: Vec<&str> = r.types().iter().map(|g| g.type_id.as_str()).collect();
        assert_eq!(ids, vec!["alpha", "generic", "zebra"]);
    }
}
