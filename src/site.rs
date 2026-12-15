use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
pub struct SiteEntry {
    #[serde(default)]
    #[serde(rename = "errorMsg")]
    pub error_msg: Option<serde_json::Value>,
    #[serde(default)]
    #[serde(rename = "errorCode")]
    pub error_code: Option<serde_json::Value>,
    #[serde(deserialize_with = "deserialize_error_type")]
    #[serde(rename = "errorType")]
    pub error_type: Vec<String>,
    #[serde(default)]
    #[serde(rename = "regexCheck")]
    pub regex_check: Option<String>,
    pub url: String,
    #[serde(rename = "urlMain")]
    pub url_main: String,
    #[serde(default)]
    #[serde(rename = "urlProbe")]
    pub url_probe: Option<String>,
    #[serde(default)]
    pub request_method: Option<String>,
    #[serde(default)]
    pub request_payload: Option<serde_json::Value>,
    #[serde(default)]
    pub headers: Option<HashMap<String, String>>,
    #[serde(default)]
    #[serde(rename = "isNSFW")]
    pub is_nsfw: bool,
}

fn deserialize_error_type<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v: serde_json::Value = serde::Deserialize::deserialize(deserializer)?;
    match v {
        serde_json::Value::String(s) => Ok(vec![s]),
        serde_json::Value::Array(arr) => {
            Ok(arr.into_iter().filter_map(|x| x.as_str().map(String::from)).collect())
        }
        _ => Err(serde::de::Error::custom("errorType must be string or array")),
    }
}

pub type SiteData = HashMap<String, SiteEntry>;

pub fn interpolate(input: &serde_json::Value, username: &str) -> serde_json::Value {
    match input {
        serde_json::Value::String(s) => serde_json::Value::String(s.replace("{}", username)),
        serde_json::Value::Object(map) => {
            serde_json::Value::Object(map.iter().map(|(k, v)| (k.clone(), interpolate(v, username))).collect())
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(|v| interpolate(v, username)).collect())
        }
        other => other.clone(),
    }
}
