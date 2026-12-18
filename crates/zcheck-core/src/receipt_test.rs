//! Compatibility tests for schema-1 evidence receipts.

use super::{RunStatus, TaskStatus, TerminationReason};

sprock::spec! {
    "stable status and termination values are lowercase";
    expect:
        value.ok().as_deref() == Some(expected);
    where:
        value || expected;
        passed: serde_json::to_string(&RunStatus::Passed) || r#""passed""#;
        failed: serde_json::to_string(&RunStatus::Failed) || r#""failed""#;
        cancelled: serde_json::to_string(&RunStatus::Cancelled) || r#""cancelled""#;
        blocked: serde_json::to_string(&TaskStatus::Blocked) || r#""blocked""#;
        timeout: serde_json::to_string(&TerminationReason::Timeout) || r#""timeout""#;
        interrupted: serde_json::to_string(&TerminationReason::Interrupted) || r#""interrupted""#;
}
