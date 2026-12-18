use connectrpc::{ConnectError, ErrorCode, ErrorDetail};
use lemma_proto::lemma::v1::{ErrorInfo, ErrorReason};

const ERROR_INFO_TYPE: &str = "lemma.v1.ErrorInfo";

/// Builds the Connect error for a business failure: the transport code
/// implied by `reason`, an English fallback message, and an `ErrorInfo`
/// detail carrying `reason`, by which clients localize the error.
///
/// Internal operational errors bypass this helper and stay code-free with
/// their raw diagnostic messages.
#[must_use]
pub fn app_error(reason: ErrorReason) -> ConnectError {
    let info = ErrorInfo {
        reason: reason.into(),
        ..Default::default()
    };
    ConnectError::new(transport_code(reason), message(reason))
        .with_detail(ErrorDetail::from_message(ERROR_INFO_TYPE, &info))
}

fn transport_code(reason: ErrorReason) -> ErrorCode {
    match reason {
        ErrorReason::ProviderNotFound
        | ErrorReason::SessionNotFound
        | ErrorReason::DirectoryNotFound
        | ErrorReason::MessageNotFound => ErrorCode::NotFound,
        ErrorReason::SessionBusy => ErrorCode::FailedPrecondition,
        ErrorReason::Unspecified
        | ErrorReason::ProviderFieldsRequired
        | ErrorReason::ApiFormatInvalid
        | ErrorReason::ProviderKeyRequired
        | ErrorReason::ProviderIdentifierInvalid
        | ErrorReason::ProviderIdentifierTaken
        | ErrorReason::ProviderBaseUrlInvalid
        | ErrorReason::ModelParamsInvalid
        | ErrorReason::IdInvalid
        | ErrorReason::TitleRequired
        | ErrorReason::InvalidBranchPoint
        | ErrorReason::ContentRequired
        | ErrorReason::ModelRequired => ErrorCode::InvalidArgument,
    }
}

fn message(reason: ErrorReason) -> &'static str {
    match reason {
        ErrorReason::Unspecified => "unspecified error",
        ErrorReason::ProviderFieldsRequired => "name, base_url and api_key required",
        ErrorReason::ApiFormatInvalid => "invalid API format",
        ErrorReason::ProviderKeyRequired => "save an API key before enabling this provider",
        ErrorReason::ProviderNotFound => "provider not found",
        ErrorReason::ProviderIdentifierInvalid => "identifier must be non-empty printable ASCII",
        ErrorReason::ProviderIdentifierTaken => "identifier already taken",
        ErrorReason::ProviderBaseUrlInvalid => "base_url must start with http:// or https://",
        ErrorReason::ModelParamsInvalid => "invalid model parameters",
        ErrorReason::IdInvalid => "invalid id",
        ErrorReason::TitleRequired => "title required",
        ErrorReason::SessionNotFound => "session not found",
        ErrorReason::DirectoryNotFound => "directory not found",
        ErrorReason::MessageNotFound => "message not found",
        ErrorReason::InvalidBranchPoint => "invalid branch point",
        ErrorReason::ContentRequired => "content required",
        ErrorReason::ModelRequired => "model required",
        ErrorReason::SessionBusy => "session already has a running turn",
    }
}

#[cfg(test)]
mod tests {
    use connectrpc::ErrorCode;
    use lemma_proto::lemma::v1::ErrorReason;

    use super::app_error;

    #[test]
    fn an_unspecified_reason_reads_as_an_invalid_argument() {
        let error = app_error(ErrorReason::Unspecified);

        assert_eq!(error.code, ErrorCode::InvalidArgument, "code of {error:?}");
        assert_eq!(
            error.message.as_deref(),
            Some("unspecified error"),
            "message of {error:?}"
        );
    }
}
