use crate::site::{interpolate, SiteEntry};
use anyhow::Result;
use reqwest::Client;
use reqwest::Method;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QueryStatus {
    Claimed,
    Available,
    Illegal,
    Unknown,
    Waf,
}

#[derive(Debug)]
pub struct SiteResult {
    pub site: String,
    pub url_user: String,
    pub status: QueryStatus,
    pub http_status: Option<u16>,
    pub elapsed_ms: u128,
}

const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:129.0) Gecko/20100101 Firefox/129.0";

const WAF_HIT_MSGS: [&str; 4] = [
    ".loading-spinner{visibility:hidden}body.no-js .challenge-running{display:none}",
    "<span id=\"challenge-error-text\">",
    "AwsWafIntegration.forceRefreshToken",
    "{return l.onPageView}}),Object.defineProperty(r,\"perimeterxIdentifiers\",{enumerable:",
];

pub async fn probe_site(
    client: &Client,
    site: &str,
    entry: &SiteEntry,
    username: &str,
    timeout_secs: u64,
) -> Result<SiteResult> {
    let url_user = entry.url.replace("{}", username);

    // 用户名不符合站点规则，无需发请求
    if let Some(re_str) = &entry.regex_check {
        match fancy_regex::Regex::new(re_str) {
            Ok(re) => {
                if !re.is_match(username).unwrap_or(false) {
                    return Ok(SiteResult {
                        site: site.to_string(),
                        url_user,
                        status: QueryStatus::Illegal,
                        http_status: None,
                        elapsed_ms: 0,
                    });
                }
            }
            Err(_) => {
                // Python regex 的 lookahead/lookbehind Rust regex 不支持；
                // 与 sherlock 行为一致：无法验证规则时不发请求，标记 Unknown
                return Ok(SiteResult {
                    site: site.to_string(),
                    url_user,
                    status: QueryStatus::Unknown,
                    http_status: None,
                    elapsed_ms: 0,
                });
            }
        }
    }

    let probe_url = entry.url_probe.as_ref().unwrap_or(&entry.url).replace("{}", username);
    let method = match entry.request_method.as_deref() {
        Some("GET") => Method::GET,
        Some("HEAD") => Method::HEAD,
        Some("POST") => Method::POST,
        Some("PUT") => Method::PUT,
        _ => {
            if entry.error_type.iter().any(|t| t == "message") {
                Method::GET
            } else {
                Method::HEAD
            }
        }
    };

    let mut req = client
        .request(method, &probe_url)
        .timeout(Duration::from_secs(timeout_secs))
        .header("User-Agent", USER_AGENT);

    if let Some(extra) = &entry.headers {
        for (k, v) in extra {
            req = req.header(k, v);
        }
    }

    if let Some(payload) = &entry.request_payload {
        let interpolated = interpolate(payload, username);
        req = req.json(&interpolated);
    }

    let start = std::time::Instant::now();
    let resp: reqwest::Response = match req.send().await {
        Ok(r) => r,
        Err(_) => {
            return Ok(SiteResult {
                site: site.to_string(),
                url_user,
                status: QueryStatus::Unknown,
                http_status: None,
                elapsed_ms: start.elapsed().as_millis(),
            })
        }
    };
    let http_status = Some(resp.status().as_u16());
    let body = if entry.error_type.iter().any(|t| t == "message") {
        resp.text().await.unwrap_or_default()
    } else {
        String::new()
    };
    let elapsed_ms = start.elapsed().as_millis();

    let status = classify(entry, http_status.unwrap_or(0), &body);

    Ok(SiteResult {
        site: site.to_string(),
        url_user,
        status,
        http_status,
        elapsed_ms,
    })
}

fn classify(entry: &SiteEntry, status_code: u16, body: &str) -> QueryStatus {
    if WAF_HIT_MSGS.iter().any(|m| body.contains(m)) {
        return QueryStatus::Waf;
    }

    let mut result = QueryStatus::Unknown;

    if entry.error_type.iter().any(|t| t == "message") {
        let errors: Vec<&str> = match &entry.error_msg {
            Some(Value::String(s)) => vec![s.as_str()],
            Some(Value::Array(arr)) => arr.iter().filter_map(|v| v.as_str()).collect(),
            _ => vec![],
        };
        result = if errors.iter().any(|e| body.contains(e)) {
            QueryStatus::Available
        } else {
            QueryStatus::Claimed
        };
    }

    if entry.error_type.iter().any(|t| t == "status_code") && result != QueryStatus::Available {
        result = QueryStatus::Claimed;
        match &entry.error_code {
            Some(codes) => {
                let code_list: Vec<u16> = match codes {
                    Value::Number(n) => vec![n.as_u64().unwrap_or(0) as u16],
                    Value::Array(arr) => arr.iter().filter_map(|v| v.as_u64()).map(|v| v as u16).collect(),
                    _ => vec![],
                };
                if code_list.contains(&status_code) {
                    result = QueryStatus::Available;
                }
            }
            None => {}
        }
        if status_code >= 300 || status_code < 200 {
            result = QueryStatus::Available;
        }
    }

    if entry.error_type.iter().any(|t| t == "response_url") && result != QueryStatus::Available {
        result = if (200..300).contains(&status_code) {
            QueryStatus::Claimed
        } else {
            QueryStatus::Available
        };
    }

    result
}
