//! Port of compute/pipeline/flags.py (PIPE-006).
//!
//! Pipeline feature flags. Env vars are read at CALL TIME, never cached, so
//! a kill takes effect on the next cycle. No provider calls; no IO beyond
//! the process environment.
//!
//! Contract (SPEC/11-migration.md section 3):
//!   PIPELINE_MODE=off      # default; burn.py ignores the pipeline entirely
//!   PIPELINE_MODE=shadow   # allocator plans; burn.py executes as today
//!   PIPELINE_MODE=enforced # burn.py runs run_pipeline_cycle()
//!   PIPELINE_KILL=1        # overrides any mode to off-semantics immediately

pub const OFF: &str = "off";
pub const SHADOW: &str = "shadow";
pub const ENFORCED: &str = "enforced";

const KILL_VALUES: &[&str] = &["1", "true", "yes"];

/// Current pipeline mode. Unknown values -> "off" (fail-closed).
pub fn mode(mode_raw: Option<&str>) -> &'static str {
    match mode_raw {
        Some(v) => match v.trim().to_lowercase().as_str() {
            "shadow" => SHADOW,
            "enforced" => ENFORCED,
            _ => OFF,
        },
        None => OFF,
    }
}

/// True when PIPELINE_KILL overrides any mode to off-semantics.
pub fn killed(kill_raw: Option<&str>) -> bool {
    match kill_raw {
        Some(v) => KILL_VALUES.contains(&v.trim().to_lowercase().as_str()),
        None => false,
    }
}

/// True only when the pipeline loop may run: enforced and not killed.
pub fn enabled(mode_raw: Option<&str>, kill_raw: Option<&str>) -> bool {
    mode(mode_raw) == ENFORCED && !killed(kill_raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_known_values() {
        assert_eq!(mode(Some("off")), "off");
        assert_eq!(mode(Some("shadow")), "shadow");
        assert_eq!(mode(Some("enforced")), "enforced");
    }

    #[test]
    fn mode_case_and_whitespace() {
        assert_eq!(mode(Some("  ENFORCED\t")), "enforced");
        assert_eq!(mode(Some("Shadow")), "shadow");
    }

    #[test]
    fn mode_unknown_or_missing_is_off() {
        assert_eq!(mode(Some("banana")), "off");
        assert_eq!(mode(Some("")), "off");
        assert_eq!(mode(None), "off");
    }

    #[test]
    fn kill_values() {
        for v in ["1", "true", "yes", "TRUE", " Yes "] {
            assert!(killed(Some(v)), "{}", v);
        }
        for v in ["0", "false", "no", "", "2"] {
            assert!(!killed(Some(v)), "{}", v);
        }
        assert!(!killed(None));
    }

    #[test]
    fn enabled_only_enforced_and_not_killed() {
        assert!(enabled(Some("enforced"), None));
        assert!(!enabled(Some("enforced"), Some("1")));
        assert!(!enabled(Some("shadow"), None));
        assert!(!enabled(Some("off"), None));
        assert!(!enabled(None, None));
    }
}
