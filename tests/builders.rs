//! Every builder serialises to the exact wire object.

use serde_json::{json, Value};
use solveruno::tasks::*;

fn wire(req: &impl TaskRequest) -> (String, Value) {
    (req.task_type().to_owned(), req.to_params())
}

#[test]
fn builders() {
    let ua = "Mozilla/5.0";
    let proxy = "http://user:pass@203.0.113.10:8080";
    let cases: Vec<((String, Value), &str, Value)> = vec![
        (
            wire(&RecaptchaV2::new("u", "k")),
            "recaptcha-v2",
            json!({"websiteURL": "u", "websiteKey": "k"}),
        ),
        (
            wire(&RecaptchaV3::new("u", "k", "login")),
            "recaptcha-v3",
            json!({"websiteURL": "u", "websiteKey": "k", "pageAction": "login"}),
        ),
        (
            wire(&RecaptchaMobile::new("com.example.app", "k", "login")),
            "recaptcha-mobile",
            json!({"appPackageName": "com.example.app", "appKey": "k", "appAction": "login"}),
        ),
        (
            wire(&Hcaptcha::new("u", "k")),
            "hcaptcha",
            json!({"websiteURL": "u", "websiteKey": "k"}),
        ),
        (
            wire(&Turnstile::new("u", "k")),
            "turnstile",
            json!({"websiteURL": "u", "websiteKey": "k"}),
        ),
        (
            wire(&GeetestV3::new("u", "gt", "ch")),
            "geetest-v3",
            json!({"websiteURL": "u", "gt": "gt", "challenge": "ch"}),
        ),
        (
            wire(&GeetestV4::new("u", "id")),
            "geetest-v4",
            json!({"websiteURL": "u", "captchaId": "id"}),
        ),
        (
            wire(&Funcaptcha::new("u", "pk")),
            "funcaptcha",
            json!({"websiteURL": "u", "websitePublicKey": "pk"}),
        ),
        (
            wire(&Datadome::new("u", "c", proxy, ua)),
            "datadome",
            json!({"websiteURL": "u", "captchaUrl": "c", "proxy": proxy, "userAgent": ua}),
        ),
        (
            wire(&CloudflareChallenge::new("u", proxy, ua)),
            "cloudflare-challenge",
            json!({"websiteURL": "u", "proxy": proxy, "userAgent": ua}),
        ),
        (
            wire(&AwsWaf::new("u", "k", "iv", "ctx")),
            "aws-waf",
            json!({"websiteURL": "u", "websiteKey": "k", "iv": "iv", "context": "ctx"}),
        ),
        (
            wire(&Mtcaptcha::new("u", "k")),
            "mtcaptcha",
            json!({"websiteURL": "u", "websiteKey": "k"}),
        ),
        (
            wire(&Akamai::new("u", proxy, ua)),
            "akamai",
            json!({"websiteURL": "u", "proxy": proxy, "userAgent": ua}),
        ),
        (
            wire(&Imperva::new("u", "s", "a=1", proxy)),
            "imperva",
            json!({"websiteURL": "u", "scriptUrl": "s", "cookies": "a=1", "proxy": proxy}),
        ),
        (
            wire(&Kasada::new("u", proxy, ua)),
            "kasada",
            json!({"websiteURL": "u", "proxy": proxy, "userAgent": ua}),
        ),
        (
            wire(&ImageToText::new("aGk=")),
            "image-to-text",
            json!({"body": "aGk="}),
        ),
    ];
    assert_eq!(cases.len(), 16);
    for (i, ((slug, params), expected_slug, expected)) in cases.into_iter().enumerate() {
        assert_eq!(slug, expected_slug);
        assert_eq!(slug, TASK_TYPES[i]);
        assert_eq!(params, expected, "{slug}");
    }
}

#[test]
fn tricky_wire_names() {
    let v2 = RecaptchaV2::new("https://example.com/login", "k")
        .with_data_s("s")
        .with_is_invisible(true);
    let text = serde_json::to_string(&v2.to_params()).unwrap();
    assert_eq!(
        text,
        r#"{"websiteURL":"https://example.com/login","websiteKey":"k","isInvisible":true,"dataS":"s"}"#
    );

    let fun = Funcaptcha::new("u", "pk").with_funcaptcha_api_js_subdomain("client-api.example.com");
    assert_eq!(
        fun.to_params()["funcaptchaApiJSSubdomain"],
        "client-api.example.com"
    );

    let image = ImageToText::from_bytes(b"hi")
        .with_case_sensitive(true)
        .with_min_length(4i64);
    assert_eq!(
        image.to_params(),
        json!({"body": "aGk=", "case": true, "minLength": 4})
    );

    let geetest =
        GeetestV3::new("u", "gt", "ch").with_geetest_api_server_subdomain("api.example.com");
    assert_eq!(
        geetest.to_params()["geetestApiServerSubdomain"],
        "api.example.com"
    );
    let imperva = Imperva::new("u", "s", "c", "p").with_reese84_endpoint("https://example.com/r");
    assert_eq!(
        imperva.to_params()["reese84Endpoint"],
        "https://example.com/r"
    );
    let v3 = RecaptchaV3::new("u", "k", "login").with_min_score(0.7);
    assert_eq!(v3.to_params()["minScore"], 0.7);
}
