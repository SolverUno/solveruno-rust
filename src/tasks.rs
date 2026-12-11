//! One builder per captcha type. Each serialises to exactly the wire object: required fields,
//! then the optional fields that were set.

use serde::Serialize;
use serde_json::{Map, Value};

/// The 16 captcha type slugs accepted by `POST /v1/solve`.
pub const TASK_TYPES: [&str; 16] = [
    "recaptcha-v2",
    "recaptcha-v3",
    "recaptcha-mobile",
    "hcaptcha",
    "turnstile",
    "geetest-v3",
    "geetest-v4",
    "funcaptcha",
    "datadome",
    "cloudflare-challenge",
    "aws-waf",
    "mtcaptcha",
    "akamai",
    "imperva",
    "kasada",
    "image-to-text",
];

/// A solve request: a type slug and its parameters.
pub trait TaskRequest {
    /// The captcha type slug, for example `turnstile`.
    fn task_type(&self) -> &str;
    /// The type parameters as a JSON object (without `type`).
    fn to_params(&self) -> Value;
}

/// A request built from a type slug and a JSON object of wire parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct RawTask {
    task_type: String,
    params: Value,
}

impl RawTask {
    /// `RawTask::new("turnstile", serde_json::json!({"websiteURL": "...", "websiteKey": "..."}))`.
    pub fn new(task_type: impl Into<String>, params: Value) -> Self {
        Self {
            task_type: task_type.into(),
            params,
        }
    }
}

impl TaskRequest for RawTask {
    fn task_type(&self) -> &str {
        &self.task_type
    }
    fn to_params(&self) -> Value {
        self.params.clone()
    }
}

macro_rules! task {
    (
        $(#[$doc:meta])*
        $name:ident, $slug:literal,
        required { $($rf:ident => $rw:literal),* $(,)? }
        optional { $($of:ident, $with:ident : $ot:ty => $ow:literal),* $(,)? }
    ) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Serialize)]
        pub struct $name {
            $(
                #[allow(missing_docs)]
                #[serde(rename = $rw)]
                pub $rf: String,
            )*
            $(
                #[allow(missing_docs)]
                #[serde(rename = $ow, skip_serializing_if = "Option::is_none")]
                pub $of: Option<$ot>,
            )*
        }

        impl $name {
            /// The type slug sent as `type`.
            pub const TYPE: &'static str = $slug;

            /// Creates the request from its required parameters.
            #[allow(clippy::too_many_arguments)]
            pub fn new($($rf: impl Into<String>),*) -> Self {
                Self {
                    $($rf: $rf.into(),)*
                    $($of: None,)*
                }
            }

            $(
                #[doc = concat!("Sets `", $ow, "`.")]
                pub fn $with(mut self, value: impl Into<$ot>) -> Self {
                    self.$of = Some(value.into());
                    self
                }
            )*
        }

        impl TaskRequest for $name {
            fn task_type(&self) -> &str {
                $slug
            }
            fn to_params(&self) -> Value {
                serde_json::to_value(self).unwrap_or_else(|_| Value::Object(Map::new()))
            }
        }
    };
}

task! {
    /// reCAPTCHA v2 (`recaptcha-v2`), also Enterprise with `is_enterprise`.
    RecaptchaV2, "recaptcha-v2",
    required { website_url => "websiteURL", website_key => "websiteKey" }
    optional {
        is_invisible, with_is_invisible: bool => "isInvisible",
        is_enterprise, with_is_enterprise: bool => "isEnterprise",
        enterprise_payload, with_enterprise_payload: Map<String, Value> => "enterprisePayload",
        data_s, with_data_s: String => "dataS",
        api_domain, with_api_domain: String => "apiDomain",
        cookies, with_cookies: String => "cookies",
        proxy, with_proxy: String => "proxy",
        user_agent, with_user_agent: String => "userAgent",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// reCAPTCHA v3 (`recaptcha-v3`).
    RecaptchaV3, "recaptcha-v3",
    required { website_url => "websiteURL", website_key => "websiteKey", page_action => "pageAction" }
    optional {
        min_score, with_min_score: f64 => "minScore",
        is_enterprise, with_is_enterprise: bool => "isEnterprise",
        api_domain, with_api_domain: String => "apiDomain",
        cookies, with_cookies: String => "cookies",
        proxy, with_proxy: String => "proxy",
        user_agent, with_user_agent: String => "userAgent",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// reCAPTCHA for Android and iOS apps (`recaptcha-mobile`).
    RecaptchaMobile, "recaptcha-mobile",
    required { app_package_name => "appPackageName", app_key => "appKey", app_action => "appAction" }
    optional {
        app_device, with_app_device: String => "appDevice",
        proxy, with_proxy: String => "proxy",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// hCaptcha (`hcaptcha`), also Enterprise with `is_enterprise`.
    Hcaptcha, "hcaptcha",
    required { website_url => "websiteURL", website_key => "websiteKey" }
    optional {
        is_invisible, with_is_invisible: bool => "isInvisible",
        is_enterprise, with_is_enterprise: bool => "isEnterprise",
        enterprise_payload, with_enterprise_payload: Map<String, Value> => "enterprisePayload",
        proxy, with_proxy: String => "proxy",
        user_agent, with_user_agent: String => "userAgent",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// Cloudflare Turnstile (`turnstile`).
    Turnstile, "turnstile",
    required { website_url => "websiteURL", website_key => "websiteKey" }
    optional {
        action, with_action: String => "action",
        data, with_data: String => "data",
        page_data, with_page_data: String => "pageData",
        proxy, with_proxy: String => "proxy",
        user_agent, with_user_agent: String => "userAgent",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// GeeTest v3 (`geetest-v3`).
    GeetestV3, "geetest-v3",
    required { website_url => "websiteURL", gt => "gt", challenge => "challenge" }
    optional {
        geetest_api_server_subdomain, with_geetest_api_server_subdomain: String => "geetestApiServerSubdomain",
        proxy, with_proxy: String => "proxy",
        user_agent, with_user_agent: String => "userAgent",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// GeeTest v4 (`geetest-v4`).
    GeetestV4, "geetest-v4",
    required { website_url => "websiteURL", captcha_id => "captchaId" }
    optional {
        proxy, with_proxy: String => "proxy",
        user_agent, with_user_agent: String => "userAgent",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// FunCaptcha / Arkose Labs (`funcaptcha`).
    Funcaptcha, "funcaptcha",
    required { website_url => "websiteURL", website_public_key => "websitePublicKey" }
    optional {
        funcaptcha_api_js_subdomain, with_funcaptcha_api_js_subdomain: String => "funcaptchaApiJSSubdomain",
        data, with_data: String => "data",
        proxy, with_proxy: String => "proxy",
        user_agent, with_user_agent: String => "userAgent",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// DataDome (`datadome`).
    Datadome, "datadome",
    required { website_url => "websiteURL", captcha_url => "captchaUrl", proxy => "proxy", user_agent => "userAgent" }
    optional {
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// Cloudflare challenge pages (`cloudflare-challenge`): WAF, interstitial, UAM, JS challenge.
    CloudflareChallenge, "cloudflare-challenge",
    required { website_url => "websiteURL", proxy => "proxy", user_agent => "userAgent" }
    optional {
        variant, with_variant: String => "variant",
        html, with_html: String => "html",
        mode, with_mode: String => "mode",
        website_key, with_website_key: String => "websiteKey",
        page_action, with_page_action: String => "pageAction",
        data, with_data: String => "data",
        page_data, with_page_data: String => "pageData",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// AWS WAF captcha (`aws-waf`).
    AwsWaf, "aws-waf",
    required { website_url => "websiteURL", website_key => "websiteKey", iv => "iv", context => "context" }
    optional {
        challenge_script, with_challenge_script: String => "challengeScript",
        captcha_script, with_captcha_script: String => "captchaScript",
        proxy, with_proxy: String => "proxy",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// MTCaptcha (`mtcaptcha`).
    Mtcaptcha, "mtcaptcha",
    required { website_url => "websiteURL", website_key => "websiteKey" }
    optional {
        proxy, with_proxy: String => "proxy",
        user_agent, with_user_agent: String => "userAgent",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// Akamai Bot Manager (`akamai`).
    Akamai, "akamai",
    required { website_url => "websiteURL", proxy => "proxy", user_agent => "userAgent" }
    optional {
        script_url, with_script_url: String => "scriptUrl",
        cookies, with_cookies: String => "cookies",
        version, with_version: String => "version",
        accept_language, with_accept_language: String => "acceptLanguage",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// Imperva / Incapsula (`imperva`).
    Imperva, "imperva",
    required { website_url => "websiteURL", script_url => "scriptUrl", cookies => "cookies", proxy => "proxy" }
    optional {
        reese84_endpoint, with_reese84_endpoint: String => "reese84Endpoint",
        user_agent, with_user_agent: String => "userAgent",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// Kasada (`kasada`).
    Kasada, "kasada",
    required { website_url => "websiteURL", proxy => "proxy", user_agent => "userAgent" }
    optional {
        script_url, with_script_url: String => "scriptUrl",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

task! {
    /// Image captcha to text (`image-to-text`). `body` is Base64 without a `data:` prefix.
    ImageToText, "image-to-text",
    required { body => "body" }
    optional {
        case_sensitive, with_case_sensitive: bool => "case",
        min_length, with_min_length: i64 => "minLength",
        max_length, with_max_length: i64 => "maxLength",
        comment, with_comment: String => "comment",
        callback_url, with_callback_url: String => "callbackUrl",
    }
}

impl ImageToText {
    /// Creates the request from raw PNG, JPEG or GIF bytes, Base64-encoding them.
    pub fn from_bytes(image: &[u8]) -> Self {
        Self::new(base64(image))
    }
}

fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (input, expected) in cases {
            assert_eq!(base64(input.as_bytes()), expected);
        }
    }
}
