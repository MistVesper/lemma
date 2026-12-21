//! Provider answers classified into failures, row by row of the provider table.

mod common;

use std::error::Error;

use lemma_core::{Adapter, ApiFormat, Connector, StopReason, StreamEvent, failure};
use lemma_exec::adapter::HttpConnector;
use lemma_proto::lemma::v1::{
    Failure, failed_precondition, invalid_argument, not_found, permission_denied,
    resource_exhausted, unauthenticated, unavailable,
};
use serde_json::json;

use crate::common::{ScriptedTransport, ask, collect, collect_outcomes, endpoint};

struct Row {
    name: &'static str,
    format: ApiFormat,
    status: u16,
    body: &'static str,
    expected: Failure,
}

struct Frame {
    name: &'static str,
    format: ApiFormat,
    data: &'static str,
    expected: Failure,
}

fn api_key() -> Failure {
    failure::unauthenticated(unauthenticated::Reason::ApiKeyInvalid, String::new())
}

fn denied() -> Failure {
    failure::permission_denied(permission_denied::Reason::ProviderDenied, String::new())
}

fn model() -> Failure {
    failure::not_found(not_found::Resource::Model, String::new())
}

fn mismatch() -> Failure {
    failure::failed_precondition(failed_precondition::Reason::EndpointMismatch, String::new())
}

fn context_limit() -> Failure {
    failure::invalid_argument(invalid_argument::Reason::ContextLimit, String::new())
}

fn rejected() -> Failure {
    failure::invalid_argument(invalid_argument::Reason::ProviderRejected, String::new())
}

fn quota() -> Failure {
    failure::resource_exhausted(resource_exhausted::Reason::QuotaExhausted, String::new())
}

fn rate_limited() -> Failure {
    failure::resource_exhausted(resource_exhausted::Reason::RateLimited, String::new())
}

fn rate_or_quota() -> Failure {
    failure::resource_exhausted(resource_exhausted::Reason::RateOrQuota, String::new())
}

fn provider_timeout() -> Failure {
    failure::unavailable(unavailable::Reason::ProviderTimeout, String::new())
}

fn provider_failure() -> Failure {
    failure::unavailable(unavailable::Reason::ProviderFailure, String::new())
}

fn interrupted() -> Failure {
    failure::unavailable(unavailable::Reason::ReplyInterrupted, String::new())
}

fn internal() -> Failure {
    failure::internal(String::new())
}

fn rows() -> Vec<Row> {
    vec![
        Row {
            name: "D03 gemini API_KEY_INVALID reason",
            format: ApiFormat::Gemini,
            status: 400,
            body: r#"{"error":{"code":400,"message":"API key not valid","status":"INVALID_ARGUMENT","details":[{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"API_KEY_INVALID","domain":"googleapis.com"}]}}"#,
            expected: api_key(),
        },
        Row {
            name: "D01 status 401",
            format: ApiFormat::OpenAiCompatible,
            status: 401,
            body: r#"{"error":{"message":"Incorrect API key provided","type":"invalid_request_error","code":"invalid_api_key"}}"#,
            expected: api_key(),
        },
        Row {
            name: "D01 anthropic authentication_error",
            format: ApiFormat::Anthropic,
            status: 401,
            body: r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
            expected: api_key(),
        },
        Row {
            name: "D01 gemini UNAUTHENTICATED",
            format: ApiFormat::Gemini,
            status: 401,
            body: r#"{"error":{"code":401,"message":"API key not valid","status":"UNAUTHENTICATED"}}"#,
            expected: api_key(),
        },
        Row {
            name: "D02 status 403",
            format: ApiFormat::OpenAiResponses,
            status: 403,
            body: r#"{"error":{"message":"Country not supported","type":"forbidden"}}"#,
            expected: denied(),
        },
        Row {
            name: "D02 anthropic permission_error",
            format: ApiFormat::Anthropic,
            status: 403,
            body: r#"{"type":"error","error":{"type":"permission_error","message":"not allowed"}}"#,
            expected: denied(),
        },
        Row {
            name: "D02 gemini PERMISSION_DENIED",
            format: ApiFormat::Gemini,
            status: 403,
            body: r#"{"error":{"code":403,"message":"denied","status":"PERMISSION_DENIED"}}"#,
            expected: denied(),
        },
        Row {
            name: "D04 gemini FAILED_PRECONDITION",
            format: ApiFormat::Gemini,
            status: 400,
            body: r#"{"error":{"code":400,"message":"billing not enabled","status":"FAILED_PRECONDITION"}}"#,
            expected: denied(),
        },
        Row {
            name: "D05 model_not_found",
            format: ApiFormat::OpenAiCompatible,
            status: 404,
            body: r#"{"error":{"message":"model not found","type":"invalid_request_error","code":"model_not_found"}}"#,
            expected: model(),
        },
        Row {
            name: "D06 other 404",
            format: ApiFormat::OpenAiCompatible,
            status: 404,
            body: r#"{"error":{"message":"no such route","type":"invalid_request_error"}}"#,
            expected: mismatch(),
        },
        Row {
            name: "D06 anthropic not_found_error",
            format: ApiFormat::Anthropic,
            status: 404,
            body: r#"{"type":"error","error":{"type":"not_found_error","message":"not found"}}"#,
            expected: mismatch(),
        },
        Row {
            name: "D06 gemini NOT_FOUND",
            format: ApiFormat::Gemini,
            status: 404,
            body: r#"{"error":{"code":404,"message":"model missing","status":"NOT_FOUND"}}"#,
            expected: mismatch(),
        },
        Row {
            name: "D07 context_length_exceeded",
            format: ApiFormat::OpenAiCompatible,
            status: 400,
            body: r#"{"error":{"message":"too long","type":"invalid_request_error","code":"context_length_exceeded"}}"#,
            expected: context_limit(),
        },
        Row {
            name: "D09 status 402",
            format: ApiFormat::OpenAiCompatible,
            status: 402,
            body: r#"{"error":{"message":"payment required"}}"#,
            expected: quota(),
        },
        Row {
            name: "D09 anthropic billing_error",
            format: ApiFormat::Anthropic,
            status: 402,
            body: r#"{"type":"error","error":{"type":"billing_error","message":"credit problem"}}"#,
            expected: quota(),
        },
        Row {
            name: "D09 insufficient_quota",
            format: ApiFormat::OpenAiCompatible,
            status: 429,
            body: r#"{"error":{"message":"quota","type":"insufficient_quota","code":"insufficient_quota"}}"#,
            expected: quota(),
        },
        Row {
            name: "D09 credit_balance_exhausted",
            format: ApiFormat::OpenAiCompatible,
            status: 429,
            body: r#"{"error":{"message":"credit","code":"credit_balance_exhausted"}}"#,
            expected: quota(),
        },
        Row {
            name: "D09 spend limit suffix",
            format: ApiFormat::OpenAiCompatible,
            status: 429,
            body: r#"{"error":{"message":"spend","code":"api_key_spend_limit_exceeded"}}"#,
            expected: quota(),
        },
        Row {
            name: "D09 organization_usage_limit_exceeded",
            format: ApiFormat::OpenAiCompatible,
            status: 429,
            body: r#"{"error":{"message":"usage","code":"organization_usage_limit_exceeded"}}"#,
            expected: quota(),
        },
        Row {
            name: "D09 anthropic enforced_spend_limit_reached",
            format: ApiFormat::Anthropic,
            status: 429,
            body: r#"{"type":"error","error":{"type":"rate_limit_error","message":"spend cap","details":{"error_code":"enforced_spend_limit_reached"}}}"#,
            expected: quota(),
        },
        Row {
            name: "D09 anthropic contract_spend_limit_reached",
            format: ApiFormat::Anthropic,
            status: 429,
            body: r#"{"type":"error","error":{"type":"rate_limit_error","message":"contract cap","details":{"error_code":"contract_spend_limit_reached"}}}"#,
            expected: quota(),
        },
        Row {
            name: "D10 anthropic ramp_limit_exceeded",
            format: ApiFormat::Anthropic,
            status: 429,
            body: r#"{"type":"error","error":{"type":"rate_limit_error","message":"ramp limit","details":{"error_code":"ramp_limit_exceeded"}}}"#,
            expected: rate_limited(),
        },
        Row {
            name: "D10 rate_limit_exceeded",
            format: ApiFormat::OpenAiCompatible,
            status: 429,
            body: r#"{"error":{"message":"slow down","type":"rate_limit_error","code":"rate_limit_exceeded"}}"#,
            expected: rate_limited(),
        },
        Row {
            name: "D10 slow_down",
            format: ApiFormat::OpenAiResponses,
            status: 429,
            body: r#"{"error":{"message":"slow down","type":"rate_limit_error","code":"slow_down"}}"#,
            expected: rate_limited(),
        },
        Row {
            name: "D10 anthropic rate_limit_error",
            format: ApiFormat::Anthropic,
            status: 429,
            body: r#"{"type":"error","error":{"type":"rate_limit_error","message":"rate limit"}}"#,
            expected: rate_limited(),
        },
        Row {
            name: "D11 other 429",
            format: ApiFormat::OpenAiCompatible,
            status: 429,
            body: r#"{"error":{"message":"too many requests"}}"#,
            expected: rate_or_quota(),
        },
        Row {
            name: "D11 gemini RESOURCE_EXHAUSTED",
            format: ApiFormat::Gemini,
            status: 429,
            body: r#"{"error":{"code":429,"message":"quota","status":"RESOURCE_EXHAUSTED"}}"#,
            expected: rate_or_quota(),
        },
        Row {
            name: "D03 gemini API_KEY_INVALID inside an array of chunks",
            format: ApiFormat::Gemini,
            status: 400,
            body: r#"[{"error":{"code":400,"message":"API key not valid","status":"INVALID_ARGUMENT","details":[{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"API_KEY_INVALID","domain":"googleapis.com"}]}}]"#,
            expected: api_key(),
        },
        Row {
            name: "D08 other 400",
            format: ApiFormat::OpenAiCompatible,
            status: 400,
            body: r#"{"error":{"message":"bad request","type":"invalid_request_error"}}"#,
            expected: rejected(),
        },
        Row {
            name: "D08 status 409",
            format: ApiFormat::Anthropic,
            status: 409,
            body: r#"{"type":"error","error":{"type":"conflict_error","message":"conflict"}}"#,
            expected: rejected(),
        },
        Row {
            name: "D08 status 413",
            format: ApiFormat::Anthropic,
            status: 413,
            body: r#"{"type":"error","error":{"type":"request_too_large","message":"too large"}}"#,
            expected: rejected(),
        },
        Row {
            name: "D08 status 422",
            format: ApiFormat::OpenAiCompatible,
            status: 422,
            body: r#"{"error":{"message":"unprocessable"}}"#,
            expected: rejected(),
        },
        Row {
            name: "D08 anthropic invalid_request_error",
            format: ApiFormat::Anthropic,
            status: 400,
            body: r#"{"type":"error","error":{"type":"invalid_request_error","message":"bad field"}}"#,
            expected: rejected(),
        },
        Row {
            name: "D08 gemini other INVALID_ARGUMENT",
            format: ApiFormat::Gemini,
            status: 400,
            body: r#"{"error":{"code":400,"message":"bad field","status":"INVALID_ARGUMENT"}}"#,
            expected: rejected(),
        },
        Row {
            name: "D08 any other 4xx",
            format: ApiFormat::OpenAiCompatible,
            status: 405,
            body: "method not allowed",
            expected: rejected(),
        },
        Row {
            name: "D13 status 504",
            format: ApiFormat::OpenAiCompatible,
            status: 504,
            body: r#"{"error":{"message":"gateway timeout"}}"#,
            expected: provider_timeout(),
        },
        Row {
            name: "D13 anthropic timeout_error",
            format: ApiFormat::Anthropic,
            status: 500,
            body: r#"{"type":"error","error":{"type":"timeout_error","message":"timed out"}}"#,
            expected: provider_timeout(),
        },
        Row {
            name: "D13 gemini DEADLINE_EXCEEDED",
            format: ApiFormat::Gemini,
            status: 504,
            body: r#"{"error":{"code":504,"message":"deadline","status":"DEADLINE_EXCEEDED"}}"#,
            expected: provider_timeout(),
        },
        Row {
            name: "D12 status 500",
            format: ApiFormat::OpenAiCompatible,
            status: 500,
            body: r#"{"error":{"message":"server error"}}"#,
            expected: provider_failure(),
        },
        Row {
            name: "D12 status 502",
            format: ApiFormat::OpenAiCompatible,
            status: 502,
            body: "bad gateway",
            expected: provider_failure(),
        },
        Row {
            name: "D12 status 503",
            format: ApiFormat::OpenAiResponses,
            status: 503,
            body: r#"{"error":{"message":"overloaded","type":"service_unavailable_error","code":"server_is_overloaded"}}"#,
            expected: provider_failure(),
        },
        Row {
            name: "D12 status 529",
            format: ApiFormat::Anthropic,
            status: 529,
            body: r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
            expected: provider_failure(),
        },
        Row {
            name: "D12 any other 5xx",
            format: ApiFormat::OpenAiCompatible,
            status: 507,
            body: "insufficient storage",
            expected: provider_failure(),
        },
        Row {
            name: "D12 anthropic api_error",
            format: ApiFormat::Anthropic,
            status: 500,
            body: r#"{"type":"error","error":{"type":"api_error","message":"internal"}}"#,
            expected: provider_failure(),
        },
        Row {
            name: "D12 gemini INTERNAL",
            format: ApiFormat::Gemini,
            status: 500,
            body: r#"{"error":{"code":500,"message":"internal","status":"INTERNAL"}}"#,
            expected: provider_failure(),
        },
        Row {
            name: "D12 gemini UNAVAILABLE",
            format: ApiFormat::Gemini,
            status: 503,
            body: r#"{"error":{"code":503,"message":"overloaded","status":"UNAVAILABLE"}}"#,
            expected: provider_failure(),
        },
        Row {
            name: "order D01 before D08",
            format: ApiFormat::Anthropic,
            status: 401,
            body: r#"{"type":"error","error":{"type":"invalid_request_error","message":"bad key"}}"#,
            expected: api_key(),
        },
        Row {
            name: "order D09 before D10",
            format: ApiFormat::Anthropic,
            status: 429,
            body: r#"{"type":"error","error":{"type":"rate_limit_error","message":"spend cap","details":{"error_code":"enforced_spend_limit_reached"}}}"#,
            expected: quota(),
        },
    ]
}

fn frames() -> Vec<Frame> {
    vec![
        Frame {
            name: "D14 anthropic authentication_error",
            format: ApiFormat::Anthropic,
            data: r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
            expected: api_key(),
        },
        Frame {
            name: "D14 anthropic permission_error",
            format: ApiFormat::Anthropic,
            data: r#"{"type":"error","error":{"type":"permission_error","message":"not allowed"}}"#,
            expected: denied(),
        },
        Frame {
            name: "D14 anthropic not_found_error",
            format: ApiFormat::Anthropic,
            data: r#"{"type":"error","error":{"type":"not_found_error","message":"not found"}}"#,
            expected: mismatch(),
        },
        Frame {
            name: "D14 anthropic invalid_request_error",
            format: ApiFormat::Anthropic,
            data: r#"{"type":"error","error":{"type":"invalid_request_error","message":"bad field"}}"#,
            expected: rejected(),
        },
        Frame {
            name: "D14 anthropic billing_error",
            format: ApiFormat::Anthropic,
            data: r#"{"type":"error","error":{"type":"billing_error","message":"credit"}}"#,
            expected: quota(),
        },
        Frame {
            name: "D14 anthropic rate_limit_error",
            format: ApiFormat::Anthropic,
            data: r#"{"type":"error","error":{"type":"rate_limit_error","message":"slow"}}"#,
            expected: rate_limited(),
        },
        Frame {
            name: "D14 anthropic timeout_error",
            format: ApiFormat::Anthropic,
            data: r#"{"type":"error","error":{"type":"timeout_error","message":"timed out"}}"#,
            expected: provider_timeout(),
        },
        Frame {
            name: "D14 anthropic overloaded_error",
            format: ApiFormat::Anthropic,
            data: r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
            expected: provider_failure(),
        },
        Frame {
            name: "D14 chat invalid_request_error",
            format: ApiFormat::OpenAiCompatible,
            data: r#"{"error":{"message":"bad field","type":"invalid_request_error"}}"#,
            expected: rejected(),
        },
        Frame {
            name: "D14 chat model_not_found code",
            format: ApiFormat::OpenAiCompatible,
            data: r#"{"error":{"message":"no such model","code":"model_not_found"}}"#,
            expected: model(),
        },
        Frame {
            name: "D14 chat insufficient_quota code",
            format: ApiFormat::OpenAiCompatible,
            data: r#"{"error":{"message":"quota","code":"insufficient_quota"}}"#,
            expected: quota(),
        },
        Frame {
            name: "D14 chat context_length_exceeded code",
            format: ApiFormat::OpenAiCompatible,
            data: r#"{"error":{"message":"too long","code":"context_length_exceeded"}}"#,
            expected: context_limit(),
        },
        Frame {
            name: "D14 chat unknown fields",
            format: ApiFormat::OpenAiCompatible,
            data: r#"{"error":{"message":"something odd"}}"#,
            expected: provider_failure(),
        },
        Frame {
            name: "D14 responses failed rate_limit_exceeded",
            format: ApiFormat::OpenAiResponses,
            data: r#"{"type":"response.failed","response":{"status":"failed","error":{"code":"rate_limit_exceeded","message":"slow"}}}"#,
            expected: rate_limited(),
        },
        Frame {
            name: "D14 responses error event code",
            format: ApiFormat::OpenAiResponses,
            data: r#"{"type":"error","code":"server_error","message":"boom","sequence_number":1}"#,
            expected: provider_failure(),
        },
        Frame {
            name: "D14 gemini RESOURCE_EXHAUSTED",
            format: ApiFormat::Gemini,
            data: r#"{"error":{"code":429,"message":"quota","status":"RESOURCE_EXHAUSTED"}}"#,
            expected: rate_or_quota(),
        },
        Frame {
            name: "D14 gemini API_KEY_INVALID reason",
            format: ApiFormat::Gemini,
            data: r#"{"error":{"code":400,"message":"bad key","status":"INVALID_ARGUMENT","details":[{"@type":"type.googleapis.com/google.rpc.ErrorInfo","reason":"API_KEY_INVALID"}]}}"#,
            expected: api_key(),
        },
        Frame {
            name: "D14 gemini numeric status only",
            format: ApiFormat::Gemini,
            data: r#"{"error":{"code":503,"message":"overloaded"}}"#,
            expected: provider_failure(),
        },
    ]
}

fn sse(data: &str) -> String {
    format!("data: {data}\n\n")
}

fn request(streaming: bool) -> lemma_core::ModelRequest {
    let mut request = ask();
    request.wire.stream = Some(streaming);
    request
}

#[tokio::test]
async fn a_non_2xx_answer_lands_in_the_row_of_its_status_and_fields() -> Result<(), Box<dyn Error>>
{
    for row in rows() {
        let transport = ScriptedTransport::upstream(row.status, row.body);
        let adapter = HttpConnector::new(transport).connect(endpoint(row.format));

        let Err(error) = adapter.stream(ask()).await else {
            return Err(format!("{} streamed", row.name).into());
        };
        assert_eq!(
            error.failure.kind, row.expected.kind,
            "{}: {}",
            row.name, error.failure.detail
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_mid_stream_error_event_lands_in_the_row_of_its_fields() -> Result<(), Box<dyn Error>> {
    for frame in frames() {
        let transport = ScriptedTransport::streaming(&sse(frame.data));

        let result = collect(&transport, endpoint(frame.format), request(true)).await;

        let Err(error) = result else {
            return Err(format!("{} ended normally", frame.name).into());
        };
        assert_eq!(
            error.failure.kind, frame.expected.kind,
            "{}: {}",
            frame.name, error.failure.detail
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_stream_without_its_terminal_event_is_interrupted_after_its_events()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            ApiFormat::OpenAiCompatible,
            r#"{"choices":[{"delta":{"content":"Hi"}}]}"#,
        ),
        (
            ApiFormat::OpenAiResponses,
            r#"{"type":"response.output_text.delta","delta":"Hi"}"#,
        ),
        (
            ApiFormat::Anthropic,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}"#,
        ),
        (
            ApiFormat::Gemini,
            r#"{"candidates":[{"content":{"parts":[{"text":"Hi"}]}}]}"#,
        ),
    ];
    for (format, data) in cases {
        let transport = ScriptedTransport::streaming(&sse(data));

        let mut outcomes = collect_outcomes(&transport, endpoint(format), request(true)).await?;

        let Some(Err(error)) = outcomes.pop() else {
            return Err(format!("{format:?} ended normally").into());
        };
        assert_eq!(
            error.failure.kind,
            interrupted().kind,
            "{format:?}: {}",
            error.failure.detail
        );
        assert!(
            outcomes.contains(&Ok(StreamEvent::TextDelta {
                delta: "Hi".to_owned()
            })),
            "{format:?} kept its partial events: {outcomes:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_stream_without_any_recognizable_event_is_an_endpoint_mismatch()
-> Result<(), Box<dyn Error>> {
    for format in ApiFormat::ALL {
        for body in ["<html>not a stream</html>", "data: {}\n\n"] {
            let transport = ScriptedTransport::streaming(body);

            let result = collect(&transport, endpoint(format), request(true)).await;

            let Err(error) = result else {
                return Err(format!("{format:?} accepted {body}").into());
            };
            assert_eq!(
                error.failure.kind,
                mismatch().kind,
                "{format:?} {body}: {}",
                error.failure.detail
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_non_streamed_body_that_does_not_parse_is_an_endpoint_mismatch()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (ApiFormat::OpenAiCompatible, "<html>hello</html>"),
        (ApiFormat::OpenAiCompatible, "{}"),
        (ApiFormat::OpenAiResponses, "<html>hello</html>"),
        (ApiFormat::OpenAiResponses, r#"{"status":"completed"}"#),
        (ApiFormat::Anthropic, "<html>hello</html>"),
        (ApiFormat::Anthropic, r#"{"type":"message"}"#),
        (ApiFormat::Gemini, "<html>hello</html>"),
        (ApiFormat::Gemini, "{}"),
    ];
    for (format, body) in cases {
        let transport = ScriptedTransport::streaming(body);

        let result = collect(&transport, endpoint(format), request(false)).await;

        let Err(error) = result else {
            return Err(format!("{format:?} accepted {body}").into());
        };
        assert_eq!(
            error.failure.kind,
            mismatch().kind,
            "{format:?} {body}: {}",
            error.failure.detail
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_model_list_that_does_not_parse_is_an_endpoint_mismatch() -> Result<(), Box<dyn Error>> {
    for format in ApiFormat::ALL {
        let transport = ScriptedTransport::listing(json!({ "items": [] }));

        let result = HttpConnector::new(transport)
            .list_models(endpoint(format))
            .await;

        let Err(error) = result else {
            return Err(format!("{format:?} accepted an unknown list").into());
        };
        assert_eq!(
            error.failure.kind,
            mismatch().kind,
            "{format:?}: {}",
            error.failure.detail
        );
    }
    Ok(())
}

#[tokio::test]
async fn an_event_over_the_size_limit_and_a_step_over_the_tool_call_limit_are_internal()
-> Result<(), Box<dyn Error>> {
    let mut line = b"data: ".to_vec();
    line.resize((64 << 20) + 1, b'a');
    let oversized = ScriptedTransport {
        chunks: vec![Ok(String::from_utf8(line)?)],
        ..ScriptedTransport::default()
    };
    let result = collect(
        &oversized,
        endpoint(ApiFormat::OpenAiCompatible),
        request(true),
    )
    .await;
    let Err(error) = result else {
        return Err("an oversized event was accepted".into());
    };
    assert_eq!(
        error.failure.kind,
        internal().kind,
        "oversized event: {}",
        error.failure.detail
    );

    let calls: String = (0..129_u32)
        .map(|index| {
            format!(
                "data: {{\"choices\":[{{\"delta\":{{\"tool_calls\":[{{\"index\":{index},\"id\":\"c{index}\",\"function\":{{\"name\":\"bash\",\"arguments\":\"{{}}\"}}}}]}}}}]}}\n\n"
            )
        })
        .collect();
    let overflow = ScriptedTransport::streaming(&calls);
    let result = collect(
        &overflow,
        endpoint(ApiFormat::OpenAiCompatible),
        request(true),
    )
    .await;
    let Err(error) = result else {
        return Err("a step over the tool call limit was accepted".into());
    };
    assert_eq!(
        error.failure.kind,
        internal().kind,
        "tool call limit: {}",
        error.failure.detail
    );
    Ok(())
}

#[tokio::test]
async fn a_content_policy_stop_reason_is_a_filtered_reply_and_not_a_failure()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            ApiFormat::OpenAiCompatible,
            "data: {\"choices\":[{\"finish_reason\":\"content_filter\"}]}\n\ndata: [DONE]\n\n",
        ),
        (
            ApiFormat::OpenAiResponses,
            "data: {\"type\":\"response.incomplete\",\"response\":{\"status\":\"incomplete\",\"incomplete_details\":{\"reason\":\"content_filter\"}}}\n\n",
        ),
        (
            ApiFormat::Anthropic,
            "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"refusal\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n",
        ),
        (
            ApiFormat::Gemini,
            "data: {\"candidates\":[{\"finishReason\":\"SAFETY\"}]}\n\n",
        ),
        (
            ApiFormat::Gemini,
            "data: {\"candidates\":[{\"finishReason\":\"RECITATION\"}]}\n\n",
        ),
        (
            ApiFormat::Gemini,
            "data: {\"candidates\":[{\"finishReason\":\"BLOCKLIST\"}]}\n\n",
        ),
        (
            ApiFormat::Gemini,
            "data: {\"candidates\":[{\"finishReason\":\"PROHIBITED_CONTENT\"}]}\n\n",
        ),
        (
            ApiFormat::Gemini,
            "data: {\"candidates\":[{\"finishReason\":\"SPII\"}]}\n\n",
        ),
        (
            ApiFormat::Gemini,
            "data: {\"candidates\":[{\"finishReason\":\"IMAGE_SAFETY\"}]}\n\n",
        ),
        (
            ApiFormat::Gemini,
            "data: {\"promptFeedback\":{\"blockReason\":\"SAFETY\"}}\n\n",
        ),
    ];
    for (format, body) in cases {
        let transport = ScriptedTransport::streaming(body);

        let events = collect(&transport, endpoint(format), request(true)).await?;

        assert_eq!(
            events,
            [StreamEvent::Done {
                stop_reason: StopReason::ContentFilter,
                usage: None,
            }],
            "{format:?} {body}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_content_policy_stop_reason_of_a_snapshot_is_a_filtered_reply()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            ApiFormat::OpenAiCompatible,
            r#"{"choices":[{"finish_reason":"content_filter"}]}"#,
        ),
        (
            ApiFormat::OpenAiResponses,
            r#"{"status":"incomplete","output":[],"incomplete_details":{"reason":"content_filter"}}"#,
        ),
        (
            ApiFormat::Anthropic,
            r#"{"type":"message","content":[],"stop_reason":"refusal"}"#,
        ),
        (
            ApiFormat::Gemini,
            r#"{"candidates":[{"finishReason":"SAFETY"}]}"#,
        ),
        (
            ApiFormat::Gemini,
            r#"{"promptFeedback":{"blockReason":"PROHIBITED_CONTENT"}}"#,
        ),
    ];
    for (format, body) in cases {
        let transport = ScriptedTransport::streaming(body);

        let events = collect(&transport, endpoint(format), request(false)).await?;

        assert_eq!(
            events,
            [StreamEvent::Done {
                stop_reason: StopReason::ContentFilter,
                usage: None,
            }],
            "{format:?} {body}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn every_stream_ends_with_exactly_one_done_or_one_failure() -> Result<(), Box<dyn Error>> {
    let terminated = [
        (
            ApiFormat::OpenAiCompatible,
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\ndata: [DONE]\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"late\"}}]}\n\n",
        ),
        (
            ApiFormat::OpenAiResponses,
            "data: {\"type\":\"response.output_text.delta\",\"delta\":\"Hi\"}\n\ndata: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}\n\n",
        ),
        (
            ApiFormat::Anthropic,
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n",
        ),
        (
            ApiFormat::Gemini,
            "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Hi\"}]},\"finishReason\":\"STOP\"}]}\n\n",
        ),
    ];
    for (format, body) in terminated {
        let transport = ScriptedTransport::streaming(body);

        let outcomes = collect_outcomes(&transport, endpoint(format), request(true)).await?;

        assert_eq!(
            outcomes
                .iter()
                .filter(|item| matches!(item, Ok(StreamEvent::Done { .. })))
                .count(),
            1,
            "{format:?} ends with one done: {outcomes:?}"
        );
        assert!(
            outcomes.iter().all(Result::is_ok),
            "{format:?} carries no failure: {outcomes:?}"
        );
    }

    let cut_off = [
        (
            ApiFormat::OpenAiCompatible,
            "data: {\"error\":{\"message\":\"boom\"}}\n\n",
        ),
        (ApiFormat::OpenAiCompatible, ""),
    ];
    for (format, body) in cut_off {
        let transport = ScriptedTransport::streaming(body);

        let outcomes = collect_outcomes(&transport, endpoint(format), request(true)).await?;

        assert_eq!(
            outcomes.iter().filter(|item| item.is_err()).count(),
            1,
            "{format:?} ends with one failure: {outcomes:?}"
        );
        assert!(
            !outcomes
                .iter()
                .any(|item| matches!(item, Ok(StreamEvent::Done { .. }))),
            "{format:?} carries no done: {outcomes:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_transport_failure_reaches_the_caller_with_its_classification()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport {
        chunks: vec![
            Ok("data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n".to_owned()),
            Err("connection reset".to_owned()),
        ],
        ..ScriptedTransport::default()
    };

    let outcomes = collect_outcomes(
        &transport,
        endpoint(ApiFormat::OpenAiCompatible),
        request(true),
    )
    .await?;

    let error = outcomes
        .into_iter()
        .find_map(Result::err)
        .ok_or("the stream carried no failure")?;
    assert_eq!(
        error.failure.kind,
        interrupted().kind,
        "body read failure: {}",
        error.failure.detail
    );
    Ok(())
}
