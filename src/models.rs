use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedRequest {
    pub name: String,
    pub method: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
    pub description: Option<String>,
    pub collection: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl SavedRequest {
    pub fn new(
        name: String,
        method: String,
        url: String,
        headers: HashMap<String, String>,
        body: Option<String>,
        description: Option<String>,
        collection: Option<String>,
    ) -> Self {
        let now = Utc::now();
        Self { name, method, url, headers, body, description, collection, created_at: now, updated_at: now }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub name: Option<String>,
    pub method: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
    pub status_code: u16,
    pub response_body: String,
    pub response_headers: HashMap<String, String>,
    pub duration_ms: u64,
    pub timestamp: DateTime<Utc>,
    pub environment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Environment {
    pub name: String,
    pub variables: HashMap<String, String>,
    pub created_at: DateTime<Utc>,
}

impl Environment {
    pub fn new(name: String) -> Self {
        Self { name, variables: HashMap::new(), created_at: Utc::now() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    pub active_environment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuthType {
    Bearer,
    Basic,
    Jwt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthProfile {
    pub name: String,
    pub auth_type: AuthType,
    pub credentials: serde_json::Value,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl AuthProfile {
    pub fn new(name: String, auth_type: AuthType, credentials: serde_json::Value) -> Self {
        Self { name, auth_type, credentials, expires_at: None, created_at: Utc::now() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostmanCollection {
    pub info: PostmanInfo,
    pub item: Vec<PostmanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostmanInfo {
    pub name: String,
    pub schema: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostmanItem {
    pub name: String,
    pub request: PostmanRequest,
    #[serde(default)]
    pub item: Vec<PostmanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostmanRequest {
    pub method: String,
    pub header: Vec<PostmanHeader>,
    pub body: Option<PostmanBody>,
    pub url: PostmanUrl,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostmanHeader {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostmanBody {
    pub mode: String,
    #[serde(rename = "raw", default)]
    pub raw: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostmanUrl {
    pub raw: String,
    #[serde(default)]
    pub query: Vec<PostmanQuery>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostmanQuery {
    pub key: String,
    pub value: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_request_new_sets_all_fields() {
        let mut headers = HashMap::new();
        headers.insert("Content-Type".to_string(), "application/json".to_string());
        let req = SavedRequest::new(
            "test".to_string(),
            "POST".to_string(),
            "https://example.com".to_string(),
            headers.clone(),
            Some("body".to_string()),
            Some("desc".to_string()),
            Some("col".to_string()),
        );
        assert_eq!(req.name, "test");
        assert_eq!(req.method, "POST");
        assert_eq!(req.url, "https://example.com");
        assert_eq!(req.headers, headers);
        assert_eq!(req.body, Some("body".to_string()));
        assert_eq!(req.description, Some("desc".to_string()));
        assert_eq!(req.collection, Some("col".to_string()));
        assert_eq!(req.created_at, req.updated_at);
    }

    #[test]
    fn saved_request_new_minimal() {
        let req = SavedRequest::new(
            "get-users".to_string(),
            "GET".to_string(),
            "https://api.example.com/users".to_string(),
            HashMap::new(),
            None,
            None,
            None,
        );
        assert_eq!(req.name, "get-users");
        assert!(req.body.is_none());
        assert!(req.description.is_none());
        assert!(req.collection.is_none());
        assert!(req.headers.is_empty());
    }

    #[test]
    fn saved_request_json_roundtrip() {
        let req = SavedRequest::new(
            "roundtrip".to_string(),
            "GET".to_string(),
            "https://example.com".to_string(),
            HashMap::new(),
            None,
            None,
            None,
        );
        let json = serde_json::to_string(&req).unwrap();
        let decoded: SavedRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.name, req.name);
        assert_eq!(decoded.method, req.method);
        assert_eq!(decoded.url, req.url);
    }

    #[test]
    fn environment_new_starts_empty() {
        let env = Environment::new("dev".to_string());
        assert_eq!(env.name, "dev");
        assert!(env.variables.is_empty());
    }

    #[test]
    fn environment_json_roundtrip() {
        let mut env = Environment::new("staging".to_string());
        env.variables.insert("BASE_URL".to_string(), "https://staging.example.com".to_string());
        env.variables.insert("TOKEN".to_string(), "abc123".to_string());
        let json = serde_json::to_string(&env).unwrap();
        let decoded: Environment = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.name, "staging");
        assert_eq!(decoded.variables["BASE_URL"], "https://staging.example.com");
        assert_eq!(decoded.variables["TOKEN"], "abc123");
    }

    #[test]
    fn config_default_has_no_active_env() {
        let config = Config::default();
        assert!(config.active_environment.is_none());
    }

    #[test]
    fn config_json_roundtrip() {
        let config = Config { active_environment: Some("prod".to_string()) };
        let json = serde_json::to_string(&config).unwrap();
        let decoded: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.active_environment, Some("prod".to_string()));
    }

    #[test]
    fn auth_profile_new_sets_fields() {
        let creds = serde_json::json!({"token": "tok123"});
        let profile = AuthProfile::new("github".to_string(), AuthType::Bearer, creds.clone());
        assert_eq!(profile.name, "github");
        assert!(matches!(profile.auth_type, AuthType::Bearer));
        assert_eq!(profile.credentials, creds);
        assert!(profile.expires_at.is_none());
    }

    #[test]
    fn auth_profile_json_roundtrip() {
        let creds = serde_json::json!({"user": "admin", "pass": "secret"});
        let profile = AuthProfile::new("internal".to_string(), AuthType::Basic, creds);
        let json = serde_json::to_string(&profile).unwrap();
        let decoded: AuthProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.name, "internal");
        assert!(matches!(decoded.auth_type, AuthType::Basic));
    }

    #[test]
    fn postman_collection_deserialize() {
        let json = r#"{
            "info": {"name": "My API", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
            "item": [
                {
                    "name": "Get Users",
                    "request": {
                        "method": "GET",
                        "header": [{"key": "Accept", "value": "application/json"}],
                        "body": null,
                        "url": {"raw": "https://api.example.com/users", "query": []}
                    },
                    "item": []
                }
            ]
        }"#;
        let col: PostmanCollection = serde_json::from_str(json).unwrap();
        assert_eq!(col.info.name, "My API");
        assert_eq!(col.item.len(), 1);
        assert_eq!(col.item[0].name, "Get Users");
        assert_eq!(col.item[0].request.method, "GET");
        assert_eq!(col.item[0].request.header[0].key, "Accept");
        assert_eq!(col.item[0].request.url.raw, "https://api.example.com/users");
    }

    #[test]
    fn postman_collection_with_query_params() {
        let json = r#"{
            "info": {"name": "API", "schema": "v2.1"},
            "item": [{
                "name": "Search",
                "request": {
                    "method": "GET",
                    "header": [],
                    "body": null,
                    "url": {
                        "raw": "https://api.example.com/search?q=rust&limit=10",
                        "query": [
                            {"key": "q", "value": "rust"},
                            {"key": "limit", "value": "10"}
                        ]
                    }
                },
                "item": []
            }]
        }"#;
        let col: PostmanCollection = serde_json::from_str(json).unwrap();
        let url = &col.item[0].request.url;
        assert_eq!(url.query.len(), 2);
        assert_eq!(url.query[0].key, "q");
        assert_eq!(url.query[0].value, "rust");
        assert_eq!(url.query[1].key, "limit");
        assert_eq!(url.query[1].value, "10");
    }
}
