use std::net::IpAddr;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Axum middleware allowing only requests addressed to `localhost`, a `.localhost`
/// subdomain, or a loopback IP address; any other host receives `403 Forbidden`.
pub(crate) async fn require_loopback_host(request: Request, next: Next) -> Response {
    if request_host(&request).is_some_and(is_loopback) {
        return next.run(request).await;
    }
    StatusCode::FORBIDDEN.into_response()
}

fn request_host(request: &Request) -> Option<&str> {
    let authority = match request.uri().authority() {
        Some(authority) => authority.as_str(),
        None => request.headers().get(header::HOST)?.to_str().ok()?,
    };
    Some(hostname(authority))
}

fn hostname(authority: &str) -> &str {
    match authority.strip_prefix('[') {
        Some(bracketed) => bracketed.split_once(']').map_or(bracketed, |(ip, _)| ip),
        None => authority
            .split_once(':')
            .map_or(authority, |(host, _)| host),
    }
}

fn is_loopback(host: &str) -> bool {
    match host.parse::<IpAddr>() {
        Ok(ip) => ip.is_loopback(),
        Err(_) => host
            .rsplit_once('.')
            .map_or(host, |(_, top_level)| top_level)
            .eq_ignore_ascii_case("localhost"),
    }
}
