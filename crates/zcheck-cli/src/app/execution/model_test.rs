//! Tests for stable run-status serialization.

use super::TaskStatus;

sprock::spec! {
    "serializes the complete stable status vocabulary";
    expect:
        [
            (TaskStatus::Passed, r#""passed""#),
            (TaskStatus::Failed, r#""failed""#),
            (TaskStatus::Blocked, r#""blocked""#),
            (TaskStatus::Skipped, r#""skipped""#),
            (TaskStatus::Cancelled, r#""cancelled""#),
        ]
        .into_iter()
        .all(|(status, expected)| serde_json::to_string(&status).ok().as_deref() == Some(expected));
}
