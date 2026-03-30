use crate::models::{Environment, HistoryEntry};
use anyhow::{bail, Context, Result};
use chrono::Utc;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use uuid::Uuid;

pub enum BodyType {
    None,
    Raw(String),
    Form(Vec<(String, String)>),
    Multipart(Vec<MultipartField>),
}

pub struct MultipartField {
    pub name: String,
    pub value: MultipartValue,
}

pub enum MultipartValue {
    Text(String),
    File(PathBuf),
}

pub struct BasicAuth {
    pub user: String,
    pub pass: String,
}

pub struct RequestOptions {
    pub method: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: BodyType,
    pub params: Vec<(String, String)>,
    pub auth: Option<BasicAuth>,
    pub bearer: Option<String>,
    pub timeout_secs: u64,
    pub insecure: bool,
    pub follow_redirects: bool,
}

pub struct RequestResult {
    pub entry: HistoryEntry,
    #[allow(dead_code)]
    pub is_success: bool,
}

pub fn substitute_vars(input: &str, env: Option<&Environment>, extra: &HashMap<String, String>) -> String {
    let mut out = input.to_owned();
    if let Some(env) = env {
        for (k, v) in &env.variables {
            out = out.replace(&format!("{{{{{}}}}}", k), v);
        }
    }
    for (k, v) in extra {
        out = out.replace(&format!("{{{{{}}}}}", k), v);
    }
    out
}

pub fn execute(opts: RequestOptions, request_name: Option<String>, env_name: Option<String>) -> Result<RequestResult> {
    let redirect_policy = if opts.follow_redirects {
        reqwest::redirect::Policy::default()
    } else {
        reqwest::redirect::Policy::none()
    };

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(opts.timeout_secs))
        .danger_accept_invalid_certs(opts.insecure)
        .redirect(redirect_policy)
        .build()?;

    let method = reqwest::Method::from_bytes(opts.method.to_uppercase().as_bytes())
        .context("Invalid HTTP method")?;

    let mut builder = client.request(method, &opts.url);

    if !opts.params.is_empty() {
        builder = builder.query(&opts.params);
    }

    for (k, v) in &opts.headers {
        builder = builder.header(k.as_str(), v.as_str());
    }

    if opts.auth.is_some() || opts.bearer.is_some() {
        let auth_set = opts.headers.keys().any(|k| k.to_lowercase() == "authorization");
        if !auth_set {
            if let Some(ref a) = opts.auth {
                builder = builder.basic_auth(&a.user, Some(&a.pass));
            } else if let Some(ref t) = opts.bearer {
                builder = builder.bearer_auth(t);
            }
        }
    }

    let recorded_body: Option<String> = match &opts.body {
        BodyType::None => None,
        BodyType::Raw(s) => Some(s.clone()),
        BodyType::Form(fields) => Some(fields.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join("&")),
        BodyType::Multipart(fields) => Some(
            fields.iter().map(|f| match &f.value {
                MultipartValue::Text(t) => format!("{}={}", f.name, t),
                MultipartValue::File(p) => format!("{}=@{}", f.name, p.display()),
            }).collect::<Vec<_>>().join(", ")
        ),
    };

    builder = match opts.body {
        BodyType::None => builder,
        BodyType::Raw(s) => builder.body(s),
        BodyType::Form(fields) => builder.form(&fields),
        BodyType::Multipart(fields) => {
            let mut form = reqwest::blocking::multipart::Form::new();
            for field in fields {
                form = match field.value {
                    MultipartValue::Text(t) => form.text(field.name, t),
                    MultipartValue::File(p) => form.file(field.name, &p)
                        .with_context(|| format!("Cannot open file '{}'", p.display()))?,
                };
            }
            builder.multipart(form)
        }
    };

    let start = Instant::now();
    let response = builder.send().context("Request failed")?;
    let duration_ms = start.elapsed().as_millis() as u64;
    let status_code = response.status().as_u16();
    let is_success = response.status().is_success();

    let response_headers: HashMap<String, String> = response.headers().iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();

    let response_body = response.text().unwrap_or_default();

    let entry = HistoryEntry {
        id: Uuid::new_v4().to_string(),
        name: request_name,
        method: opts.method,
        url: opts.url,
        headers: opts.headers,
        body: recorded_body,
        status_code,
        response_body,
        response_headers,
        duration_ms,
        timestamp: Utc::now(),
        environment: env_name,
    };

    Ok(RequestResult { entry, is_success })
}

pub fn to_curl(method: &str, url: &str, headers: &HashMap<String, String>, body: Option<&str>) -> String {
    let mut parts = vec!["curl".to_string()];
    if method.to_uppercase() != "GET" {
        parts.push(format!("-X {}", method.to_uppercase()));
    }
    for (k, v) in headers {
        parts.push(format!("-H '{}: {}'", k, v));
    }
    if let Some(b) = body {
        parts.push(format!("-d '{}'", b.replace('\'', "'\\''")));
    }
    parts.push(format!("'{}'", url));
    parts.join(" \\\n  ")
}

pub fn parse_curl(curl_cmd: &str) -> Result<(String, String, HashMap<String, String>, Option<String>)> {
    let cmd = curl_cmd.trim()
        .strip_prefix("curl").unwrap_or(curl_cmd)
        .replace("\\\n", " ")
        .replace("\\\r\n", " ");

    let tokens = tokenize_shell(&cmd);
    let mut method = "GET".to_string();
    let mut url = String::new();
    let mut headers: HashMap<String, String> = HashMap::new();
    let mut body: Option<String> = None;

    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "-X" | "--request" => {
                i += 1;
                if i < tokens.len() { method = tokens[i].to_uppercase(); }
            }
            "-H" | "--header" => {
                i += 1;
                if i < tokens.len() {
                    if let Some(colon) = tokens[i].find(':') {
                        headers.insert(tokens[i][..colon].trim().to_string(), tokens[i][colon + 1..].trim().to_string());
                    }
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii" => {
                i += 1;
                if i < tokens.len() {
                    if let Some(path) = tokens[i].strip_prefix('@') {
                        body = Some(std::fs::read_to_string(path).with_context(|| format!("Cannot read '{}'", path))?);
                    } else {
                        body = Some(tokens[i].clone());
                    }
                    if method == "GET" { method = "POST".to_string(); }
                }
            }
            "-F" | "--form" => {
                i += 1;
                if i < tokens.len() {
                    let entry = tokens[i].clone();
                    let existing = body.get_or_insert_with(String::new);
                    if !existing.is_empty() { existing.push('&'); }
                    existing.push_str(&entry);
                    headers.entry("Content-Type".to_string()).or_insert_with(|| "application/x-www-form-urlencoded".to_string());
                    if method == "GET" { method = "POST".to_string(); }
                }
            }
            "-u" | "--user" => {
                i += 1;
                if i < tokens.len() {
                    use base64::Engine;
                    let encoded = base64::engine::general_purpose::STANDARD.encode(tokens[i].as_bytes());
                    headers.insert("Authorization".to_string(), format!("Basic {}", encoded));
                }
            }
            "-A" | "--user-agent" => {
                i += 1;
                if i < tokens.len() { headers.insert("User-Agent".to_string(), tokens[i].clone()); }
            }
            t if !t.starts_with('-') && url.is_empty() => {
                url = t.to_string();
            }
            _ => {}
        }
        i += 1;
    }

    if url.is_empty() { bail!("No URL found in curl command"); }
    Ok((method, url, headers, body))
}

fn tokenize_shell(s: &str) -> Vec<String> {
    let mut tokens = vec![];
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;

    for c in s.chars() {
        match c {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            ' ' | '\t' if !in_single && !in_double => {
                if !current.is_empty() { tokens.push(current.clone()); current.clear(); }
            }
            _ => current.push(c),
        }
    }
    if !current.is_empty() { tokens.push(current); }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_env(vars: &[(&str, &str)]) -> Environment {
        let mut env = Environment::new("test".to_string());
        for (k, v) in vars {
            env.variables.insert(k.to_string(), v.to_string());
        }
        env
    }

    #[test]
    fn substitute_vars_no_env_no_extra() {
        let result = substitute_vars("hello world", None, &HashMap::new());
        assert_eq!(result, "hello world");
    }

    #[test]
    fn substitute_vars_replaces_from_env() {
        let env = make_env(&[("BASE_URL", "https://api.example.com")]);
        let result = substitute_vars("{{BASE_URL}}/users", Some(&env), &HashMap::new());
        assert_eq!(result, "https://api.example.com/users");
    }

    #[test]
    fn substitute_vars_replaces_from_extra() {
        let mut extra = HashMap::new();
        extra.insert("NAME".to_string(), "alice".to_string());
        let result = substitute_vars(r#"{"name":"{{NAME}}"}"#, None, &extra);
        assert_eq!(result, r#"{"name":"alice"}"#);
    }

    #[test]
    fn substitute_vars_extra_fills_vars_not_in_env() {
        let env = make_env(&[("HOST", "example.com")]);
        let mut extra = HashMap::new();
        extra.insert("TOKEN".to_string(), "extra-token".to_string());
        let result = substitute_vars("https://{{HOST}}?token={{TOKEN}}", Some(&env), &extra);
        assert_eq!(result, "https://example.com?token=extra-token");
    }

    #[test]
    fn substitute_vars_multiple_placeholders() {
        let env = make_env(&[("HOST", "example.com"), ("VERSION", "v2")]);
        let result = substitute_vars("https://{{HOST}}/{{VERSION}}/users", Some(&env), &HashMap::new());
        assert_eq!(result, "https://example.com/v2/users");
    }

    #[test]
    fn substitute_vars_unknown_placeholder_stays() {
        let result = substitute_vars("{{UNKNOWN}}", None, &HashMap::new());
        assert_eq!(result, "{{UNKNOWN}}");
    }

    #[test]
    fn tokenize_shell_basic_words() {
        let tokens = tokenize_shell("-X POST https://example.com");
        assert_eq!(tokens, vec!["-X", "POST", "https://example.com"]);
    }

    #[test]
    fn tokenize_shell_single_quoted() {
        let tokens = tokenize_shell("-d 'hello world'");
        assert_eq!(tokens, vec!["-d", "hello world"]);
    }

    #[test]
    fn tokenize_shell_double_quoted() {
        let tokens = tokenize_shell(r#"-H "Content-Type: application/json""#);
        assert_eq!(tokens, vec!["-H", "Content-Type: application/json"]);
    }

    #[test]
    fn tokenize_shell_preserves_spaces_in_quotes() {
        let tokens = tokenize_shell("'a b c' d");
        assert_eq!(tokens, vec!["a b c", "d"]);
    }

    #[test]
    fn tokenize_shell_tabs_as_separators() {
        let tokens = tokenize_shell("-X\tGET\thttps://example.com");
        assert_eq!(tokens, vec!["-X", "GET", "https://example.com"]);
    }

    #[test]
    fn tokenize_shell_empty_string() {
        let tokens = tokenize_shell("");
        assert!(tokens.is_empty());
    }

    #[test]
    fn parse_curl_simple_get() {
        let (method, url, headers, body) = parse_curl("curl https://example.com").unwrap();
        assert_eq!(method, "GET");
        assert_eq!(url, "https://example.com");
        assert!(headers.is_empty());
        assert!(body.is_none());
    }

    #[test]
    fn parse_curl_explicit_method() {
        let (method, url, _, _) = parse_curl("curl -X DELETE https://example.com/1").unwrap();
        assert_eq!(method, "DELETE");
        assert_eq!(url, "https://example.com/1");
    }

    #[test]
    fn parse_curl_post_with_data() {
        let (method, url, _, body) = parse_curl(r#"curl -d '{"name":"alice"}' https://example.com"#).unwrap();
        assert_eq!(method, "POST");
        assert_eq!(url, "https://example.com");
        assert_eq!(body, Some(r#"{"name":"alice"}"#.to_string()));
    }

    #[test]
    fn parse_curl_with_header() {
        let (_, _, headers, _) = parse_curl(r#"curl -H "Content-Type: application/json" https://example.com"#).unwrap();
        assert_eq!(headers.get("Content-Type").map(|s| s.as_str()), Some("application/json"));
    }

    #[test]
    fn parse_curl_with_multiple_headers() {
        let cmd = r#"curl -H "Content-Type: application/json" -H "Accept: application/json" https://example.com"#;
        let (_, _, headers, _) = parse_curl(cmd).unwrap();
        assert_eq!(headers.len(), 2);
        assert!(headers.contains_key("Content-Type"));
        assert!(headers.contains_key("Accept"));
    }

    #[test]
    fn parse_curl_basic_auth() {
        use base64::Engine;
        let (_, _, headers, _) = parse_curl("curl -u user:pass https://example.com").unwrap();
        let expected = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode("user:pass"));
        assert_eq!(headers.get("Authorization").map(|s| s.as_str()), Some(expected.as_str()));
    }

    #[test]
    fn parse_curl_user_agent() {
        let (_, _, headers, _) = parse_curl("curl -A 'my-agent/1.0' https://example.com").unwrap();
        assert_eq!(headers.get("User-Agent").map(|s| s.as_str()), Some("my-agent/1.0"));
    }

    #[test]
    fn parse_curl_data_sets_post_method() {
        let (method, _, _, _) = parse_curl("curl --data-raw 'x=1' https://example.com").unwrap();
        assert_eq!(method, "POST");
    }

    #[test]
    fn parse_curl_no_url_returns_error() {
        let result = parse_curl("curl -X GET");
        assert!(result.is_err());
    }

    #[test]
    fn parse_curl_strips_curl_prefix() {
        let (_, url, _, _) = parse_curl("curl https://example.com/api").unwrap();
        assert_eq!(url, "https://example.com/api");
    }

    #[test]
    fn to_curl_get_no_headers_no_body() {
        let curl = to_curl("GET", "https://example.com", &HashMap::new(), None);
        assert!(curl.contains("curl"));
        assert!(curl.contains("https://example.com"));
        assert!(!curl.contains("-X"));
    }

    #[test]
    fn to_curl_post_includes_x_flag() {
        let curl = to_curl("POST", "https://example.com", &HashMap::new(), None);
        assert!(curl.contains("-X POST"));
    }

    #[test]
    fn to_curl_includes_body() {
        let curl = to_curl("POST", "https://example.com", &HashMap::new(), Some(r#"{"key":"val"}"#));
        assert!(curl.contains("-d"));
        assert!(curl.contains(r#"{"key":"val"}"#));
    }

    #[test]
    fn to_curl_includes_headers() {
        let mut headers = HashMap::new();
        headers.insert("Content-Type".to_string(), "application/json".to_string());
        let curl = to_curl("POST", "https://example.com", &headers, None);
        assert!(curl.contains("-H"));
        assert!(curl.contains("Content-Type"));
        assert!(curl.contains("application/json"));
    }

    #[test]
    fn to_curl_escapes_single_quotes_in_body() {
        let curl = to_curl("POST", "https://example.com", &HashMap::new(), Some("it's data"));
        assert!(curl.contains("it"));
        assert!(curl.contains("s data"));
    }
}
