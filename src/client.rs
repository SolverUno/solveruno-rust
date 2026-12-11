use std::fmt;
use std::time::Duration;

use reqwest::header::{HeaderMap, ACCEPT, AUTHORIZATION, USER_AGENT};
use reqwest::{Method, Url};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::error::{codes, ApiError, Error, TaskFailed};
use crate::tasks::TaskRequest;
use crate::types::{Balance, PublicPlans, Task, Usage};

/// Production API address.
pub const DEFAULT_BASE_URL: &str = "https://api.solver.uno";

const ENV_KEY: &str = "SOLVER_UNO_KEY";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(130);
const DEFAULT_MAX_RETRIES: u32 = 3;
const MAX_RETRY_AFTER: u64 = 60;

/// Options of a single [`Client::solve`] call.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SolveOptions {
    /// Seconds the server keeps the request open, 1 to 120. Unset: the server default.
    pub wait: Option<u32>,
    /// Idempotency key, 1 to 128 printable ASCII characters. Unset: a random UUID per call.
    pub idempotency_key: Option<String>,
}

/// Verdict for [`Client::report_task`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// The site accepted the solution.
    Good,
    /// The site rejected the solution.
    Incorrect,
}

/// Builder for [`Client`].
#[derive(Clone)]
pub struct ClientBuilder {
    api_key: Option<String>,
    base_url: String,
    timeout: Duration,
    max_retries: u32,
    http: Option<reqwest::Client>,
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("api_key", &self.api_key.as_ref().map(|_| "***"))
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("max_retries", &self.max_retries)
            .finish_non_exhaustive()
    }
}

impl Default for ClientBuilder {
    fn default() -> Self {
        Self {
            api_key: None,
            base_url: DEFAULT_BASE_URL.to_owned(),
            timeout: DEFAULT_TIMEOUT,
            max_retries: DEFAULT_MAX_RETRIES,
            http: None,
        }
    }
}

impl ClientBuilder {
    /// API key. Without it, `SOLVER_UNO_KEY` is read.
    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    /// API address; `https://`, or `http://` only for localhost.
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into();
        self
    }

    /// Per-attempt timeout, connect plus full response. Default 130 s.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Retries after the first attempt. Default 3; 0 disables retries.
    pub fn max_retries(mut self, retries: u32) -> Self {
        self.max_retries = retries;
        self
    }

    /// Use your own reqwest client (proxies, custom TLS). The timeout above still applies.
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http = Some(client);
        self
    }

    /// Validates the configuration and creates the client.
    pub fn build(self) -> Result<Client, Error> {
        let api_key = self
            .api_key
            .map(|k| k.trim().to_owned())
            .filter(|k| !k.is_empty())
            .or_else(|| {
                std::env::var(ENV_KEY)
                    .ok()
                    .map(|k| k.trim().to_owned())
                    .filter(|k| !k.is_empty())
            })
            .ok_or_else(|| {
                Error::Config(format!(
                    "no API key: pass one to the builder or set {ENV_KEY}"
                ))
            })?;

        let base = Url::parse(self.base_url.trim_end_matches('/'))
            .map_err(|e| Error::Config(format!("invalid base URL: {e}")))?;
        let local = matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        match base.scheme() {
            "https" => {}
            "http" if local => {}
            _ => {
                return Err(Error::Config(
                    "base URL must use https:// (http:// is allowed only for localhost)".into(),
                ))
            }
        }

        let http = match self.http {
            Some(http) => http,
            None => reqwest::Client::builder()
                .build()
                .map_err(|e| Error::Config(format!("cannot create the HTTP client: {e}")))?,
        };

        Ok(Client {
            http,
            api_key,
            base,
            timeout: self.timeout,
            max_retries: self.max_retries,
        })
    }
}

/// Client for the solver.uno API. Cheap to clone, safe to share across tasks; connections
/// are reused.
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    api_key: String,
    base: Url,
    timeout: Duration,
    max_retries: u32,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("api_key", &"***")
            .field("base_url", &self.base_url())
            .field("timeout", &self.timeout)
            .field("max_retries", &self.max_retries)
            .finish_non_exhaustive()
    }
}

struct Call<'a> {
    method: Method,
    path: &'a [&'a str],
    query: Vec<(&'static str, String)>,
    body: Option<Value>,
    auth: bool,
    idempotency_key: Option<&'a str>,
}

impl<'a> Call<'a> {
    fn new(method: Method, path: &'a [&'a str]) -> Self {
        Self {
            method,
            path,
            query: Vec::new(),
            body: None,
            auth: true,
            idempotency_key: None,
        }
    }
}

impl Client {
    /// Client with the defaults and the key from `SOLVER_UNO_KEY`.
    pub fn new() -> Result<Self, Error> {
        Self::builder().build()
    }

    /// A [`ClientBuilder`] with the defaults.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// The API address in use, without a trailing slash.
    pub fn base_url(&self) -> &str {
        self.base.as_str().trim_end_matches('/')
    }

    /// Solves one captcha: `POST /v1/solve`. Returns the ready task; a failed task is
    /// [`Error::TaskFailed`].
    pub async fn solve(&self, req: &impl TaskRequest, opts: SolveOptions) -> Result<Task, Error> {
        let task_type = req.task_type();
        if task_type.trim().is_empty() {
            return Err(Error::Config("the task type must not be empty".into()));
        }
        let Value::Object(params) = req.to_params() else {
            return Err(Error::Config(
                "task parameters must be a JSON object".into(),
            ));
        };
        if let Some(wait) = opts.wait {
            if !(1..=120).contains(&wait) {
                return Err(Error::Config(
                    "wait must be between 1 and 120 seconds".into(),
                ));
            }
        }
        let key = match opts.idempotency_key {
            Some(k) => {
                if k.is_empty() || k.len() > 128 || !k.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
                    return Err(Error::Config(
                        "the idempotency key must be 1 to 128 printable ASCII characters".into(),
                    ));
                }
                k
            }
            None => uuid::Uuid::new_v4().to_string(),
        };

        let mut body = Map::new();
        body.insert("type".into(), Value::String(task_type.to_owned()));
        body.extend(
            params
                .into_iter()
                .filter(|(k, v)| k != "type" && !v.is_null()),
        );

        let mut call = Call::new(Method::POST, &["v1", "solve"]);
        call.body = Some(Value::Object(body));
        call.idempotency_key = Some(&key);
        if let Some(wait) = opts.wait {
            call.query.push(("wait", wait.to_string()));
        }

        let task: Task = self
            .json(call)
            .await
            .map_err(|e| e.with_idempotency_key(&key))?;
        if task.is_failed() {
            let (code, message) = task
                .error
                .as_ref()
                .map(|e| (e.code.clone(), e.message.clone()))
                .unwrap_or_else(|| (String::new(), "the task failed".into()));
            return Err(Error::TaskFailed(Box::new(TaskFailed {
                task,
                code,
                message,
                idempotency_key: Some(key),
            })));
        }
        Ok(task)
    }

    /// Reads a task in any status: `GET /v1/tasks/{id}`.
    pub async fn get_task(&self, id: &str) -> Result<Task, Error> {
        self.json(Call::new(Method::GET, &["v1", "tasks", id]))
            .await
    }

    /// Reports whether the site accepted a solution: `POST /v1/tasks/{id}/report`.
    pub async fn report_task(&self, id: &str, verdict: Verdict) -> Result<(), Error> {
        let path = ["v1", "tasks", id, "report"];
        let mut call = Call::new(Method::POST, &path);
        call.body = Some(serde_json::json!({ "verdict": verdict }));
        self.send(call).await.map(|_| ())
    }

    /// Account balance: `GET /v1/balance`.
    pub async fn get_balance(&self) -> Result<Balance, Error> {
        self.json(Call::new(Method::GET, &["v1", "balance"])).await
    }

    /// Usage for an inclusive UTC date range (`YYYY-MM-DD`, at most 90 days): `GET /v1/usage`.
    /// `group_by` is `day`, `type` or `key`.
    pub async fn get_usage(
        &self,
        from: &str,
        to: &str,
        group_by: Option<&str>,
    ) -> Result<Usage, Error> {
        let mut call = Call::new(Method::GET, &["v1", "usage"]);
        call.query.push(("from", from.to_owned()));
        call.query.push(("to", to.to_owned()));
        if let Some(g) = group_by {
            call.query.push(("groupBy", g.to_owned()));
        }
        self.json(call).await
    }

    /// Public plan list: `GET /v1/public/plans`. Sent without the API key.
    pub async fn get_public_plans(&self) -> Result<PublicPlans, Error> {
        let mut call = Call::new(Method::GET, &["v1", "public", "plans"]);
        call.auth = false;
        self.json(call).await
    }

    async fn json<T: DeserializeOwned>(&self, call: Call<'_>) -> Result<T, Error> {
        let text = self.send(call).await?;
        serde_json::from_str(&text).map_err(|e| Error::Decode(e.to_string()))
    }

    async fn send(&self, call: Call<'_>) -> Result<String, Error> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|_| Error::Config("base URL cannot carry a path".into()))?
            .pop_if_empty()
            .extend(call.path);
        if !call.query.is_empty() {
            url.query_pairs_mut().extend_pairs(&call.query);
        }

        let mut retry = 0;
        loop {
            let err = match self.attempt(&call, url.clone()).await {
                Ok(text) => return Ok(text),
                Err(e) => e,
            };
            if retry >= self.max_retries {
                return Err(err);
            }
            let Some(delay) = retry_delay(&err, retry) else {
                return Err(err);
            };
            tokio::time::sleep(delay).await;
            retry += 1;
        }
    }

    async fn attempt(&self, call: &Call<'_>, url: Url) -> Result<String, Error> {
        let mut rb = self
            .http
            .request(call.method.clone(), url)
            .timeout(self.timeout)
            .header(ACCEPT, "application/json")
            .header(
                USER_AGENT,
                concat!("solveruno-rust/", env!("CARGO_PKG_VERSION")),
            );
        if call.auth {
            rb = rb.header(AUTHORIZATION, format!("Bearer {}", self.api_key));
        }
        if let Some(key) = call.idempotency_key {
            rb = rb.header("Idempotency-Key", key);
        }
        if let Some(body) = &call.body {
            rb = rb.json(body);
        }

        let resp = rb.send().await.map_err(network)?;
        let status = resp.status();
        let headers = resp.headers().clone();
        let text = resp.text().await.map_err(network)?;
        if status.is_success() {
            return Ok(text);
        }
        Err(Error::Api(ApiError::from_response(
            status.as_u16(),
            &text,
            header(&headers, "x-request-id").map(str::to_owned),
            header(&headers, "retry-after").and_then(|v| v.trim().parse().ok()),
        )))
    }
}

fn header<'h>(headers: &'h HeaderMap, name: &str) -> Option<&'h str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

fn network(source: reqwest::Error) -> Error {
    Error::Network {
        timeout: source.is_timeout(),
        source,
        idempotency_key: None,
    }
}

/// Delay before retry number `n` (0-based), or `None` when the error must not be retried.
fn retry_delay(err: &Error, n: u32) -> Option<Duration> {
    let backoff = 2u64.pow(n.min(4));
    let base = match err {
        Error::Network { .. } => backoff,
        Error::Api(e) => {
            let retryable = match e.status {
                429 => e.code.as_deref() != Some(codes::DAILY_LIMIT_REACHED),
                500 | 502 | 503 | 504 => true,
                _ => false,
            };
            if !retryable {
                return None;
            }
            match e.retry_after {
                Some(s) if s > MAX_RETRY_AFTER => return None,
                Some(s) => s,
                None => backoff,
            }
        }
        _ => return None,
    };
    // Jitter: up to the current wait again.
    Some(Duration::from_secs_f64(
        base as f64 * (1.0 + fastrand::f64()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(status: u16, code: Option<&str>, retry_after: Option<u64>) -> Error {
        let mut e = ApiError::from_response(status, "", None, retry_after);
        e.code = code.map(str::to_owned);
        Error::Api(e)
    }

    #[test]
    fn retry_policy() {
        assert!(retry_delay(&api(429, Some("RATE_LIMITED"), None), 0).is_some());
        assert!(retry_delay(&api(429, Some("DAILY_LIMIT_REACHED"), Some(1)), 0).is_none());
        assert!(retry_delay(&api(503, None, Some(61)), 0).is_none());
        assert_eq!(
            retry_delay(&api(503, None, Some(0)), 0),
            Some(Duration::ZERO)
        );
        for status in [400, 401, 402, 403, 404, 409] {
            assert!(retry_delay(&api(status, None, None), 0).is_none());
        }
        for (n, base) in [(0, 1.0), (1, 2.0), (2, 4.0), (3, 8.0), (4, 16.0), (9, 16.0)] {
            let d = retry_delay(&api(500, None, None), n).unwrap().as_secs_f64();
            assert!((base..=2.0 * base).contains(&d), "retry {n}: {d}");
        }
    }
}
