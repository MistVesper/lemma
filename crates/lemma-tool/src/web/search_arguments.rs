use serde_json::{Map, Value};

use crate::tool_error::ToolError;

/// The fields of `web_search` arguments, which name a nonblank `query`.
pub(super) fn search_arguments(args: &Value) -> Result<&Map<String, Value>, ToolError> {
    let fields = args.as_object().ok_or_else(|| {
        ToolError::Validation("web_search arguments must be a JSON object".to_owned())
    })?;
    let query = fields.get("query").and_then(Value::as_str);
    if query.is_none_or(|query| query.trim().is_empty()) {
        return Err(ToolError::Validation(
            "query must be a nonempty string".to_owned(),
        ));
    }
    Ok(fields)
}
