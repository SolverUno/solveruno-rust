use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A captcha task.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    /// Task id (UUID).
    pub id: String,
    /// Captcha type slug, for example `turnstile`.
    #[serde(rename = "type")]
    pub task_type: String,
    /// `queued`, `solving`, `ready` or `failed`.
    pub status: String,
    /// Present when the task is `ready`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solution: Option<Solution>,
    /// Present when the task is `failed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorDetail>,
    /// Creation time, RFC 3339.
    pub created_at: String,
    /// Finish time, RFC 3339, when ready or failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<String>,
    /// Charge in milli-cents (1 USD = 100000); absent until ready and for sandbox keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_milli_cents: Option<i64>,
    /// Charge as decimal USD text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<String>,
}

impl Task {
    /// True when the status is `ready`.
    pub fn is_ready(&self) -> bool {
        self.status == "ready"
    }

    /// True when the status is `failed`.
    pub fn is_failed(&self) -> bool {
        self.status == "failed"
    }
}

/// The solution of a ready task. Its fields depend on the captcha type (and a sandbox key
/// returns only `token`), so the raw object is kept and read through accessors.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Solution(Map<String, Value>);

impl Solution {
    fn str(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(Value::as_str)
    }

    fn string_map(&self, key: &str) -> Option<BTreeMap<String, String>> {
        let obj = self.0.get(key)?.as_object()?;
        Some(
            obj.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                .collect(),
        )
    }

    /// The raw solution object.
    pub fn raw(&self) -> &Map<String, Value> {
        &self.0
    }
    /// Token types, and every type in the sandbox.
    pub fn token(&self) -> Option<&str> {
        self.str("token")
    }
    /// User-Agent to reuse with the same proxy.
    pub fn user_agent(&self) -> Option<&str> {
        self.str("userAgent")
    }
    /// GeeTest v3.
    pub fn challenge(&self) -> Option<&str> {
        self.str("challenge")
    }
    /// GeeTest v3.
    pub fn validate(&self) -> Option<&str> {
        self.str("validate")
    }
    /// GeeTest v3.
    pub fn seccode(&self) -> Option<&str> {
        self.str("seccode")
    }
    /// GeeTest v4.
    pub fn captcha_id(&self) -> Option<&str> {
        self.str("captcha_id")
    }
    /// GeeTest v4.
    pub fn lot_number(&self) -> Option<&str> {
        self.str("lot_number")
    }
    /// GeeTest v4.
    pub fn pass_token(&self) -> Option<&str> {
        self.str("pass_token")
    }
    /// GeeTest v4.
    pub fn gen_time(&self) -> Option<&str> {
        self.str("gen_time")
    }
    /// GeeTest v4.
    pub fn captcha_output(&self) -> Option<&str> {
        self.str("captcha_output")
    }
    /// DataDome or AWS WAF cookie value.
    pub fn cookie(&self) -> Option<&str> {
        self.str("cookie")
    }
    /// Cookies by name (Cloudflare challenge, Akamai, Imperva, Kasada).
    pub fn cookies(&self) -> Option<BTreeMap<String, String>> {
        self.string_map("cookies")
    }
    /// Headers by name (Kasada).
    pub fn headers(&self) -> Option<BTreeMap<String, String>> {
        self.string_map("headers")
    }
    /// Image-to-text answer.
    pub fn text(&self) -> Option<&str> {
        self.str("text")
    }
}

/// One invalid parameter of a `VALIDATION_FAILED` error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldError {
    /// Parameter name.
    pub field: String,
    /// What is wrong with it.
    pub message: String,
}

/// Error details of a failed task.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorDetail {
    /// Stable error code.
    pub code: String,
    /// Human readable message; do not parse it.
    pub message: String,
    /// Link to the documentation of the code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs: Option<String>,
    /// Request id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    /// Invalid parameters, with `VALIDATION_FAILED`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldError>,
}

/// Account balance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    /// Available balance after open reservations; 1 USD = 100000.
    pub balance_milli_cents: i64,
    /// Same amount as decimal USD text.
    pub balance_usd: String,
    /// Always `USD`.
    pub currency: String,
}

/// Usage over a date range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// Echo of `from`.
    pub from: String,
    /// Echo of `to`.
    pub to: String,
    /// One row per group with activity.
    pub days: Vec<UsageRow>,
}

/// One usage row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRow {
    /// Date, absent with `groupBy=type` or `key`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Captcha type, absent with `groupBy=day` or `key`.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub task_type: Option<String>,
    /// API key id, only with `groupBy=key`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    /// Tasks that became ready.
    pub solved: i64,
    /// Failed tasks (not charged).
    pub failed: i64,
    /// Charge in milli-cents.
    pub cost_milli_cents: i64,
    /// Charge as decimal USD text.
    pub cost_usd: String,
}

/// Public plan list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPlans {
    /// The plans.
    pub plans: Vec<Plan>,
    /// Generation time, RFC 3339.
    pub generated_at: String,
}

/// A plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Plan id (UUID).
    pub id: String,
    /// Display name.
    pub name: String,
    /// `payg`, `subscription`, `unlimited` or `pack`.
    pub kind: String,
    /// `hourly`, `daily`, `weekly`, `monthly`, `yearly`, `lifetime` or none.
    pub period: Option<String>,
    /// List price in milli-cents.
    pub price_milli_cents: i64,
    /// List price as decimal USD text.
    pub price_usd: String,
    /// Discount, 0 to 100.
    pub discount_pct: i64,
    /// Final price in milli-cents.
    pub final_price_milli_cents: i64,
    /// Final price as decimal USD text.
    pub final_price_usd: String,
    /// Solves per minute (unlimited plans only).
    pub solves_per_minute: Option<i64>,
    /// Concurrent tasks; none means no plan limit.
    pub thread_limit: Option<i64>,
    /// Requests per second limit.
    pub rps_limit: Option<i64>,
    /// Daily solve limit.
    pub daily_solve_limit: Option<i64>,
    /// Included solves (packs; 0 otherwise).
    pub included_solves: i64,
    /// Allowed captcha types; none means all types.
    pub allowed_types: Option<Vec<String>>,
    /// Priority.
    pub priority: i64,
}
