use lemma_core::FailureReason;
use serde::ser::Error as SerError;
use serde::{Serialize, Serializer};

use super::serialize_body;

struct ToggleSerialize(bool);

impl Serialize for ToggleSerialize {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0 {
            Err(SerError::custom("boom"))
        } else {
            serializer.serialize_bool(true)
        }
    }
}

#[test]
fn serialize_body_reports_serialization_errors() {
    assert!(serialize_body(&ToggleSerialize(false)).is_ok());
    let failed = serialize_body(&ToggleSerialize(true));
    assert!(
        matches!(
            &failed,
            Err(error) if error.failure.reason == FailureReason::Internal
                && error.failure.detail.contains("serialize request: boom")
        ),
        "a failing serializer fails as internal with its cause: {failed:?}"
    );
}
