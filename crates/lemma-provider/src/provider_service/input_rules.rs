use lemma_core::{Field, FieldRule, FieldViolation};

/// Checks that `id` is a slug matching `[a-z0-9._-]+`, which leaves `:` free to separate it from
/// the API format in endpoint ids.
pub(super) fn valid_provider_id(id: &str) -> Result<(), FieldViolation> {
    let rule = if id.trim().is_empty() {
        FieldRule::Required
    } else if !id
        .bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
    {
        FieldRule::Malformed
    } else {
        return Ok(());
    };
    Err(FieldViolation::new(Field::ProviderIdentifier, rule))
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
