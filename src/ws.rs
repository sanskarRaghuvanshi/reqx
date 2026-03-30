use anyhow::{Context, Result};
use colored::Colorize;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::collections::HashMap;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug)]
pub struct WsOptions {
    pub url: String,
    pub headers: HashMap<String, String>,
    pub verbose: bool,
}

pub async fn ws_connect(opts: WsOptions, env_name: Option<&str>) -> Result<()> {
    let mut request = (&opts.url[..]).into_client_request()?;

    for (k, v) in &opts.headers {
        let name = HeaderName::from_bytes(k.as_bytes()).context("Invalid header name")?;
        let value = HeaderValue::from_str(v).context("Invalid header value")?;
        request.headers_mut().insert(name, value);
    }

    let (ws_stream, response) = connect_async(request).await.context("WebSocket handshake failed")?;

    println!("{} {}", "Connected.".green().bold(), format!("(HTTP {})", response.status()).dimmed());

    if let Some(name) = env_name {
        println!("Environment: {}", name.cyan());
    }

    let (mut write, mut read) = ws_stream.split();
    let mut stdin = BufReader::new(tokio::io::stdin()).lines();

    println!("{}", "Type a message and press Enter to send. Ctrl+C to exit.".dimmed());

    loop {
        tokio::select! {
            line_res = stdin.next_line() => {
                match line_res {
                    Ok(Some(line)) if !line.trim().is_empty() => {
                        if opts.verbose {
                            println!("{} {}", "→".cyan(), line.dimmed());
                        }
                        let _ = write.send(Message::Text(line.into())).await;
                    }
                    _ => {}
                }
            }
            Some(msg) = read.next() => {
                match msg {
                    Ok(Message::Text(text)) => {
                        match serde_json::from_str::<Value>(&text) {
                            Ok(json) => println!("{}", serde_json::to_string_pretty(&json).unwrap_or_else(|_| text.to_string())),
                            Err(_) => println!("{}", text),
                        }
                    }
                    Ok(Message::Binary(bin)) => {
                        println!("{}", format!("[binary {} bytes]", bin.len()).dimmed());
                    }
                    Ok(Message::Close(_)) => {
                        println!("{}", "Connection closed by server.".yellow());
                        break;
                    }
                    Err(e) => {
                        eprintln!("{} {}", "ws error:".red(), e);
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
