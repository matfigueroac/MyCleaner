use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Clone)]
pub(crate) struct WindowSession {
    authority: String,
    origin: String,
    key: String,
    cleaning: Arc<Mutex<()>>,
}

impl WindowSession {
    pub fn new(address: SocketAddr, key: String) -> Self {
        Self {
            authority: address.to_string(),
            origin: format!("http://{address}"),
            key,
            cleaning: Arc::default(),
        }
    }

    fn accepts(&self, request: &Request) -> bool {
        let headers = request.headers();
        headers
            .get(header::HOST)
            .is_some_and(|h| h == self.authority.as_str())
            && headers
                .get(header::ORIGIN)
                .is_none_or(|o| o == self.origin.as_str())
            && (!request.uri().path().starts_with("/api/")
                || headers
                    .get("x-mycleaner-session")
                    .is_some_and(|k| k == self.key.as_str()))
    }
}

pub(crate) async fn guard(
    State(session): State<WindowSession>,
    req: Request,
    next: Next,
) -> Response {
    if !session.accepts(&req) {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error": "Acceso reservado a la ventana de MyCleaner."})),
        )
            .into_response();
    }
    let _guard = if matches!(
        req.uri().path(),
        "/api/health-check/fix"
            | "/api/cleaner/clean"
            | "/api/disk/delete-files"
            | "/api/deep-clean/clean"
    ) {
        match session.cleaning.try_lock() {
            Ok(guard) => Some(guard),
            Err(_) => {
                return (
                    StatusCode::CONFLICT,
                    Json(serde_json::json!({"error":"Ya hay una limpieza en curso."})),
                )
                    .into_response()
            }
        }
    } else {
        None
    };
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'"
    ));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;

    #[test]
    fn api_requires_the_window_key_and_matching_authority_and_origin() {
        let session = WindowSession::new("127.0.0.1:9000".parse().unwrap(), "test-window".into());
        let mut req = Request::builder()
            .uri("/api/state")
            .header("host", "127.0.0.1:9000")
            .body(Body::empty())
            .unwrap();
        assert!(!session.accepts(&req));
        req.headers_mut().insert(
            "x-mycleaner-session",
            HeaderValue::from_static("test-window"),
        );
        assert!(session.accepts(&req));
        req.headers_mut()
            .insert("origin", HeaderValue::from_static("http://localhost:8000"));
        assert!(!session.accepts(&req));
        req.headers_mut().remove("origin");
        req.headers_mut()
            .insert("host", HeaderValue::from_static("localhost:8000"));
        assert!(!session.accepts(&req));
    }
}
