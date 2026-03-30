use anyhow::Result;
use chrono::Local;
use colored::Colorize;
use std::collections::HashMap;
pub fn run(port: Option<u16>, verbose: bool) -> Result<()> {
    let port = port.unwrap_or(8080);
    let addr = format!("0.0.0.0:{}", port);
    let server = tiny_http::Server::http(&addr)
        .map_err(|e| anyhow::anyhow!("Cannot bind to port {}: {}", port, e))?;

    println!(
        "\n  {} Local echo server running at {}\n  {}\n",
        "●".green().bold(),
        format!("http://localhost:{}", port).cyan().bold(),
        "Press Ctrl+C to stop.".dimmed(),
    );

    loop {
        match server.recv() {
            Ok(mut req) => {
                let ts = Local::now().format("%H:%M:%S").to_string();
                let method = req.method().to_string();
                let url = req.url().to_string();

                let headers: HashMap<String, String> = req.headers().iter()
                    .map(|h| (h.field.to_string(), h.value.to_string()))
                    .collect();

                let content_length = headers
                    .get("Content-Length")
                    .or_else(|| headers.get("content-length"))
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(0);

                let mut body_bytes = vec![0u8; content_length];
                if content_length > 0 {
                    let _ = req.as_reader().read_exact(&mut body_bytes);
                }
                let body_str = String::from_utf8_lossy(&body_bytes).to_string();

                println!(
                    "  {} {} {} {}",
                    ts.dimmed(),
                    colorize_method(&method),
                    url.bold(),
                    format!("({} bytes)", content_length).dimmed(),
                );

                if verbose {
                    for (k, v) in &headers {
                        println!("      {}: {}", k.cyan(), v.dimmed());
                    }
                    if !body_str.is_empty() {
                        let preview = if body_str.len() > 200 { format!("{}…", &body_str[..200]) } else { body_str.clone() };
                        println!("      {} {}", "body:".dimmed(), preview);
                    }
                }

                let body_value: serde_json::Value = serde_json::from_str(&body_str)
                    .unwrap_or(serde_json::Value::String(body_str));

                let response_json = serde_json::json!({
                    "reqx_echo": true,
                    "timestamp": ts,
                    "method": method,
                    "path": url,
                    "headers": headers,
                    "body": body_value,
                    "query": parse_query(&url),
                });

                let response_body = serde_json::to_string_pretty(&response_json).unwrap_or_else(|_| "{}".to_string());

                let response = tiny_http::Response::from_string(response_body)
                    .with_header("Content-Type: application/json".parse::<tiny_http::Header>().unwrap())
                    .with_header("Access-Control-Allow-Origin: *".parse::<tiny_http::Header>().unwrap());

                let _ = req.respond(response);
            }
            Err(e) => eprintln!("{} {}", "server error:".red(), e),
        }
    }
}

fn colorize_method(method: &str) -> colored::ColoredString {
    match method.to_uppercase().as_str() {
        "GET" => method.green().bold(),
        "POST" => method.blue().bold(),
        "PUT" => method.yellow().bold(),
        "PATCH" => method.magenta().bold(),
        "DELETE" => method.red().bold(),
        "HEAD" => method.cyan().bold(),
        _ => method.white().bold(),
    }
}

fn parse_query(url: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(qs) = url.splitn(2, '?').nth(1) {
        for pair in qs.split('&') {
            if let Some(eq) = pair.find('=') {
                map.insert(pair[..eq].to_string(), pair[eq + 1..].to_string());
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_query_no_query_string() {
        let result = parse_query("/api/users");
        assert!(result.is_empty());
    }

    #[test]
    fn parse_query_single_param() {
        let result = parse_query("/search?q=rust");
        assert_eq!(result.len(), 1);
        assert_eq!(result["q"], "rust");
    }

    #[test]
    fn parse_query_multiple_params() {
        let result = parse_query("/search?q=rust&limit=10&page=2");
        assert_eq!(result.len(), 3);
        assert_eq!(result["q"], "rust");
        assert_eq!(result["limit"], "10");
        assert_eq!(result["page"], "2");
    }

    #[test]
    fn parse_query_empty_query_string() {
        let result = parse_query("/api?");
        assert!(result.is_empty());
    }

    #[test]
    fn parse_query_param_without_value_is_skipped() {
        let result = parse_query("/api?key_only&valid=yes");
        assert_eq!(result.len(), 1);
        assert_eq!(result["valid"], "yes");
    }

    #[test]
    fn parse_query_value_with_equals_sign() {
        let result = parse_query("/api?token=abc=def");
        assert_eq!(result["token"], "abc=def");
    }

    #[test]
    fn parse_query_ignores_path_question_mark() {
        let result = parse_query("/api/v1/users?sort=asc");
        assert_eq!(result.len(), 1);
        assert_eq!(result["sort"], "asc");
    }
}
