//! Coded business errors carried as Connect error details. Every business error goes through [`app_error`]: the
//! reason comes from the closed set in `errors.proto`, the English message is only a fallback, and the frontend
//! localizes by reason code. Internal operational errors stay code-free with their raw diagnostic strings.

use connectrpc::{ConnectError, ErrorCode, ErrorDetail};

use crate::lemma::v1::{ErrorInfo, ErrorReason};

/// Builds a coded business error with the fallback message.
#[must_use]
pub fn app_error(reason: ErrorReason) -> ConnectError {
    use ErrorCode::{FailedPrecondition, InvalidArgument, NotFound};

    let (code, message) = match reason {
        ErrorReason::Unspecified => (InvalidArgument, "unspecified error"),
        ErrorReason::ProviderFieldsRequired => (InvalidArgument, "name, base_url and api_key required"),
        ErrorReason::ApiFormatInvalid => (InvalidArgument, "invalid API format"),
        ErrorReason::ProviderKeyRequired => (InvalidArgument, "save an API key before enabling this provider"),
        ErrorReason::ProviderNotFound => (NotFound, "provider not found"),
        ErrorReason::ProviderIdentifierInvalid => (InvalidArgument, "identifier must be non-empty printable ASCII"),
        ErrorReason::ProviderIdentifierTaken => (InvalidArgument, "identifier already taken"),
        ErrorReason::ProviderBaseUrlInvalid => (InvalidArgument, "base_url must start with http:// or https://"),
        ErrorReason::IdInvalid => (InvalidArgument, "invalid id"),
        ErrorReason::TitleRequired => (InvalidArgument, "title required"),
        ErrorReason::SessionNotFound => (NotFound, "session not found"),
        ErrorReason::DirectoryNotFound => (NotFound, "directory not found"),
        ErrorReason::MessageNotFound => (NotFound, "message not found"),
        ErrorReason::InvalidBranchPoint => (InvalidArgument, "invalid branch point"),
        ErrorReason::ContentRequired => (InvalidArgument, "content required"),
        ErrorReason::ModelRequired => (InvalidArgument, "model required"),
        ErrorReason::TurnNotRunning => (NotFound, "turn not running"),
        ErrorReason::SessionBusy => (FailedPrecondition, "session already has a running turn"),
    };
    let info = ErrorInfo { reason: reason.into(), ..Default::default() };
    ConnectError::new(code, message).with_detail(ErrorDetail::from_message("lemma.v1.ErrorInfo", &info))
}
