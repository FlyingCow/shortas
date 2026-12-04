//! `ApiError` as an MCP tool result.
//!
//! Every failure a tool hits while acting for the user (validation, access,
//! conflict, plan) is returned as a tool result marked as an error, so the
//! agent sees the message and can explain or fix it. Protocol errors are left
//! to rmcp for malformed requests and unknown tools.

use rmcp::model::CallToolResult;
use serde_json::{json, Value};

use crate::domain::entities::{ApiError, ErrorCode};

/// The message shown for failures that are ours, not the caller's. Their
/// details are logged, never returned.
const INTERNAL_MESSAGE: &str = "Shortas could not complete this request. Try again later.";

/// Converts an API error into an error tool result: a readable message in
/// `content`, and `{code, message, entitlement?}` in `structuredContent`.
pub fn tool_error(err: &ApiError) -> CallToolResult {
    CallToolResult::structured_error(error_body(err))
}

fn error_body(err: &ApiError) -> Value {
    let internal = matches!(
        err.code,
        ErrorCode::InternalError | ErrorCode::ExternalServiceError | ErrorCode::ServiceUnavailable
    );
    let message = if internal {
        tracing::error!(code = err.code.as_str(), error = %err.message, "MCP tool failed");
        INTERNAL_MESSAGE.to_string()
    } else {
        explain(err)
    };
    let mut body = json!({ "code": err.code.as_str(), "message": message });
    if let Some(denial) = &err.entitlement {
        body["entitlement"] = json!({ "key": denial.key, "value": denial.value, "usage": denial.usage });
    }
    body
}

/// The error message, with what an agent can do about it where that is not
/// obvious from the message alone.
fn explain(err: &ApiError) -> String {
    match err.code {
        // The caller's own plan, not a workspace owner's: the message says what to do.
        ErrorCode::UpgradeRequired if err.entitlement.as_ref().is_some_and(|d| d.key == "mcp") => err.message.clone(),
        ErrorCode::UpgradeRequired => format!(
            "{}. The workspace owner can upgrade their Shortas plan to allow this.",
            err.message.trim_end_matches('.')
        ),
        _ => err.message.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(result: &CallToolResult) -> &Value {
        assert_eq!(result.is_error, Some(true));
        result.structured_content.as_ref().expect("structured content")
    }

    #[test]
    fn validation_keeps_its_message() {
        let result = tool_error(&ApiError::validation("Invalid destination URL"));
        let body = body(&result);
        assert_eq!(body["code"], "VALIDATION_ERROR");
        assert_eq!(body["message"], "Invalid destination URL");
        assert!(body.get("entitlement").is_none());
    }

    #[test]
    fn forbidden_keeps_its_message() {
        let err = ApiError::forbidden();
        let result = tool_error(&err);
        let body = body(&result);
        assert_eq!(body["code"], "FORBIDDEN");
        assert_eq!(body["message"], err.message);
    }

    #[test]
    fn not_found_names_the_resource() {
        let err = ApiError::not_found("Route", "abc");
        let result = tool_error(&err);
        let body = body(&result);
        assert_eq!(body["code"], "NOT_FOUND");
        assert_eq!(body["message"], err.message);
    }

    #[test]
    fn conflict_keeps_its_message() {
        let err = ApiError::conflict("Route already exists on this domain");
        let result = tool_error(&err);
        assert_eq!(body(&result)["code"], "CONFLICT");
        assert_eq!(body(&result)["message"], "Route already exists on this domain");
    }

    #[test]
    fn upgrade_required_carries_key_limit_and_usage() {
        let result = tool_error(&ApiError::upgrade_required("routes", json!(500), Some(500)));
        let limit = body(&result);
        assert_eq!(limit["code"], "UPGRADE_REQUIRED");
        assert_eq!(limit["entitlement"], json!({ "key": "routes", "value": 500, "usage": 500 }));
        let message = limit["message"].as_str().unwrap();
        assert!(message.contains("'routes'") && message.contains("upgrade"), "{message}");

        let flag = tool_error(&ApiError::upgrade_required("conversions", json!(false), None));
        assert_eq!(body(&flag)["entitlement"], json!({ "key": "conversions", "value": false, "usage": null }));
    }

    #[test]
    fn internal_errors_are_not_leaked() {
        let result = tool_error(&ApiError::internal("connection refused: postgres:5432"));
        let body = body(&result);
        assert_eq!(body["code"], "INTERNAL_ERROR");
        assert_eq!(body["message"], INTERNAL_MESSAGE);
        assert!(!result.content[0].as_text().unwrap().text.contains("postgres"));
    }
}
