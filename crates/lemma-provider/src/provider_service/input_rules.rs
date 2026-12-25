use lemma_core::{Field, FieldRule, FieldViolation};

/// The trimmed identifier, or the violation it broke.
pub(super) fn valid_identifier(raw: &str) -> Result<&str, FieldViolation> {
    let identifier = raw.trim();
    if identifier.is_empty() {
        return Err(FieldViolation::new(
            Field::ProviderIdentifier,
            FieldRule::Required,
        ));
    }
    if !identifier.chars().all(|c| matches!(c, ' '..='~')) {
        return Err(FieldViolation::new(
            Field::ProviderIdentifier,
            FieldRule::Malformed,
        ));
    }
    Ok(identifier)
}

/// The trimmed base URL without its trailing slashes, or the violation it broke.
pub(super) fn valid_base_url(raw: &str) -> Result<&str, FieldViolation> {
    let base_url = raw.trim().trim_end_matches('/');
    if base_url.is_empty() {
        return Err(FieldViolation::new(
            Field::ProviderBaseUrl,
            FieldRule::Required,
        ));
    }
    let is_http = base_url
        .strip_prefix("https://")
        .or_else(|| base_url.strip_prefix("http://"))
        .is_some_and(|address| !address.is_empty() && !address.contains(char::is_whitespace));
    if !is_http {
        return Err(FieldViolation::new(
            Field::ProviderBaseUrl,
            FieldRule::Malformed,
        ));
    }
    Ok(base_url)
}
