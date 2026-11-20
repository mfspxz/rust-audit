//! flags-rs: pipeline feature flags (port of compute/pipeline/flags.py).
//!
//! Reads PIPELINE_MODE / PIPELINE_KILL from the process environment at call
//! time and prints the derived flag state as JSON:
//!   {"mode": "off"|"shadow"|"enforced", "killed": bool, "enabled": bool}

use rs_compute::flags;
use std::env;

fn main() {
    let mode_raw = env::var("PIPELINE_MODE").ok();
    let kill_raw = env::var("PIPELINE_KILL").ok();
    println!(
        "{{\"mode\":{:?},\"killed\":{},\"enabled\":{}}}",
        flags::mode(mode_raw.as_deref()),
        flags::killed(kill_raw.as_deref()),
        flags::enabled(mode_raw.as_deref(), kill_raw.as_deref())
    );
}
