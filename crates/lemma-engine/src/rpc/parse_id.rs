use connectrpc::ConnectError;
use uuid::Uuid;

use crate::rpc::failure::internal;

pub(crate) fn parse_id(id: &str) -> Result<Uuid, ConnectError> {
    Uuid::parse_str(id).map_err(|e| internal(format!("invalid id `{id}`: {e}")))
}
