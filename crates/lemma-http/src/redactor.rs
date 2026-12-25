use lemma_core::Failure;

const MASK: &str = "***";
const MAX_MESSAGE_BYTES: usize = 8192;

/// Hides one request's API key and the `user:password@` userinfo of its URL in
/// every diagnostic the request produces, and keeps each diagnostic within
/// 8192 bytes at a UTF-8 character boundary.
#[derive(Debug, Clone)]
pub struct Redactor {
    api_key: String,
    userinfo: Option<String>,
}

impl Redactor {
    /// Creates a redactor for a request to `url` with `api_key`, which may be empty.
    #[must_use]
    pub fn new(url: &str, api_key: &str) -> Self {
        Self {
            api_key: api_key.to_owned(),
            userinfo: url_userinfo(url).map(ToOwned::to_owned),
        }
    }

    /// `failure` with a safe diagnostic.
    #[must_use]
    pub fn apply(&self, failure: Failure) -> Failure {
        let detail = self.apply_text(&failure.detail);
        Failure { detail, ..failure }
    }

    /// `message` without the secrets of the request, cut to the length limit.
    #[must_use]
    pub fn apply_text(&self, message: &str) -> String {
        truncate(&self.mask(message))
    }

    fn mask(&self, message: &str) -> String {
        let masked = if self.api_key.is_empty() {
            message.to_owned()
        } else {
            message.replace(&self.api_key, MASK)
        };
        match &self.userinfo {
            Some(userinfo) => masked.replace(&format!("{userinfo}@"), &format!("{MASK}@")),
            None => masked,
        }
    }
}

fn url_userinfo(url: &str) -> Option<&str> {
    let authority = url.split_once("://")?.1;
    let end = authority.find(['/', '?', '#']).unwrap_or(authority.len());
    let at = authority[..end].rfind('@')?;
    Some(&authority[..at]).filter(|userinfo| !userinfo.is_empty())
}

fn truncate(message: &str) -> String {
    let mut end = message.len().min(MAX_MESSAGE_BYTES);
    while !message.is_char_boundary(end) {
        end -= 1;
    }
    message[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use lemma_core::{Failure, FailureReason};

    use super::{MAX_MESSAGE_BYTES, Redactor, truncate, url_userinfo};

    #[test]
    fn url_userinfo_reads_the_part_before_the_last_at_of_the_authority() {
        assert_eq!(
            url_userinfo("https://user:secret@api.example.com/v1/chat"),
            Some("user:secret"),
            "userinfo of a URL with credentials"
        );
        assert_eq!(
            url_userinfo("https://api.example.com/v1@chat"),
            None,
            "an at sign in the path"
        );
        assert_eq!(
            url_userinfo("https://@api.example.com"),
            None,
            "empty userinfo"
        );
        assert_eq!(url_userinfo("api.example.com/v1"), None, "no scheme");
    }

    #[test]
    fn truncate_keeps_whole_characters_within_the_byte_limit() {
        let message = "€".repeat(MAX_MESSAGE_BYTES);

        let cut = truncate(&message);

        assert_eq!(
            cut.len(),
            MAX_MESSAGE_BYTES - MAX_MESSAGE_BYTES % 3,
            "largest whole-character prefix within the limit"
        );
        assert!(cut.chars().all(|c| c == '€'), "whole characters: {cut}");
        assert_eq!(truncate("short"), "short", "a message below the limit");
    }

    #[test]
    fn apply_masks_the_key_and_the_url_userinfo() {
        let redactor = Redactor::new("https://user:secret@api.example.com/v1", "sk-live-1");
        let message = "transport: error sending request for url (https://user:secret@api.example.com/v1): key sk-live-1 rejected";

        let failure = redactor.apply(Failure::new(FailureReason::Internal, message.to_owned()));

        assert_eq!(
            failure.detail,
            "transport: error sending request for url (https://***@api.example.com/v1): key *** rejected",
            "masked message"
        );
    }

    #[test]
    fn apply_keeps_a_message_without_secrets_unchanged() {
        let redactor = Redactor::new("https://api.example.com/v1", "");

        let failure = redactor.apply(Failure::new(
            FailureReason::Internal,
            "upstream 500: boom".to_owned(),
        ));

        assert_eq!(failure.detail, "upstream 500: boom", "unmasked message");
    }
}
