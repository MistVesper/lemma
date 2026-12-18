use connectrpc::ConnectError;

/// Records `message` as one error event and returns it as the Connect
/// `Internal` error the client receives.
pub(crate) fn internal_error(message: String) -> ConnectError {
    tracing::error!(%message, "rpc failed with an internal error");
    ConnectError::internal(message)
}
