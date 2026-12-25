use bytes::Bytes;
use lemma_core::Failure;
use serde::Serialize;

use crate::failure;

/// Serializes `payload` as the body of a JSON request.
///
/// # Errors
///
/// [`FailureReason::Internal`](lemma_core::FailureReason::Internal) when `payload` cannot be
/// serialized.
pub fn serialize_body<S: Serialize>(payload: &S) -> Result<Bytes, Failure> {
    let mut buf = Vec::with_capacity(512);
    serde_json::to_writer(&mut buf, payload)
        .map_err(|e| failure::internal(format!("serialize request: {e}")))?;
    Ok(Bytes::from(buf))
}

#[cfg(test)]
mod tests {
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
                Err(failure) if failure.reason == FailureReason::Internal
                    && failure.detail.contains("serialize request: boom")
            ),
            "a failing serializer fails as internal with its cause: {failed:?}"
        );
    }
}
