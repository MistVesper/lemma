use serde::{Deserialize, Serialize};

/// Token accounting for one generation, as reported by the provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// Tokens consumed by the prompt, including those read from and written to a cache.
    pub input: i64,
    /// Tokens produced in the response, including reasoning billed as output.
    pub output: i64,
    /// Part of `input` read from the provider's prompt cache, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<i64>,
    /// Part of `input` written to the provider's prompt cache, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<i64>,
    /// Part of `output` spent on reasoning, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<i64>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Usage;

    #[test]
    fn a_log_record_without_details_reads_and_writes_unchanged() -> Result<(), serde_json::Error> {
        let logged = json!({ "input": 12, "output": 3 });

        let usage: Usage = serde_json::from_value(logged.clone())?;

        assert_eq!(serde_json::to_value(usage)?, logged);
        Ok(())
    }
}
