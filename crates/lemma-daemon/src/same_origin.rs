use axum::extract::Request;
use axum::http::uri::Authority;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Axum middleware refusing requests a page of another origin sends, because
/// browsers let any page open a WebSocket to the loopback interface. A request
/// without `Origin` comes from a client that is no browser and passes.
pub(crate) async fn require_same_origin(request: Request, next: Next) -> Response {
    if is_same_origin(&request) {
        return next.run(request).await;
    }
    StatusCode::FORBIDDEN.into_response()
}

fn is_same_origin(request: &Request) -> bool {
    let mut origins = request.headers().get_all(header::ORIGIN).iter();
    let Some(origin) = origins.next() else {
        return true;
    };
    if origins.next().is_some() {
        return false;
    }
    let authority = origin_authority(origin);
    authority.is_some() && authority == request_authority(request)
}

/// The `host[:port]` of `origin`; `None` for an opaque (`null`) or malformed
/// one, neither of which has a scheme.
fn origin_authority(origin: &HeaderValue) -> Option<Authority> {
    let origin = Uri::try_from(origin.as_bytes()).ok()?;
    origin.scheme()?;
    origin.into_parts().authority
}

fn request_authority(request: &Request) -> Option<Authority> {
    match request.uri().authority() {
        Some(authority) => Some(authority.clone()),
        None => Authority::try_from(request.headers().get(header::HOST)?.as_bytes()).ok(),
    }
}
