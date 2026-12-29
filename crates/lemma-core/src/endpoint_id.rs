use crate::api_format::ApiFormat;

/// The id of the endpoint through which the provider `provider_id` serves `api_format`:
/// `<provider_id>:<api_format>`, such as `openai:openai-responses`.
#[must_use]
pub fn format_endpoint_id(provider_id: &str, api_format: ApiFormat) -> String {
    format!("{provider_id}:{}", api_format.as_str())
}

/// The provider id and API format `raw` names, or `None` unless it is a provider id and a known
/// format separated by its only `:`.
#[must_use]
pub fn parse_endpoint_id(raw: &str) -> Option<(&str, ApiFormat)> {
    let (provider_id, api_format) = raw.split_once(':')?;
    if provider_id.is_empty() {
        return None;
    }
    Some((provider_id, ApiFormat::parse(api_format)?))
}

#[cfg(test)]
mod tests {
    use super::{format_endpoint_id, parse_endpoint_id};
    use crate::api_format::ApiFormat;

    #[test]
    fn an_endpoint_id_names_its_provider_and_format() {
        assert_eq!(
            format_endpoint_id("openai", ApiFormat::OpenAiResponses),
            "openai:openai-responses"
        );
        for api_format in ApiFormat::ALL {
            let id = format_endpoint_id("my-relay_2.0", api_format);
            assert_eq!(parse_endpoint_id(&id), Some(("my-relay_2.0", api_format)));
        }
    }

    #[test]
    fn a_malformed_endpoint_id_is_not_parsed() {
        for raw in [
            "",
            ":",
            "openai",
            "openai:",
            ":openai-responses",
            "openai:bogus",
            "openai:OpenAI-Responses",
            "openai: openai-responses",
            "openai::openai-responses",
            "openai:openai-responses:",
            "endpoint:openai:openai-responses",
        ] {
            assert_eq!(parse_endpoint_id(raw), None, "{raw:?}");
        }
    }
}
