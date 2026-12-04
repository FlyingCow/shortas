//! Per-tool tracing and call counts.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use rmcp::model::CallToolResult;
use tracing::{field, Instrument};

use super::errors::tool_error;
use crate::domain::entities::ApiError;

static CALLS: LazyLock<Mutex<HashMap<&'static str, u64>>> = LazyLock::new(Default::default);

/// How many times `tool` has been called since the process started.
pub fn call_count(tool: &str) -> u64 {
    CALLS.lock().map(|calls| calls.get(tool).copied().unwrap_or(0)).unwrap_or(0)
}

fn count_call(tool: &'static str) -> u64 {
    let mut calls = CALLS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let count = calls.entry(tool).or_insert(0);
    *count += 1;
    *count
}

/// Runs one tool call inside an `mcp_tool` span recording the tool, user,
/// workspace, outcome and duration, counts it, and turns an `ApiError` into an
/// error tool result.
pub async fn run_tool<F>(tool: &'static str, user_id: &str, workspace_id: Option<&str>, call: F) -> CallToolResult
where
    F: Future<Output = Result<CallToolResult, ApiError>>,
{
    let span = tracing::info_span!(
        "mcp_tool",
        tool,
        user = user_id,
        workspace = workspace_id.unwrap_or("personal"),
        calls = count_call(tool),
        outcome = field::Empty,
        duration_ms = field::Empty,
    );
    let started = Instant::now();
    let (result, outcome) = match call.instrument(span.clone()).await {
        Ok(result) => {
            let outcome = if result.is_error == Some(true) { "tool_error" } else { "ok" };
            (result, outcome)
        }
        Err(err) => (tool_error(&err), err.code.as_str()),
    };
    span.record("outcome", outcome);
    span.record("duration_ms", started.elapsed().as_millis() as u64);
    span.in_scope(|| tracing::info!("MCP tool call"));
    result
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::Arc;

    use super::*;

    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl Write for Captured {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn tool_calls_are_traced_and_counted() {
        let captured = Captured::default();
        let writer = captured.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish();
        let _guard = tracing::subscriber::set_default(subscriber);

        let before = call_count("test_tool");
        let ok = run_tool("test_tool", "user-1", Some("ws-1"), async { Ok(CallToolResult::success(vec![])) }).await;
        assert_eq!(ok.is_error, Some(false));
        let failed =
            run_tool("test_tool", "user-1", None, async { Err(ApiError::forbidden()) }).await;
        assert_eq!(failed.is_error, Some(true));
        assert_eq!(call_count("test_tool"), before + 2);

        let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
        let lines: Vec<&str> = log.lines().filter(|l| l.contains("MCP tool call")).collect();
        assert_eq!(lines.len(), 2, "{log}");
        for field in ["tool=\"test_tool\"", "user=\"user-1\"", "duration_ms="] {
            assert!(lines.iter().all(|l| l.contains(field)), "missing {field}: {log}");
        }
        assert!(lines[0].contains("workspace=\"ws-1\"") && lines[0].contains("outcome=\"ok\""), "{log}");
        assert!(lines[1].contains("workspace=\"personal\"") && lines[1].contains("outcome=\"FORBIDDEN\""), "{log}");
    }
}
