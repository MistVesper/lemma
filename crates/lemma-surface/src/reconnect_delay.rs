const BASE_DELAY_MS: i64 = 500;
const MAX_DELAY_MS: i64 = 10_000;

/// Milliseconds to wait before reconnecting a watch after `attempt` failures in a row: 500 for
/// the first, doubling per failure up to 10,000.
#[must_use]
pub fn reconnect_delay_ms(attempt: i32) -> i64 {
    let doublings = u32::try_from(attempt.saturating_sub(1)).unwrap_or_default();
    2_i64
        .saturating_pow(doublings)
        .saturating_mul(BASE_DELAY_MS)
        .min(MAX_DELAY_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_doubles_from_500_ms_up_to_10_s() {
        for (attempt, expected) in [
            (i32::MIN, 500),
            (0, 500),
            (1, 500),
            (2, 1_000),
            (3, 2_000),
            (4, 4_000),
            (5, 8_000),
            (6, 10_000),
            (i32::MAX, 10_000),
        ] {
            assert_eq!(reconnect_delay_ms(attempt), expected, "attempt {attempt}");
        }
    }
}
