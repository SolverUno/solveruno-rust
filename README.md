# solver.uno Rust SDK

Solve reCAPTCHA, hCaptcha, Turnstile, GeeTest and 12 more captcha types with one request.

[![CI](https://github.com/SolverUno/solveruno-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/SolverUno/solveruno-rust/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-94DB08.svg)](LICENSE)
[![Rust 1.83+](https://img.shields.io/badge/rust-1.83%2B-orange.svg)](https://www.rust-lang.org)

## What is solver.uno

[solver.uno](https://solver.uno) is a captcha solving API. One request solves one captcha: `POST /v1/solve` keeps
the connection open until the task is finished (up to 120 seconds), so there is no polling. You pay per solved task
from a prepaid balance; failed and timed-out tasks cost nothing, and `uno_test_` sandbox keys are free.

## Install

```bash
cargo add solveruno --git https://github.com/SolverUno/solveruno-rust --tag v0.1.0
```

Requires Rust 1.83 or newer and a Tokio runtime. HTTP goes through `reqwest` with `rustls` (no OpenSSL).
A release on crates.io is planned; until then install from this repository.

## Quick start (sandbox)

```bash
export SOLVER_UNO_KEY=uno_test_...          # PowerShell: $env:SOLVER_UNO_KEY = "uno_test_..."
```

```rust
use solveruno::{tasks::Turnstile, Client, SolveOptions};

#[tokio::main]
async fn main() -> Result<(), solveruno::Error> {
    let client = Client::new()?; // reads SOLVER_UNO_KEY
    let request = Turnstile::new("https://example.com/login", "0x4AAAAAAAXXXXXXXXXXXXXX");
    let task = client.solve(&request, SolveOptions::default()).await?;
    println!("{}", task.solution.as_ref().and_then(|s| s.token()).unwrap_or_default());
    Ok(())
}
```

A sandbox key is validated like a live key but never reaches a solver: after about a second it returns a `ready`
task with a placeholder `token` starting with `uno_test_`, for every captcha type, and costs nothing. Switch to a
`uno_live_` key to solve for real; nothing else changes. The same program is in
[`examples/quickstart.rs`](examples/quickstart.rs) (`cargo run --example quickstart`), and there is one example per
captcha type in [`examples/`](examples).

## Usage

Configure the client with the builder (every setting is optional; the key falls back to `SOLVER_UNO_KEY`):

```rust
use std::time::Duration;

let client = solveruno::Client::builder()
    .api_key("uno_live_...")
    .timeout(Duration::from_secs(130))
    .max_retries(3)
    .build()?;
```

`Client` is cheap to clone and safe to share across tasks; connections are reused.

**Raw form.** Any type and parameters, as on the wire:

```rust
use serde_json::json;
use solveruno::RawTask;

let request = RawTask::new("turnstile", json!({
    "websiteURL": "https://example.com/login",
    "websiteKey": "0x4AAAAAAAXXXXXXXXXXXXXX",
}));
let task = client.solve(&request, SolveOptions::default()).await?;
```

**`wait` and the idempotency key.** `wait` (1 to 120 seconds) limits how long the server keeps the request open. Every
`solve` call sends an `Idempotency-Key`; pass your own to tie a solve to your order or job, so a repeated call
reattaches to the same task instead of paying twice:

```rust
let opts = SolveOptions {
    wait: Some(60),
    idempotency_key: Some("order-42".into()),
};
let task = client.solve(&request, opts).await?;
```

**Reading the solution.** The fields depend on the type, so `Solution` offers accessors and the raw JSON:

```rust
if let Some(solution) = &task.solution {
    let token = solution.token();           // reCAPTCHA, hCaptcha, Turnstile, FunCaptcha, MTCaptcha
    let cookies = solution.cookies();       // Cloudflare challenge, Akamai, Imperva: BTreeMap<String, String>
    let user_agent = solution.user_agent(); // reuse it with the same proxy
    let everything = solution.raw();        // serde_json::Map
}
```

**Tasks, reports and the account:**

```rust
use solveruno::Verdict;

let task = client.get_task("0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d20").await?; // any status, no error for failed
client.report_task(&task.id, Verdict::Incorrect).await?;                     // the site rejected the token

let balance = client.get_balance().await?;
println!("{} USD", balance.balance_usd);

let usage = client.get_usage("2026-11-01", "2026-11-30", Some("type")).await?; // groupBy: day, type or key
for row in &usage.days {
    println!("{:?}: {} solved, {} USD", row.task_type, row.solved, row.cost_usd);
}

let plans = client.get_public_plans().await?; // sent without the key
```

Money is kept as integer milli-cents (1 USD = 100000) plus the decimal USD string; never as floating point.

## Captcha types

| Type | Builder | Required parameters | Docs |
|---|---|---|---|
| `recaptcha-v2` | `RecaptchaV2` | `websiteURL`, `websiteKey` | [recaptcha-v2](https://solver.uno/en/captcha/recaptcha-v2) |
| `recaptcha-v3` | `RecaptchaV3` | `websiteURL`, `websiteKey`, `pageAction` | [recaptcha-v3](https://solver.uno/en/captcha/recaptcha-v3) |
| `recaptcha-mobile` (soon) | `RecaptchaMobile` | `appPackageName`, `appKey`, `appAction` | [recaptcha-mobile](https://solver.uno/en/captcha/recaptcha-mobile) |
| `hcaptcha` | `Hcaptcha` | `websiteURL`, `websiteKey` | [hcaptcha](https://solver.uno/en/captcha/hcaptcha) |
| `turnstile` | `Turnstile` | `websiteURL`, `websiteKey` | [turnstile](https://solver.uno/en/captcha/turnstile) |
| `geetest-v3` | `GeetestV3` | `websiteURL`, `gt`, `challenge` | [geetest-v3](https://solver.uno/en/captcha/geetest-v3) |
| `geetest-v4` | `GeetestV4` | `websiteURL`, `captchaId` | [geetest-v4](https://solver.uno/en/captcha/geetest-v4) |
| `funcaptcha` | `Funcaptcha` | `websiteURL`, `websitePublicKey` | [funcaptcha](https://solver.uno/en/captcha/funcaptcha) |
| `datadome` | `Datadome` | `websiteURL`, `captchaUrl`, `proxy`, `userAgent` | [datadome](https://solver.uno/en/captcha/datadome) |
| `cloudflare-challenge` | `CloudflareChallenge` | `websiteURL`, `proxy`, `userAgent` | [cloudflare-challenge](https://solver.uno/en/captcha/cloudflare-challenge) |
| `aws-waf` | `AwsWaf` | `websiteURL`, `websiteKey`, `iv`, `context` | [aws-waf](https://solver.uno/en/captcha/aws-waf) |
| `mtcaptcha` | `Mtcaptcha` | `websiteURL`, `websiteKey` | [mtcaptcha](https://solver.uno/en/captcha/mtcaptcha) |
| `akamai` (soon) | `Akamai` | `websiteURL`, `proxy`, `userAgent` | [akamai](https://solver.uno/en/captcha/akamai) |
| `imperva` (soon) | `Imperva` | `websiteURL`, `scriptUrl`, `cookies`, `proxy` | [imperva](https://solver.uno/en/captcha/imperva) |
| `kasada` (soon) | `Kasada` | `websiteURL`, `proxy`, `userAgent` | [kasada](https://solver.uno/en/captcha/kasada) |
| `image-to-text` | `ImageToText` | `body` (Base64 image; or `ImageToText::from_bytes`) | [image-to-text](https://solver.uno/en/captcha/image-to-text) |

Builders live in `solveruno::tasks`; required parameters go to `new(...)` in the order above, optional ones are set
with `with_<field>(...)` (for example `Turnstile::new(url, key).with_action("login")`). Types marked "soon" are not
enabled yet: the API answers `TYPE_DISABLED` (403) until they open, and the builders are ready for that day.

Pages on the website that are not separate API types:

| Page | Send as |
|---|---|
| [reCAPTCHA Enterprise](https://solver.uno/en/captcha/recaptcha-enterprise) | `RecaptchaV2` or `RecaptchaV3` with `.with_is_enterprise(true)` |
| [hCaptcha Enterprise](https://solver.uno/en/captcha/hcaptcha-enterprise) | `Hcaptcha` with `.with_is_enterprise(true)` |
| [Cloudflare WAF](https://solver.uno/en/captcha/cloudflare-waf) | `CloudflareChallenge` with `.with_variant("waf")` |
| [Cloudflare interstitial](https://solver.uno/en/captcha/cloudflare-interstitial) | `CloudflareChallenge` with `.with_variant("interstitial")` |
| [Cloudflare UAM](https://solver.uno/en/captcha/cloudflare-uam) | `CloudflareChallenge` with `.with_variant("uam")` |
| [Cloudflare JS challenge](https://solver.uno/en/captcha/cloudflare-js-challenge) | `CloudflareChallenge` with `.with_variant("js")` |

## Errors

Every method returns `Result<_, solveruno::Error>`. API errors are classified by HTTP status with
`ApiError::kind()`, so a new error code still lands in the right class; the `code` string is kept as sent.

| Variant / kind | When | Codes |
|---|---|---|
| `Error::Config` | missing key, bad base URL, bad `wait` or idempotency key; nothing was sent | |
| `Error::Api` + `ErrorKind::Validation` | 400 | `VALIDATION_FAILED` (`fields` says which parameter) |
| `Error::Api` + `ErrorKind::Authentication` | 401 | `KEY_INVALID`, `KEY_REVOKED`, `KEY_EXPIRED` |
| `Error::Api` + `ErrorKind::InsufficientFunds` | 402 | `BALANCE_INSUFFICIENT`, `BUDGET_EXCEEDED` |
| `Error::Api` + `ErrorKind::PermissionDenied` | 403 | `IP_NOT_ALLOWED`, `SCOPE_MISSING`, `TYPE_DISABLED` |
| `Error::Api` + `ErrorKind::NotFound` | 404 | `TASK_NOT_FOUND` |
| `Error::Api` + `ErrorKind::RateLimited` | 429 | `RATE_LIMITED`, `DAILY_LIMIT_REACHED` |
| `Error::Api` + `ErrorKind::Server` | any 5xx | `INTERNAL_ERROR`, `NO_PROVIDER`, `MAINTENANCE` |
| `Error::Api` + `ErrorKind::Other` | any other non-2xx status | |
| `Error::TaskFailed` | `solve` finished with status `failed` (not charged) | `TASK_TIMEOUT`, `NO_PROVIDER` |
| `Error::Network` | DNS, connect, TLS, reset or timeout (`timeout: true`) | |
| `Error::Decode` | a 2xx body that is not the expected JSON | |

`ApiError` carries `status`, `code`, `message`, `request_id`, `docs`, `fields`, `retry_after` and `body`. The key never
appears in errors or `Debug` output. Constants for every code are in `solveruno::codes`.

```rust
use solveruno::{Error, ErrorKind};

match client.solve(&request, SolveOptions::default()).await {
    Ok(task) => println!("{:?}", task.solution),
    Err(Error::Api(e)) if e.kind() == ErrorKind::Authentication => eprintln!("key rejected: {}", e.message),
    Err(Error::Api(e)) if e.kind() == ErrorKind::Validation => {
        for f in &e.fields {
            eprintln!("parameter {}: {}", f.field, f.message);
        }
    }
    Err(Error::Api(e)) if e.kind() == ErrorKind::InsufficientFunds => eprintln!("top up the balance ({e})"),
    Err(Error::TaskFailed(t)) => eprintln!("not solved, not charged: {}", t.code),
    Err(e @ Error::Network { .. }) => eprintln!("network problem, retry later with key {:?}: {e}", e.idempotency_key()),
    Err(e) => eprintln!("{e}"),
}
```

## Retries and timeouts

The client retries network errors, 429 `RATE_LIMITED`, and 500, 502, 503 and 504, up to `max_retries` times
(default 3, so at most four attempts). The wait before retry `n` is `Retry-After` when the server sends it, otherwise
1, 2, 4, 8, 16 seconds, plus random jitter of up to the same amount. A `Retry-After` above 60 seconds is not waited
out: the error is returned with `retry_after` set. `DAILY_LIMIT_REACHED` is never retried (it lasts until midnight
UTC), and neither are other 4xx answers or failed tasks.

Each attempt has a 130 second timeout (connect plus full response), sized for `wait` = 120 plus margin. All attempts
of one `solve` call send the same idempotency key, so a retry never pays twice; the key is exposed on the error
(`err.idempotency_key()`) so you can repeat the call later and reattach to the same task (the server remembers a key
for 24 hours). Disable retries with `.max_retries(0)`; shorten the timeout with `.timeout(...)`.

## Links

- Website: https://solver.uno
- Documentation: https://solver.uno/en/docs
- API reference: https://solver.uno/en/docs/api
- OpenAPI: https://solver.uno/openapi.json
- Errors: https://solver.uno/en/docs/errors
- llms.txt: https://solver.uno/llms.txt
- llms-full.txt: https://solver.uno/llms-full.txt
- agents.md: https://solver.uno/agents.md
- Telegram: https://t.me/solveruno
- Pricing: https://solver.uno/en/pricing

## License

MIT, see [LICENSE](LICENSE).
