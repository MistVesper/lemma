use lemma_core::wire::SessionStatus;

/// Whether `incoming` is newer than the last status applied to its session, whose `updated_at`
/// is `existing_updated_at`, absent before the first. A reconnected status watch repeats the
/// latest status of every session; the repeated ones do not apply.
#[must_use]
pub fn status_update_applies(existing_updated_at: Option<i64>, incoming: &SessionStatus) -> bool {
    existing_updated_at.is_none_or(|existing| incoming.updated_at > existing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_status_newer_than_the_applied_one_applies() {
        let incoming = SessionStatus {
            session_id: "s1".to_owned(),
            active_message_id: None,
            last_outcome: None,
            updated_at: 20,
        };

        for (existing, applies) in [
            (None, true),
            (Some(19), true),
            (Some(20), false),
            (Some(21), false),
        ] {
            assert_eq!(
                status_update_applies(existing, &incoming),
                applies,
                "{existing:?}"
            );
        }
    }
}
