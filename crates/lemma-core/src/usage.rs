use serde::{Deserialize, Serialize};

/// Token accounting for one generation, as reported by the provider, or for several added up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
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

impl Usage {
    /// Adds up `usages`, or returns `None` when there are none. A detail only some of them
    /// report adds up what is reported.
    #[must_use]
    pub fn sum(usages: impl IntoIterator<Item = Self>) -> Option<Self> {
        usages.into_iter().reduce(|total, usage| Self {
            input: total.input + usage.input,
            output: total.output + usage.output,
            cache_read: add_reported(total.cache_read, usage.cache_read),
            cache_write: add_reported(total.cache_write, usage.cache_write),
            reasoning: add_reported(total.reasoning, usage.reasoning),
        })
    }
}

fn add_reported(total: Option<i64>, tokens: Option<i64>) -> Option<i64> {
    total.into_iter().chain(tokens).reduce(|a, b| a + b)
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

    #[test]
    fn a_sum_leaves_out_only_details_no_usage_reports() {
        let plain = Usage {
            input: 100,
            output: 10,
            ..Usage::default()
        };
        let cached = Usage {
            cache_read: Some(80),
            reasoning: Some(0),
            ..plain
        };

        assert_eq!(Usage::sum([]), None);
        assert_eq!(Usage::sum([plain]), Some(plain));
        assert_eq!(
            Usage::sum([plain, cached, cached, plain]),
            Some(Usage {
                input: 400,
                output: 40,
                cache_read: Some(160),
                cache_write: None,
                reasoning: Some(0),
            })
        );
    }
}
