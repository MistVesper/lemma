use lemma_core::Failure;
use uuid::Uuid;

/// Records one line for an RPC failure with its reason and detail.
pub(crate) fn log(failure: &Failure, event: &'static str) {
    tracing::error!(reason = ?failure.reason, detail = %failure.detail, "{event}");
}

/// Records one line for a failed turn of `session_id` with its reason and detail.
pub(crate) fn log_turn(session_id: Uuid, failure: &Failure) {
    tracing::error!(%session_id, reason = ?failure.reason, detail = %failure.detail, "turn failed");
}
