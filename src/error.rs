use std::fmt;

use serde::Deserialize;
use serde_json::Value;

use crate::types::{FieldError, Task};

/// Stable error codes returned by the API. The `code` fields stay plain strings, so new codes
/// never break decoding.
pub mod codes {
    #![allow(missing_docs)]
    pub const KEY_INVALID: &str = "KEY_INVALID";
    pub const KEY_REVOKED: &str = "KEY_REVOKED";
    pub const KEY_EXPIRED: &str = "KEY_EXPIRED";
    pub const IP_NOT_ALLOWED: &str = "IP_NOT_ALLOWED";
    pub const SCOPE_MISSING: &str = "SCOPE_MISSING";
    pub const RATE_LIMITED: &str = "RATE_LIMITED";
    pub const DAILY_LIMIT_REACHED: &str = "DAILY_LIMIT_REACHED";
    pub const BUDGET_EXCEEDED: &str = "BUDGET_EXCEEDED";
    pub const BALANCE_INSUFFICIENT: &str = "BALANCE_INSUFFICIENT";
    pub const TYPE_DISABLED: &str = "TYPE_DISABLED";
    pub const NO_PROVIDER: &str = "NO_PROVIDER";
    pub const VALIDATION_FAILED: &str = "VALIDATION_FAILED";
    pub const TASK_NOT_FOUND: &str = "TASK_NOT_FOUND";
    pub const TASK_TIMEOUT: &str = "TASK_TIMEOUT";
    pub const MAINTENANCE: &str = "MAINTENANCE";
    pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";
}

/// Everything that can go wrong in a call.
// Api carries the error by value so callers can match and move it without unboxing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum Error {
    /// Bad configuration or argument, detected before any request was sent.
    Config(String),
    /// The API answered with a non-2xx status.
    Api(ApiError),
    /// `solve` got a finished task with status `failed` (nothing is charged).
    TaskFailed(Box<TaskFailed>),
    /// DNS, connect, TLS, reset or timeout.
    Network {
        /// The underlying transport error.
        source: reqwest::Error,
        /// True when the per-attempt timeout expired.
        timeout: bool,
        /// The idempotency key of the `solve` call, if this came from `solve`.
        idempotency_key: Option<String>,
    },
    /// A 2xx body that is not valid JSON or not the expected shape.
    Decode(String),
}

impl Error {
    /// The idempotency key used by the failed `solve` call, so it can be repeated later.
    pub fn idempotency_key(&self) -> Option<&str> {
        match self {
            Error::Api(e) => e.idempotency_key.as_deref(),
            Error::TaskFailed(t) => t.idempotency_key.as_deref(),
            Error::Network {
                idempotency_key, ..
            } => idempotency_key.as_deref(),
            _ => None,
        }
    }

    pub(crate) fn with_idempotency_key(mut self, key: &str) -> Self {
        match &mut self {
            Error::Api(e) => e.idempotency_key = Some(key.to_owned()),
            Error::TaskFailed(t) => t.idempotency_key = Some(key.to_owned()),
            Error::Network {
                idempotency_key, ..
            } => *idempotency_key = Some(key.to_owned()),
            _ => {}
        }
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Config(msg) => write!(f, "configuration error: {msg}"),
            Error::Api(e) => e.fmt(f),
            Error::TaskFailed(t) => t.fmt(f),
            Error::Network {
                source, timeout, ..
            } => {
                if *timeout {
                    write!(f, "network error (timeout): {source}")
                } else {
                    write!(f, "network error: {source}")
                }
            }
            Error::Decode(msg) => write!(f, "unexpected response: {msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Network { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Class of an [`ApiError`], decided by the HTTP status.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// 400, `VALIDATION_FAILED`.
    Validation,
    /// 401, `KEY_INVALID`, `KEY_REVOKED`, `KEY_EXPIRED`.
    Authentication,
    /// 402, `BALANCE_INSUFFICIENT`, `BUDGET_EXCEEDED`.
    InsufficientFunds,
    /// 403, `IP_NOT_ALLOWED`, `SCOPE_MISSING`, `TYPE_DISABLED`.
    PermissionDenied,
    /// 404, `TASK_NOT_FOUND`.
    NotFound,
    /// 429, `RATE_LIMITED`, `DAILY_LIMIT_REACHED`.
    RateLimited,
    /// Any 5xx.
    Server,
    /// Any other non-2xx status.
    Other,
}

/// A non-2xx answer from the API.
#[derive(Debug, Clone)]
pub struct ApiError {
    /// HTTP status.
    pub status: u16,
    /// Error code from the envelope, `None` when the body had none.
    pub code: Option<String>,
    /// Human readable message; do not parse it.
    pub message: String,
    /// Request id from the body or the `X-Request-Id` header.
    pub request_id: Option<String>,
    /// Link to the documentation of the code.
    pub docs: Option<String>,
    /// Invalid parameters, with `VALIDATION_FAILED`.
    pub fields: Vec<FieldError>,
    /// `Retry-After` in seconds.
    pub retry_after: Option<u64>,
    /// The body: parsed JSON, or a JSON string holding the raw text when it was not JSON.
    pub body: Value,
    /// The idempotency key of the `solve` call, if this came from `solve`.
    pub idempotency_key: Option<String>,
}

#[derive(Deserialize)]
struct Envelope {
    error: EnvelopeError,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum EnvelopeError {
    Detail {
        code: String,
        message: String,
        docs: Option<String>,
        #[serde(rename = "requestId")]
        request_id: Option<String>,
        #[serde(default)]
        fields: Vec<FieldError>,
    },
    Text(String),
}

impl ApiError {
    pub(crate) fn from_response(
        status: u16,
        text: &str,
        request_id: Option<String>,
        retry_after: Option<u64>,
    ) -> Self {
        let body: Value =
            serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()));
        let mut err = ApiError {
            status,
            code: None,
            message: reqwest::StatusCode::from_u16(status)
                .ok()
                .and_then(|s| s.canonical_reason())
                .unwrap_or("HTTP error")
                .to_owned(),
            request_id,
            docs: None,
            fields: Vec::new(),
            retry_after,
            body,
            idempotency_key: None,
        };
        match serde_json::from_value::<Envelope>(err.body.clone()).map(|e| e.error) {
            Ok(EnvelopeError::Detail {
                code,
                message,
                docs,
                request_id,
                fields,
            }) => {
                err.code = Some(code);
                err.message = message;
                err.docs = docs;
                err.fields = fields;
                if request_id.is_some() {
                    err.request_id = request_id;
                }
            }
            Ok(EnvelopeError::Text(message)) => err.message = message,
            Err(_) => {}
        }
        err
    }

    /// The class of this error, by HTTP status.
    pub fn kind(&self) -> ErrorKind {
        match self.status {
            400 => ErrorKind::Validation,
            401 => ErrorKind::Authentication,
            402 => ErrorKind::InsufficientFunds,
            403 => ErrorKind::PermissionDenied,
            404 => ErrorKind::NotFound,
            429 => ErrorKind::RateLimited,
            500..=599 => ErrorKind::Server,
            _ => ErrorKind::Other,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.status)?;
        if let Some(code) = &self.code {
            write!(f, " {code}")?;
        }
        write!(f, ": {}", self.message)?;
        if let Some(id) = &self.request_id {
            write!(f, " (request {id})")?;
        }
        Ok(())
    }
}

impl std::error::Error for ApiError {}

/// A task that finished with status `failed`.
#[derive(Debug, Clone)]
pub struct TaskFailed {
    /// The whole task.
    pub task: Task,
    /// The task's error code, typically `TASK_TIMEOUT` or `NO_PROVIDER`.
    pub code: String,
    /// Human readable message.
    pub message: String,
    /// The idempotency key of the `solve` call.
    pub idempotency_key: Option<String>,
}

impl fmt::Display for TaskFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "task {} failed: {}: {}",
            self.task.id, self.code, self.message
        )
    }
}
