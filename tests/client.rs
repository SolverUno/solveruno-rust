//! Client behaviour against a local mock server. Never reaches the live API.

use std::time::{Duration, Instant};

use serde_json::{json, Value};
use solveruno::tasks::Turnstile;
use solveruno::{Client, ClientBuilder, Error, ErrorKind, RawTask, SolveOptions, Verdict};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const KEY: &str = "uno_test_example";

fn task_ready() -> Value {
    json!({"id": "0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d20", "type": "turnstile", "status": "ready",
        "solution": {"token": "uno_test_9f2c41d07a8e4b6c93d15e0a7b2c8f64"}, "createdAt": "2026-11-04T12:00:00Z",
        "finishedAt": "2026-11-04T12:00:01Z", "futureField": true})
}

fn task_failed() -> Value {
    json!({"id": "0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d21", "type": "turnstile", "status": "failed",
        "error": {"code": "TASK_TIMEOUT", "message": "The task could not be solved in time.",
            "docs": "https://solver.uno/en/docs/errors#task_timeout", "requestId": "req_test_2"},
        "createdAt": "2026-11-04T12:00:00Z", "finishedAt": "2026-11-04T12:02:00Z"})
}

fn envelope(status: u16, code: &str, message: &str, request_id: &str) -> ResponseTemplate {
    ResponseTemplate::new(status)
        .insert_header("X-Request-Id", request_id)
        .set_body_json(json!({"error": {"code": code, "message": message,
            "docs": format!("https://solver.uno/en/docs/errors#{}", code.to_lowercase()),
            "requestId": request_id}}))
}

fn builder(server: &MockServer) -> ClientBuilder {
    Client::builder().api_key(KEY).base_url(server.uri())
}

fn turnstile() -> Turnstile {
    Turnstile::new("https://example.com/login", "0x4AAAAAAAXXXXXXXXXXXXXX")
}

async fn requests(server: &MockServer) -> Vec<Request> {
    server.received_requests().await.unwrap_or_default()
}

fn header<'r>(req: &'r Request, name: &str) -> Option<&'r str> {
    req.headers.get(name).and_then(|v| v.to_str().ok())
}

fn api_error(err: Error) -> solveruno::ApiError {
    match err {
        Error::Api(e) => e,
        other => panic!("expected an API error, got {other:?}"),
    }
}

#[tokio::test]
async fn solve_success() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/solve"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_ready()))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let task = client
        .solve(&turnstile(), SolveOptions::default())
        .await
        .unwrap();
    assert_eq!(task.status, "ready");
    assert_eq!(
        task.solution.as_ref().and_then(|s| s.token()),
        Some("uno_test_9f2c41d07a8e4b6c93d15e0a7b2c8f64")
    );

    let reqs = requests(&server).await;
    assert_eq!(reqs.len(), 1);
    let req = &reqs[0];
    assert_eq!(req.method.as_str(), "POST");
    assert_eq!(req.url.path(), "/v1/solve");
    assert_eq!(req.url.query(), None);
    assert_eq!(
        header(req, "authorization"),
        Some("Bearer uno_test_example")
    );
    assert_eq!(header(req, "user-agent"), Some("solveruno-rust/0.1.0"));
    assert_eq!(header(req, "content-type"), Some("application/json"));
    assert_eq!(header(req, "accept"), Some("application/json"));
    let key = header(req, "idempotency-key").unwrap();
    assert_eq!(uuid::Uuid::parse_str(key).unwrap().get_version_num(), 4);
    assert_eq!(
        std::str::from_utf8(&req.body).unwrap(),
        r#"{"type":"turnstile","websiteURL":"https://example.com/login","websiteKey":"0x4AAAAAAAXXXXXXXXXXXXXX"}"#
    );

    let opts = SolveOptions {
        wait: Some(30),
        ..SolveOptions::default()
    };
    client.solve(&turnstile(), opts).await.unwrap();
    assert_eq!(requests(&server).await[1].url.query(), Some("wait=30"));
}

#[tokio::test]
async fn solve_task_failed() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/solve"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_failed()))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let err = client
        .solve(&turnstile(), SolveOptions::default())
        .await
        .unwrap_err();
    let Error::TaskFailed(failed) = err else {
        panic!("expected TaskFailed, got {err:?}");
    };
    assert_eq!(failed.code, "TASK_TIMEOUT");
    assert_eq!(failed.task.id, "0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d21");
    assert!(failed.idempotency_key.is_some());
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn auth_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(envelope(
            401,
            "KEY_INVALID",
            "The API key is not valid.",
            "req_test_1",
        ))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let err = client
        .solve(&turnstile(), SolveOptions::default())
        .await
        .unwrap_err();
    let text = format!("{err} {err:?} {client:?}");
    assert!(!text.contains(KEY), "key leaked: {text}");
    assert!(err.idempotency_key().is_some());
    let e = api_error(err);
    assert_eq!(e.kind(), ErrorKind::Authentication);
    assert_eq!(e.status, 401);
    assert_eq!(e.code.as_deref(), Some("KEY_INVALID"));
    assert_eq!(e.request_id.as_deref(), Some("req_test_1"));
    assert_eq!(
        e.docs.as_deref(),
        Some("https://solver.uno/en/docs/errors#key_invalid")
    );
    assert_eq!(e.body["error"]["code"], "KEY_INVALID");
    assert_eq!(
        e.to_string(),
        "401 KEY_INVALID: The API key is not valid. (request req_test_1)"
    );
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn validation_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"error": {
            "code": "VALIDATION_FAILED", "message": "Invalid parameters.",
            "docs": "https://solver.uno/en/docs/errors#validation_failed", "requestId": "req_test_3",
            "fields": [{"field": "websiteKey", "message": "is required"}]}})))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let e = api_error(
        client
            .solve(&turnstile(), SolveOptions::default())
            .await
            .unwrap_err(),
    );
    assert_eq!(e.kind(), ErrorKind::Validation);
    assert_eq!(e.fields.len(), 1);
    assert_eq!(e.fields[0].field, "websiteKey");
    assert_eq!(e.fields[0].message, "is required");
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn balance_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(envelope(
            402,
            "BALANCE_INSUFFICIENT",
            "The balance is empty.",
            "req_test_4",
        ))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let e = api_error(
        client
            .solve(&turnstile(), SolveOptions::default())
            .await
            .unwrap_err(),
    );
    assert_eq!(e.kind(), ErrorKind::InsufficientFunds);
    assert_eq!(e.code.as_deref(), Some("BALANCE_INSUFFICIENT"));
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn rate_limit_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            envelope(429, "RATE_LIMITED", "Slow down.", "req_test_5")
                .insert_header("Retry-After", "1"),
        )
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_ready()))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let started = Instant::now();
    let task = client
        .solve(&turnstile(), SolveOptions::default())
        .await
        .unwrap();
    assert!(started.elapsed() >= Duration::from_secs(1));
    assert!(task.is_ready());
    let reqs = requests(&server).await;
    assert_eq!(reqs.len(), 2);
    assert_eq!(
        header(&reqs[0], "idempotency-key"),
        header(&reqs[1], "idempotency-key")
    );
}

#[tokio::test]
async fn daily_limit_not_retried() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            envelope(
                429,
                "DAILY_LIMIT_REACHED",
                "Daily limit reached.",
                "req_test_6",
            )
            .insert_header("Retry-After", "1"),
        )
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let e = api_error(
        client
            .solve(&turnstile(), SolveOptions::default())
            .await
            .unwrap_err(),
    );
    assert_eq!(e.kind(), ErrorKind::RateLimited);
    assert_eq!(e.code.as_deref(), Some("DAILY_LIMIT_REACHED"));
    assert_eq!(e.retry_after, Some(1));
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn server_error_exhausted() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(envelope(
            500,
            "INTERNAL_ERROR",
            "Internal error.",
            "req_test_7",
        ))
        .mount(&server)
        .await;
    let client = builder(&server).max_retries(2).build().unwrap();

    let e = api_error(
        client
            .solve(&turnstile(), SolveOptions::default())
            .await
            .unwrap_err(),
    );
    assert_eq!(e.kind(), ErrorKind::Server);
    assert_eq!(requests(&server).await.len(), 3);
}

#[tokio::test]
async fn timeout() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(task_ready())
                .set_delay(Duration::from_secs(2)),
        )
        .mount(&server)
        .await;
    let client = builder(&server)
        .timeout(Duration::from_millis(500))
        .max_retries(0)
        .build()
        .unwrap();

    let started = Instant::now();
    let err = client
        .solve(&turnstile(), SolveOptions::default())
        .await
        .unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(
        matches!(
            err,
            Error::Network {
                timeout: true,
                idempotency_key: Some(_),
                ..
            }
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn idempotency_key_reuse() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            envelope(503, "NO_PROVIDER", "No provider.", "req_test_8")
                .insert_header("Retry-After", "0"),
        )
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_ready()))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    client
        .solve(&turnstile(), SolveOptions::default())
        .await
        .unwrap();
    client
        .solve(&turnstile(), SolveOptions::default())
        .await
        .unwrap();
    let opts = SolveOptions {
        idempotency_key: Some("order-42".into()),
        ..SolveOptions::default()
    };
    client.solve(&turnstile(), opts).await.unwrap();

    let reqs = requests(&server).await;
    assert_eq!(reqs.len(), 4);
    let keys: Vec<_> = reqs
        .iter()
        .map(|r| header(r, "idempotency-key").unwrap())
        .collect();
    assert_eq!(keys[0], keys[1]);
    assert_ne!(keys[1], keys[2]);
    assert_eq!(keys[3], "order-42");
}

#[tokio::test]
async fn connection_refused() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let client = Client::builder()
        .api_key(KEY)
        .base_url(format!("http://127.0.0.1:{port}"))
        .max_retries(0)
        .build()
        .unwrap();

    let err = client
        .solve(&turnstile(), SolveOptions::default())
        .await
        .unwrap_err();
    assert!(
        matches!(err, Error::Network { timeout: false, .. }),
        "{err:?}"
    );
}

#[tokio::test]
async fn get_task() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/tasks/0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d21"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_failed()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/tasks/0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d99"))
        .respond_with(envelope(
            404,
            "TASK_NOT_FOUND",
            "No such task.",
            "req_test_9",
        ))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let task = client
        .get_task("0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d21")
        .await
        .unwrap();
    assert!(task.is_failed());
    assert_eq!(task.error.unwrap().code, "TASK_TIMEOUT");

    let e = api_error(
        client
            .get_task("0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d99")
            .await
            .unwrap_err(),
    );
    assert_eq!(e.kind(), ErrorKind::NotFound);
    assert_eq!(e.code.as_deref(), Some("TASK_NOT_FOUND"));
}

#[tokio::test]
async fn report_task() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/v1/tasks/0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d20/report",
        ))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    client
        .report_task("0193a5b2-7c41-7e2a-9f3d-5b8c1e6a4d20", Verdict::Good)
        .await
        .unwrap();
    let reqs = requests(&server).await;
    assert_eq!(reqs.len(), 1);
    assert_eq!(
        std::str::from_utf8(&reqs[0].body).unwrap(),
        r#"{"verdict":"good"}"#
    );
}

#[tokio::test]
async fn account_and_plans() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/balance"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"balanceMilliCents": 1250000, "balanceUsd": "12.50", "currency": "USD"}),
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/usage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "from": "2026-11-01", "to": "2026-11-04", "days": [{"type": "turnstile", "solved": 120,
            "failed": 3, "costMilliCents": 12000, "costUsd": "0.12"}]})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/public/plans"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"plans": [{
            "id": "0190f1d2-7a3b-7c4d-8e5f-6a7b8c9d0e1f", "name": "1 Day Unlimited", "kind": "unlimited",
            "period": "daily", "priceMilliCents": 15000000, "priceUsd": "150.00", "discountPct": 0,
            "finalPriceMilliCents": 15000000, "finalPriceUsd": "150.00", "solvesPerMinute": 3500,
            "threadLimit": 1500, "rpsLimit": null, "dailySolveLimit": null, "includedSolves": 0,
            "allowedTypes": ["turnstile"], "priority": 0}], "generatedAt": "2026-11-04T12:00:00Z"})))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let balance = client.get_balance().await.unwrap();
    assert_eq!(balance.balance_milli_cents, 1_250_000);
    assert_eq!(balance.balance_usd, "12.50");
    assert_eq!(balance.currency, "USD");

    let usage = client
        .get_usage("2026-11-01", "2026-11-04", Some("type"))
        .await
        .unwrap();
    assert_eq!(usage.days.len(), 1);
    assert_eq!(usage.days[0].task_type.as_deref(), Some("turnstile"));
    assert_eq!(usage.days[0].solved, 120);
    assert_eq!(usage.days[0].cost_milli_cents, 12000);
    assert_eq!(usage.days[0].date, None);

    let plans = client.get_public_plans().await.unwrap();
    let plan = &plans.plans[0];
    assert_eq!(plan.kind, "unlimited");
    assert_eq!(plan.solves_per_minute, Some(3500));
    assert_eq!(plan.rps_limit, None);
    assert_eq!(plan.daily_solve_limit, None);
    assert_eq!(plan.allowed_types, Some(vec!["turnstile".to_owned()]));

    let reqs = requests(&server).await;
    assert_eq!(
        reqs[1].url.query(),
        Some("from=2026-11-01&to=2026-11-04&groupBy=type")
    );
    assert!(header(&reqs[0], "authorization").is_some());
    assert!(header(&reqs[2], "authorization").is_none());
}

#[tokio::test]
async fn configuration() {
    let server = MockServer::start().await;

    std::env::set_var("SOLVER_UNO_KEY", "uno_test_from_env");
    let from_env = Client::builder().base_url(server.uri()).build().unwrap();
    let from_arg = builder(&server).build().unwrap();
    std::env::remove_var("SOLVER_UNO_KEY");
    let missing = Client::builder().base_url(server.uri()).build();
    assert!(matches!(missing, Err(Error::Config(_))));
    assert!(matches!(
        Client::builder().api_key("   ").build(),
        Err(Error::Config(_))
    ));

    for (client, expected) in [
        (&from_env, "Bearer uno_test_from_env"),
        (&from_arg, "Bearer uno_test_example"),
    ] {
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({"balanceMilliCents": 0, "balanceUsd": "0.00", "currency": "USD"}),
            ))
            .mount(&server)
            .await;
        client.get_balance().await.unwrap();
        let reqs = requests(&server).await;
        assert_eq!(
            header(reqs.last().unwrap(), "authorization"),
            Some(expected)
        );
    }

    assert!(matches!(
        Client::builder()
            .api_key(KEY)
            .base_url("http://example.com")
            .build(),
        Err(Error::Config(_))
    ));
    let local = Client::builder()
        .api_key(KEY)
        .base_url(format!("{}/", server.uri()))
        .build()
        .unwrap();
    assert_eq!(local.base_url(), server.uri());
    assert_eq!(
        Client::builder().api_key(KEY).build().unwrap().base_url(),
        "https://api.solver.uno"
    );

    let before = requests(&server).await.len();
    for wait in [0, 121] {
        let opts = SolveOptions {
            wait: Some(wait),
            ..SolveOptions::default()
        };
        let err = local.solve(&turnstile(), opts).await.unwrap_err();
        assert!(matches!(err, Error::Config(_)), "wait {wait}: {err:?}");
    }
    for key in ["k".repeat(129), String::new(), "bad\nkey".into()] {
        let opts = SolveOptions {
            idempotency_key: Some(key),
            ..SolveOptions::default()
        };
        let err = local.solve(&turnstile(), opts).await.unwrap_err();
        assert!(matches!(err, Error::Config(_)), "{err:?}");
    }
    let err = local
        .solve(&RawTask::new("", json!({})), SolveOptions::default())
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Config(_)), "{err:?}");
    assert_eq!(requests(&server).await.len(), before);
}

#[tokio::test]
async fn non_json_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(502).set_body_raw("<html>Bad Gateway</html>", "text/html"),
        )
        .mount(&server)
        .await;
    let client = builder(&server).max_retries(0).build().unwrap();

    let e = api_error(
        client
            .solve(&turnstile(), SolveOptions::default())
            .await
            .unwrap_err(),
    );
    assert_eq!(e.kind(), ErrorKind::Server);
    assert_eq!(e.code, None);
    assert_eq!(e.body, Value::String("<html>Bad Gateway</html>".into()));
}

#[tokio::test]
async fn raw_task_matches_builder() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_ready()))
        .mount(&server)
        .await;
    let client = builder(&server).build().unwrap();

    let raw = RawTask::new(
        "turnstile",
        json!({"websiteURL": "https://example.com/login", "websiteKey": "0x4AAAAAAAXXXXXXXXXXXXXX", "action": null}),
    );
    client.solve(&raw, SolveOptions::default()).await.unwrap();
    client
        .solve(&turnstile(), SolveOptions::default())
        .await
        .unwrap();
    let reqs = requests(&server).await;
    assert_eq!(reqs[0].body, reqs[1].body);
}
