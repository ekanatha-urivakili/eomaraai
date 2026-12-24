//! The JSON body of a request, with errors in the form of this API.
use crate::err::{ApiError, R, bad};
use axum::{
    extract::{FromRequest, Request},
    http::header,
};
use serde_json::Value;

pub struct Body(pub Value);
impl Body {
    pub fn str(&self, k: &str) -> String {
        self.0[k].as_str().unwrap_or_default().to_string()
    }
    pub fn list(&self, k: &str) -> Vec<String> {
        self.0[k]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect()
    }
    pub fn has(&self, k: &str) -> bool {
        self.0.get(k).is_some()
    }
}
impl<S: Send + Sync> FromRequest<S> for Body {
    type Rejection = ApiError;
    async fn from_request(req: Request, state: &S) -> R<Self> {
        // Only JSON: a form on another website cannot send that without asking this server first.
        let json = req
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|t| t.starts_with("application/json"));
        let bytes = axum::body::Bytes::from_request(req, state)
            .await
            .map_err(|_| ApiError::new(413, "The request is too large."))?;
        if bytes.is_empty() {
            return Ok(Self(Value::Object(Default::default())));
        }
        if !json {
            return Err(ApiError::new(415, "Send JSON."));
        }
        let v: Value =
            serde_json::from_slice(&bytes).map_err(|_| bad("The request is not valid JSON."))?;
        if !v.is_object() {
            return Err(bad("The request must be a JSON object."));
        }
        Ok(Self(v))
    }
}
