use crate::models::{AuthProfile, AuthType, Environment, HistoryEntry, SavedRequest};
use colored::Colorize;
use std::collections::BTreeMap;

pub fn print_response(entry: &HistoryEntry, verbose: bool) {
    let status_str = entry.status_code.to_string();
    let status_colored = match entry.status_code {
        200..=299 => status_str.green().bold(),
        300..=399 => status_str.yellow().bold(),
        400..=499 => status_str.red().bold(),
        500..=599 => status_str.bright_red().bold(),
        _ => status_str.white().bold(),
    };

    println!(
        "\n{} {} {} {} {}",
        "●".cyan(),
        colorize_method(&entry.method),
        entry.url.dimmed(),
        "→".dimmed(),
        status_colored,
    );
    println!("  {} {}ms", "⏱".dimmed(), entry.duration_ms.to_string().cyan());

    if verbose {
        if !entry.headers.is_empty() {
            println!("\n{}", "  ╔ Request Headers".bold());
            for (k, v) in &entry.headers {
                println!("  ║ {}: {}", k.cyan(), v);
            }
        }
        if !entry.response_headers.is_empty() {
            println!("\n{}", "  ╔ Response Headers".bold());
            for (k, v) in &entry.response_headers {
                println!("  ║ {}: {}", k.cyan(), v.dimmed());
            }
        }
    }

    println!();

    if entry.response_body.is_empty() {
        println!("{}", "(empty response body)".dimmed());
        return;
    }

    match serde_json::from_str::<serde_json::Value>(&entry.response_body) {
        Ok(json) => println!("{}", serde_json::to_string_pretty(&json).unwrap()),
        Err(_) => println!("{}", entry.response_body),
    }
}

pub fn print_request_list(requests: &[SavedRequest], active_env: Option<&str>) {
    if requests.is_empty() {
        println!("{}", "No saved requests. Use `reqx save <name> <METHOD> <URL>` to create one.".dimmed());
        return;
    }

    let mut by_collection: BTreeMap<String, Vec<&SavedRequest>> = BTreeMap::new();
    for req in requests {
        let coll = req.collection.clone().unwrap_or_else(|| "default".to_string());
        by_collection.entry(coll).or_default().push(req);
    }

    println!();
    for (collection, reqs) in &by_collection {
        println!("  {} {}", "📁".dimmed(), collection.bold().cyan());
        for req in reqs {
            let desc = req.description.as_deref()
                .map(|d| format!("  — {}", d.dimmed()))
                .unwrap_or_default();
            println!("    {} {:<8} {}{}", colorize_method(&req.method), req.name.bold(), req.url.dimmed(), desc);
        }
        println!();
    }

    if let Some(env) = active_env {
        println!("  {} active env: {}", "●".dimmed(), env.green().bold());
    }
}

pub fn print_request_detail(req: &SavedRequest) {
    println!("\n  {} {}", "Name:".bold(), req.name.cyan().bold());
    println!("  {} {}", "Method:".bold(), colorize_method(&req.method));
    println!("  {} {}", "URL:".bold(), req.url.yellow());
    if let Some(ref desc) = req.description {
        println!("  {} {}", "Description:".bold(), desc);
    }
    if let Some(ref coll) = req.collection {
        println!("  {} {}", "Collection:".bold(), coll.cyan());
    }
    if !req.headers.is_empty() {
        println!("  {}:", "Headers".bold());
        for (k, v) in &req.headers {
            println!("    {}: {}", k.cyan(), v);
        }
    }
    if let Some(ref body) = req.body {
        println!("  {}:", "Body".bold());
        match serde_json::from_str::<serde_json::Value>(body) {
            Ok(json) => {
                for line in serde_json::to_string_pretty(&json).unwrap().lines() {
                    println!("    {}", line);
                }
            }
            Err(_) => println!("    {}", body),
        }
    }
    println!("  {} {}", "Created:".bold(), req.created_at.format("%Y-%m-%d %H:%M UTC").to_string().dimmed());
}

pub fn print_history(entries: &[HistoryEntry], limit: usize) {
    let entries = &entries[..entries.len().min(limit)];

    if entries.is_empty() {
        println!("{}", "No request history yet.".dimmed());
        return;
    }

    println!(
        "\n  {:<4} {:<6} {:<8} {:<8} {:<32} {}",
        "#".bold(), "STATUS".bold(), "METHOD".bold(), "TIME".bold(), "NAME / URL".bold(), "WHEN".bold(),
    );
    println!("  {}", "─".repeat(72).dimmed());

    for (i, entry) in entries.iter().enumerate() {
        let status_str = entry.status_code.to_string();
        let status_colored = match entry.status_code {
            200..=299 => status_str.green(),
            300..=399 => status_str.yellow(),
            400..=499 => status_str.red(),
            500..=599 => status_str.bright_red(),
            _ => status_str.normal(),
        };

        let label = entry.name.as_deref().unwrap_or(entry.url.as_str());
        let label = if label.len() > 30 { format!("{}…", &label[..29]) } else { label.to_string() };
        let ts = entry.timestamp.format("%m-%d %H:%M:%S").to_string();
        let env_tag = entry.environment.as_deref()
            .map(|e| format!("[{}]", e).dimmed().to_string())
            .unwrap_or_default();

        println!(
            "  {:<4} {:<6} {:<8} {:<8} {:<32} {} {}",
            format!("{}", i + 1).dimmed(),
            status_colored,
            colorize_method(&entry.method),
            format!("{}ms", entry.duration_ms).cyan(),
            label,
            ts.dimmed(),
            env_tag,
        );
    }
    println!();
}

pub fn print_env_list(names: &[String], active: Option<&str>) {
    if names.is_empty() {
        println!("{}", "No environments. Use `reqx env new <name>` to create one.".dimmed());
        return;
    }
    println!();
    for name in names {
        let active_marker = if Some(name.as_str()) == active {
            " ← active".green().bold().to_string()
        } else {
            String::new()
        };
        println!("  {}  {}", name.cyan(), active_marker);
    }
    println!();
}

pub fn print_environment(env: &Environment, is_active: bool) {
    let active = if is_active { " (active)".green().to_string() } else { String::new() };
    println!("\n  {}{}", env.name.bold().cyan(), active);
    println!("  {}", "─".repeat(40).dimmed());
    if env.variables.is_empty() {
        println!("  {}", "No variables set.".dimmed());
    } else {
        for (k, v) in &env.variables {
            println!("  {} = {}", k.cyan(), v.yellow());
        }
    }
    println!();
}

pub fn print_auth_profiles(profiles: &[AuthProfile]) {
    if profiles.is_empty() {
        println!("{}", "No auth profiles. Use `reqx auth new` to create one.".dimmed());
        return;
    }
    println!();
    for profile in profiles {
        let type_label = match profile.auth_type {
            AuthType::Bearer => "bearer".blue(),
            AuthType::Basic => "basic".yellow(),
            AuthType::Jwt => "jwt".magenta(),
        };
        let expiry = profile.expires_at
            .map(|t| {
                if t < chrono::Utc::now() {
                    "expired".red().to_string()
                } else {
                    t.format("%Y-%m-%d").to_string().green().to_string()
                }
            })
            .unwrap_or_else(|| "no expiry".dimmed().to_string());
        println!("  {} {} {}", profile.name.bold(), type_label, expiry);
    }
    println!();
}

fn colorize_method(method: &str) -> colored::ColoredString {
    match method.to_uppercase().as_str() {
        "GET" => method.green().bold(),
        "POST" => method.blue().bold(),
        "PUT" => method.yellow().bold(),
        "PATCH" => method.magenta().bold(),
        "DELETE" => method.red().bold(),
        "HEAD" => method.cyan().bold(),
        "OPTIONS" => method.white().bold(),
        _ => method.white().bold(),
    }
}
