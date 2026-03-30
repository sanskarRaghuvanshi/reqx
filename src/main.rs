mod graphql;
mod http;
mod models;
mod output;
mod serve;
mod storage;
mod ws;

use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand};
use colored::Colorize;
use models::{AuthProfile, AuthType, Environment, SavedRequest};
use serde_json::json;
use std::collections::HashMap;
use storage::Storage;
use ws::WsOptions;

#[derive(Parser)]
#[command(
    name = "reqx",
    version,
    about = "A powerful CLI HTTP client — Postman for your terminal",
    long_about = "\
reqx lets you send HTTP requests, save them for reuse, manage per-environment
variables, and browse a full history of past responses — all from the terminal.

Use {{VARIABLE}} placeholders in URLs, headers, and bodies to inject environment values."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Send a one-off HTTP request
    Send(SendArgs),
    /// Save a request for later reuse
    Save(SaveArgs),
    /// Execute a saved request
    Run(RunArgs),
    /// List all saved requests
    List {
        /// Filter by collection name
        #[arg(short, long)]
        collection: Option<String>,
    },
    /// Show full details of a saved request
    Show { name: String },
    /// Delete a saved request
    #[command(alias = "rm")]
    Delete { name: String },
    /// Browse request history
    History(HistoryArgs),
    /// Manage auth profiles
    #[command(subcommand)]
    Auth(AuthCommands),
    /// Manage environments (variables injected into requests)
    #[command(subcommand)]
    Env(EnvCommands),
    /// Start a local echo server for testing requests
    Serve {
        /// Port to listen on (default: 8080)
        #[arg(short, long, default_value_t = 8080)]
        port: u16,
        /// Log headers and body for every request
        #[arg(short, long)]
        verbose: bool,
    },
    /// Export a saved request as a curl command
    Export { name: String },
    /// Import a curl command (optionally save it)
    Import(ImportArgs),
    /// Import a Postman collection JSON file
    #[command(alias = "import-json")]
    ImportCollection(ImportCollectionArgs),
    /// Fetch a GraphQL schema via introspection
    Graphql {
        /// GraphQL endpoint URL
        url: String,
        /// Save the introspection request under this name
        #[arg(short, long)]
        save: Option<String>,
    },
    /// Open an interactive WebSocket session
    Ws(WsArgs),
}

#[derive(Subcommand)]
enum AuthCommands {
    /// Create a new auth profile
    New {
        /// Profile name
        name: String,
        /// Auth type: bearer, basic, or jwt
        r#type: String,
        /// Credentials as a JSON string
        credentials: String,
    },
    /// List all auth profiles
    List,
    /// Show details of an auth profile
    Show { name: String },
    /// Delete an auth profile
    Delete { name: String },
}

#[derive(Args, Clone)]
struct RequestFlags {
    /// HTTP method: GET POST PUT PATCH DELETE HEAD OPTIONS TRACE …
    #[arg(value_name = "METHOD")]
    method: String,

    /// Target URL — supports {{VAR}} placeholders
    #[arg(value_name = "URL")]
    url: String,

    /// Add a request header (repeatable): -H "Content-Type: application/json"
    #[arg(short = 'H', long = "header", value_name = "KEY:VALUE", action = clap::ArgAction::Append)]
    headers: Vec<String>,

    /// Raw request body. Use @filename to read from a file: -d @body.json
    #[arg(short = 'd', long = "data", value_name = "BODY|@FILE")]
    body: Option<String>,

    /// URL-encoded form field (repeatable): --form key=value
    #[arg(short = 'F', long = "form", value_name = "KEY=VALUE", action = clap::ArgAction::Append)]
    form: Vec<String>,

    /// Multipart field or file upload (repeatable): --multipart key=value  or  --multipart file=@path
    #[arg(long = "multipart", value_name = "KEY=VALUE|KEY=@FILE", action = clap::ArgAction::Append)]
    multipart: Vec<String>,

    /// URL query parameter (repeatable): --param page=1
    #[arg(short = 'P', long = "param", value_name = "KEY=VALUE", action = clap::ArgAction::Append)]
    params: Vec<String>,

    /// Basic auth shorthand: --auth user:password
    #[arg(long, value_name = "USER:PASS")]
    auth: Option<String>,

    /// Bearer token shorthand: --bearer TOKEN
    #[arg(long, value_name = "TOKEN")]
    bearer: Option<String>,

    /// Request timeout in seconds
    #[arg(long, default_value_t = 30, value_name = "SECS")]
    timeout: u64,

    /// Accept invalid or self-signed TLS certificates
    #[arg(short = 'k', long)]
    insecure: bool,

    /// Do not follow 3xx redirects
    #[arg(long)]
    no_follow: bool,

    /// Show request and response headers
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Args)]
struct SendArgs {
    #[command(flatten)]
    req: RequestFlags,
    /// Write response body to this file
    #[arg(short, long, value_name = "FILE")]
    output: Option<String>,
}

#[derive(Args)]
struct SaveArgs {
    /// Name for the saved request
    #[arg(value_name = "NAME")]
    name: String,
    #[command(flatten)]
    req: RequestFlags,
    /// Short description shown in listings
    #[arg(long, value_name = "TEXT")]
    desc: Option<String>,
    /// Group the request under this collection name
    #[arg(long, value_name = "COLLECTION")]
    collection: Option<String>,
    /// Execute the request immediately after saving
    #[arg(long)]
    run: bool,
}

#[derive(Args)]
struct RunArgs {
    /// Name of the saved request to execute
    name: String,
    /// Override the active environment for this run only
    #[arg(short, long, value_name = "ENV")]
    env: Option<String>,
    /// Override a variable for this run: --var KEY=VALUE (repeatable)
    #[arg(long = "var", value_name = "KEY=VALUE", action = clap::ArgAction::Append)]
    vars: Vec<String>,
    /// Show request and response headers
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Args)]
struct HistoryArgs {
    /// Number of history entries to display
    #[arg(short, long, default_value_t = 20)]
    limit: usize,
    /// Wipe the entire history
    #[arg(long)]
    clear: bool,
    /// Re-display the full response for history entry N
    #[arg(long, value_name = "N")]
    show: Option<usize>,
}

#[derive(Subcommand)]
enum EnvCommands {
    /// Create a new environment
    New {
        /// Environment name: dev, staging, prod …
        name: String,
    },
    /// Set or update a variable in an environment
    Set {
        /// Environment name
        env: String,
        /// Assignment in KEY=VALUE format
        #[arg(value_name = "KEY=VALUE")]
        assignment: String,
    },
    /// Remove a variable from an environment
    Unset {
        /// Environment name
        env: String,
        /// Variable name to remove
        key: String,
    },
    /// Activate an environment (applied to all subsequent requests)
    Use {
        /// Environment name
        name: String,
    },
    /// Deactivate the current environment
    Clear,
    /// List all environments
    List,
    /// Show all variables in an environment
    Show {
        /// Environment name
        name: String,
    },
    /// Delete an environment
    Delete {
        /// Environment name
        name: String,
    },
}

#[derive(Args)]
struct ImportArgs {
    /// The curl command to import — wrap in quotes
    #[arg(value_name = "CURL_COMMAND")]
    curl_cmd: String,
    /// Save the parsed request under this name
    #[arg(long, value_name = "NAME")]
    save: Option<String>,
    /// Execute the request after importing
    #[arg(long)]
    run: bool,
}

#[derive(Args)]
struct ImportCollectionArgs {
    /// Path to the Postman collection JSON file
    path: String,
    /// Override the collection name (default: filename without extension)
    #[arg(short, long)]
    collection: Option<String>,
}

#[derive(Args)]
struct WsArgs {
    /// WebSocket URL: ws:// or wss://
    url: String,
    /// Add a handshake header (repeatable): -H "Authorization: Bearer TOKEN"
    #[arg(short = 'H', long = "header", value_name = "KEY:VALUE", action = clap::ArgAction::Append)]
    headers: Vec<String>,
    /// Log sent and received frames
    #[arg(short, long)]
    verbose: bool,
}

fn main() {
    #[cfg(windows)]
    let _ = colored::control::set_virtual_terminal(true);

    if let Err(e) = run() {
        eprintln!("{} {:#}", "error:".red().bold(), e);
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let storage = Storage::new()?;

    match cli.command {
        Commands::Send(args) => cmd_send(&storage, &args.req, args.output.as_deref()),
        Commands::Save(args) => cmd_save(&storage, args),
        Commands::Run(args) => cmd_run(&storage, args),
        Commands::List { collection } => cmd_list(&storage, collection.as_deref()),
        Commands::Show { name } => cmd_show(&storage, &name),
        Commands::Delete { name } => cmd_delete(&storage, &name),
        Commands::History(args) => cmd_history(&storage, args),
        Commands::Auth(sub) => cmd_auth(&storage, sub),
        Commands::Env(sub) => cmd_env(&storage, sub),
        Commands::Serve { port, verbose } => serve::run(Some(port), verbose),
        Commands::Export { name } => cmd_export(&storage, &name),
        Commands::Import(args) => cmd_import(&storage, args),
        Commands::ImportCollection(args) => cmd_import_collection(&storage, args),
        Commands::Graphql { url, save } => cmd_graphql(&storage, &url, save.as_deref()),
        Commands::Ws(args) => cmd_ws(&storage, args),
    }
}

fn cmd_send(storage: &Storage, flags: &RequestFlags, output_file: Option<&str>) -> Result<()> {
    let config = storage.load_config()?;
    let env = resolve_env(storage, config.active_environment.as_deref())?;
    let opts = build_request_opts(flags, env.as_ref(), &HashMap::new())?;
    let env_name = config.active_environment.clone();

    println!(
        "{} {} {}{}",
        "→".cyan().bold(),
        flags.method.to_uppercase().bold(),
        flags.url.dimmed(),
        if flags.insecure { " [insecure]".yellow().to_string() } else { String::new() }
    );

    let result = http::execute(opts, None, env_name)?;
    storage.push_history(result.entry.clone())?;
    output::print_response(&result.entry, flags.verbose);

    if let Some(file) = output_file {
        std::fs::write(file, &result.entry.response_body)?;
        println!("\n{} saved to {}", "Response".dimmed(), file.cyan());
    }
    Ok(())
}

fn cmd_save(storage: &Storage, args: SaveArgs) -> Result<()> {
    let mut headers = parse_headers(&args.req.headers)?;

    if let Some(ref auth_str) = args.req.auth {
        let colon = auth_str.find(':').with_context(|| format!("--auth '{}': expected USER:PASS", auth_str))?;
        use base64::Engine;
        let encoded = base64::engine::general_purpose::STANDARD
            .encode(format!("{}:{}", &auth_str[..colon], &auth_str[colon + 1..]));
        headers.entry("Authorization".to_string()).or_insert_with(|| format!("Basic {}", encoded));
    }
    if let Some(ref token) = args.req.bearer {
        headers.entry("Authorization".to_string()).or_insert_with(|| format!("Bearer {}", token));
    }

    let body: Option<String> = if !args.req.form.is_empty() {
        headers.entry("Content-Type".to_string()).or_insert_with(|| "application/x-www-form-urlencoded".to_string());
        Some(args.req.form.iter().map(|f| {
            let eq = f.find('=').unwrap_or(f.len());
            format!("{}={}", &f[..eq], &f[eq + 1..])
        }).collect::<Vec<_>>().join("&"))
    } else if let Some(ref raw) = args.req.body {
        if let Some(path) = raw.strip_prefix('@') {
            Some(std::fs::read_to_string(path).with_context(|| format!("Cannot read file '{}'", path))?)
        } else {
            Some(raw.clone())
        }
    } else {
        None
    };

    let url = if !args.req.params.is_empty() {
        let qs = args.req.params.iter().filter_map(|p| {
            let eq = p.find('=')?;
            Some(format!("{}={}", &p[..eq], &p[eq + 1..]))
        }).collect::<Vec<_>>().join("&");
        if args.req.url.contains('?') { format!("{}&{}", args.req.url, qs) } else { format!("{}?{}", args.req.url, qs) }
    } else {
        args.req.url.clone()
    };

    let req = SavedRequest::new(args.name.clone(), args.req.method.to_uppercase(), url, headers, body, args.desc.clone(), args.collection.clone());
    let updated = storage.upsert_request(req)?;
    println!("{} {} '{}'", "✓".green().bold(), if updated { "Updated" } else { "Saved" }.green(), args.name.bold());

    if args.run {
        cmd_run(storage, RunArgs { name: args.name, env: None, vars: vec![], verbose: args.req.verbose })?;
    }
    Ok(())
}

fn cmd_run(storage: &Storage, args: RunArgs) -> Result<()> {
    let req = storage.get_request(&args.name)?.with_context(|| format!("No saved request named '{}'", args.name))?;

    let config = storage.load_config()?;
    let env_name = args.env.as_deref().or(config.active_environment.as_deref());
    let env = resolve_env(storage, env_name)?;
    let extra = parse_kv_pairs(&args.vars)?;

    let url = http::substitute_vars(&req.url, env.as_ref(), &extra);
    let headers: HashMap<String, String> = req.headers.iter()
        .map(|(k, v)| (k.clone(), http::substitute_vars(v, env.as_ref(), &extra)))
        .collect();
    let body = req.body.as_deref()
        .map(|b| http::substitute_vars(b, env.as_ref(), &extra))
        .map(http::BodyType::Raw)
        .unwrap_or(http::BodyType::None);

    println!(
        "{} {} {} {}",
        "→".cyan().bold(),
        req.method.bold(),
        url.dimmed(),
        env_name.map(|e| format!("[env:{}]", e).dimmed().to_string()).unwrap_or_default()
    );

    let opts = http::RequestOptions {
        method: req.method.clone(),
        url,
        headers,
        body,
        params: vec![],
        auth: None,
        bearer: None,
        timeout_secs: 30,
        insecure: false,
        follow_redirects: true,
    };

    let result = http::execute(opts, Some(args.name), env_name.map(str::to_owned))?;
    storage.push_history(result.entry.clone())?;
    output::print_response(&result.entry, args.verbose);
    Ok(())
}

fn cmd_list(storage: &Storage, collection_filter: Option<&str>) -> Result<()> {
    let mut requests = storage.load_requests()?;
    if let Some(coll) = collection_filter {
        requests.retain(|r| r.collection.as_deref() == Some(coll));
    }
    let config = storage.load_config()?;
    output::print_request_list(&requests, config.active_environment.as_deref());
    Ok(())
}

fn cmd_show(storage: &Storage, name: &str) -> Result<()> {
    let req = storage.get_request(name)?.with_context(|| format!("No saved request named '{}'", name))?;
    output::print_request_detail(&req);
    Ok(())
}

fn cmd_delete(storage: &Storage, name: &str) -> Result<()> {
    if storage.delete_request(name)? {
        println!("{} Deleted '{}'", "✓".green().bold(), name.bold());
    } else {
        bail!("No saved request named '{}'", name);
    }
    Ok(())
}

fn cmd_history(storage: &Storage, args: HistoryArgs) -> Result<()> {
    if args.clear {
        storage.clear_history()?;
        println!("{} History cleared.", "✓".green().bold());
        return Ok(());
    }
    let history = storage.load_history()?;
    if let Some(n) = args.show {
        let entry = history.get(n.saturating_sub(1)).with_context(|| format!("No history entry #{}", n))?;
        output::print_response(entry, true);
        return Ok(());
    }
    output::print_history(&history, args.limit);
    Ok(())
}

fn cmd_auth(storage: &Storage, sub: AuthCommands) -> Result<()> {
    match sub {
        AuthCommands::New { name, r#type, credentials } => {
            let auth_type = match r#type.as_str() {
                "bearer" => AuthType::Bearer,
                "basic" => AuthType::Basic,
                "jwt" => AuthType::Jwt,
                _ => bail!("Unknown auth type '{}'. Use: bearer, basic, jwt", r#type),
            };
            let creds: serde_json::Value = serde_json::from_str(&credentials).context("credentials must be valid JSON")?;
            storage.upsert_auth_profile(AuthProfile::new(name.clone(), auth_type, creds))?;
            println!("{} Created auth profile '{}'", "✓".green().bold(), name.bold());
        }
        AuthCommands::List => output::print_auth_profiles(&storage.load_auth_profiles()?),
        AuthCommands::Show { name } => {
            let p = storage.get_auth_profile(&name)?.with_context(|| format!("Profile '{}' not found", name))?;
            println!("{} {}", "Name:".bold(), p.name.cyan());
            println!("{} {:?}", "Type:".bold(), p.auth_type);
            println!("{} {}", "Expires:".bold(), p.expires_at.map_or("never".to_string(), |t| t.to_rfc3339()));
            println!("{}", serde_json::to_string_pretty(&p.credentials).unwrap_or_default());
        }
        AuthCommands::Delete { name } => {
            if storage.delete_auth_profile(&name)? {
                println!("{} Deleted profile '{}'", "✓".green().bold(), name.bold());
            } else {
                bail!("Profile '{}' not found", name);
            }
        }
    }
    Ok(())
}

fn cmd_env(storage: &Storage, sub: EnvCommands) -> Result<()> {
    match sub {
        EnvCommands::New { name } => {
            if storage.load_environment(&name)?.is_some() { bail!("Environment '{}' already exists", name); }
            storage.save_environment(&Environment::new(name.clone()))?;
            println!("{} Created environment '{}'", "✓".green().bold(), name.bold());
        }
        EnvCommands::Set { env, assignment } => {
            let (key, value) = split_kv(&assignment).with_context(|| format!("Expected KEY=VALUE, got '{}'", assignment))?;
            let mut e = storage.load_environment(&env)?.with_context(|| format!("Environment '{}' not found", env))?;
            e.variables.insert(key.to_owned(), value.to_owned());
            storage.save_environment(&e)?;
            println!("{} {} = {} (in '{}')", "✓".green().bold(), key.cyan(), value.yellow(), env.bold());
        }
        EnvCommands::Unset { env, key } => {
            let mut e = storage.load_environment(&env)?.with_context(|| format!("Environment '{}' not found", env))?;
            if e.variables.remove(&key).is_some() {
                storage.save_environment(&e)?;
                println!("{} Removed '{}' from '{}'", "✓".green().bold(), key.cyan(), env.bold());
            } else {
                bail!("Variable '{}' not found in '{}'", key, env);
            }
        }
        EnvCommands::Use { name } => {
            if storage.load_environment(&name)?.is_none() { bail!("Environment '{}' not found", name); }
            let mut config = storage.load_config()?;
            config.active_environment = Some(name.clone());
            storage.save_config(&config)?;
            println!("{} Now using environment '{}'", "✓".green().bold(), name.bold());
        }
        EnvCommands::Clear => {
            let mut config = storage.load_config()?;
            match config.active_environment.take() {
                Some(name) => { storage.save_config(&config)?; println!("{} Deactivated '{}'", "✓".green().bold(), name.bold()); }
                None => println!("{}", "No active environment was set.".dimmed()),
            }
        }
        EnvCommands::List => {
            let names = storage.list_environment_names()?;
            let config = storage.load_config()?;
            output::print_env_list(&names, config.active_environment.as_deref());
        }
        EnvCommands::Show { name } => {
            let env = storage.load_environment(&name)?.with_context(|| format!("Environment '{}' not found", name))?;
            let config = storage.load_config()?;
            output::print_environment(&env, config.active_environment.as_deref() == Some(&name));
        }
        EnvCommands::Delete { name } => {
            if storage.delete_environment(&name)? {
                let mut config = storage.load_config()?;
                if config.active_environment.as_deref() == Some(&name) {
                    config.active_environment = None;
                    storage.save_config(&config)?;
                }
                println!("{} Deleted environment '{}'", "✓".green().bold(), name.bold());
            } else {
                bail!("Environment '{}' not found", name);
            }
        }
    }
    Ok(())
}

fn cmd_export(storage: &Storage, name: &str) -> Result<()> {
    let req = storage.get_request(name)?.with_context(|| format!("No saved request named '{}'", name))?;
    println!("\n{}\n", http::to_curl(&req.method, &req.url, &req.headers, req.body.as_deref()).yellow());
    Ok(())
}

fn cmd_import(storage: &Storage, args: ImportArgs) -> Result<()> {
    let (method, url, headers, body) = http::parse_curl(&args.curl_cmd)?;
    println!("{} Parsed: {} {}", "✓".green().bold(), method.bold(), url.dimmed());

    if let Some(ref name) = args.save {
        storage.upsert_request(SavedRequest::new(name.clone(), method.clone(), url.clone(), headers.clone(), body.clone(), None, None))?;
        println!("{} Saved as '{}'", "✓".green().bold(), name.bold());
    }

    if args.run {
        let flags = RequestFlags {
            method, url,
            headers: headers.iter().map(|(k, v)| format!("{}: {}", k, v)).collect(),
            body, form: vec![], multipart: vec![], params: vec![],
            auth: None, bearer: None, timeout: 30, insecure: false, no_follow: false, verbose: false,
        };
        cmd_send(storage, &flags, None)?;
    }
    Ok(())
}

fn cmd_import_collection(storage: &Storage, args: ImportCollectionArgs) -> Result<()> {
    let content = std::fs::read_to_string(&args.path).context("Cannot read collection file")?;
    let postman: models::PostmanCollection = serde_json::from_str(&content).context("Invalid Postman collection JSON")?;
    let prefix = args.collection.unwrap_or_else(|| {
        std::path::Path::new(&args.path).file_stem().and_then(|s| s.to_str()).unwrap_or("imported").to_string()
    });
    let mut imported = 0usize;
    import_items(storage, &postman.item, &prefix, &mut imported)?;
    println!("{} Imported {} requests into collection '{}'", "✓".green().bold(), imported, prefix.bold());
    Ok(())
}

fn import_items(storage: &Storage, items: &[models::PostmanItem], prefix: &str, count: &mut usize) -> Result<()> {
    for item in items {
        let name = format!("{}-{}", prefix, item.name.replace(['/', ' ', ':'], "-"));
        storage.upsert_request(SavedRequest::new(
            name,
            item.request.method.clone(),
            item.request.url.raw.clone(),
            item.request.header.iter().map(|h| (h.key.clone(), h.value.clone())).collect(),
            item.request.body.as_ref().and_then(|b| b.raw.clone()),
            None,
            Some(prefix.to_string()),
        ))?;
        *count += 1;
        import_items(storage, &item.item, prefix, count)?;
    }
    Ok(())
}

fn cmd_graphql(storage: &Storage, url: &str, save: Option<&str>) -> Result<()> {
    let schema = graphql::introspect(url)?;
    let type_count = schema["data"]["__schema"]["types"].as_array().map(|a| a.len()).unwrap_or(0);
    println!("{} GraphQL schema fetched ({} types)", "✓".green().bold(), type_count);

    if let Some(name) = save {
        let mut headers = HashMap::new();
        headers.insert("Content-Type".to_string(), "application/json".to_string());
        let body = serde_json::to_string(&json!({"query": graphql::INTROSPECTION_QUERY})).unwrap();
        storage.upsert_request(SavedRequest::new(
            name.to_string(), "POST".to_string(), url.to_string(),
            headers, Some(body), Some("GraphQL introspection".to_string()), None,
        ))?;
        println!("{} Saved as '{}'", "✓".green().bold(), name.bold());
    }
    Ok(())
}

fn cmd_ws(storage: &Storage, args: WsArgs) -> Result<()> {
    let config = storage.load_config()?;
    let env_name = config.active_environment.clone();
    let env = resolve_env(storage, env_name.as_deref())?;
    let extra = HashMap::new();

    let url = http::substitute_vars(&args.url, env.as_ref(), &extra);
    let headers: HashMap<String, String> = parse_headers(&args.headers)?
        .into_iter()
        .map(|(k, v)| (k, http::substitute_vars(&v, env.as_ref(), &extra)))
        .collect();

    println!("{} {}", "Connecting to".cyan(), url.bold());

    let opts = WsOptions { url, headers, verbose: args.verbose };
    tokio::runtime::Runtime::new()?.block_on(ws::ws_connect(opts, env_name.as_deref()))?;
    Ok(())
}

fn parse_headers(raw: &[String]) -> Result<HashMap<String, String>> {
    let mut map = HashMap::new();
    for h in raw {
        let (k, v) = split_header(h).with_context(|| format!("Invalid header '{}' — expected Key: Value", h))?;
        map.insert(k.to_owned(), v.to_owned());
    }
    Ok(map)
}

fn parse_kv_pairs(raw: &[String]) -> Result<HashMap<String, String>> {
    let mut map = HashMap::new();
    for item in raw {
        let (k, v) = split_kv(item).with_context(|| format!("Invalid variable '{}' — expected KEY=VALUE", item))?;
        map.insert(k.to_owned(), v.to_owned());
    }
    Ok(map)
}

fn split_header(s: &str) -> Option<(&str, &str)> {
    s.find(':').map(|pos| (s[..pos].trim(), s[pos + 1..].trim()))
}

fn split_kv(s: &str) -> Option<(&str, &str)> {
    s.find('=').map(|pos| (&s[..pos], &s[pos + 1..]))
}

fn resolve_env(storage: &Storage, name: Option<&str>) -> Result<Option<Environment>> {
    match name {
        Some(n) => storage.load_environment(n),
        None => Ok(None),
    }
}

fn build_body(flags: &RequestFlags, headers: &mut HashMap<String, String>) -> Result<http::BodyType> {
    if !flags.multipart.is_empty() {
        let mut fields = vec![];
        for item in &flags.multipart {
            let eq = item.find('=').with_context(|| format!("--multipart '{}': expected KEY=VALUE or KEY=@FILE", item))?;
            let name = item[..eq].to_string();
            let val = &item[eq + 1..];
            let value = if let Some(path) = val.strip_prefix('@') {
                http::MultipartValue::File(path.into())
            } else {
                http::MultipartValue::Text(val.to_string())
            };
            fields.push(http::MultipartField { name, value });
        }
        return Ok(http::BodyType::Multipart(fields));
    }

    if !flags.form.is_empty() {
        let mut fields = vec![];
        for item in &flags.form {
            let eq = item.find('=').with_context(|| format!("--form '{}': expected KEY=VALUE", item))?;
            fields.push((item[..eq].to_string(), item[eq + 1..].to_string()));
        }
        headers.entry("Content-Type".to_string()).or_insert_with(|| "application/x-www-form-urlencoded".to_string());
        return Ok(http::BodyType::Form(fields));
    }

    if let Some(ref raw) = flags.body {
        if let Some(path) = raw.strip_prefix('@') {
            return Ok(http::BodyType::Raw(std::fs::read_to_string(path).with_context(|| format!("Cannot read file '{}'", path))?));
        }
        return Ok(http::BodyType::Raw(raw.clone()));
    }

    Ok(http::BodyType::None)
}

fn build_request_opts(flags: &RequestFlags, env: Option<&Environment>, extra_vars: &HashMap<String, String>) -> Result<http::RequestOptions> {
    let url = http::substitute_vars(&flags.url, env, extra_vars);

    let mut headers: HashMap<String, String> = parse_headers(&flags.headers)?
        .into_iter()
        .map(|(k, v)| (k, http::substitute_vars(&v, env, extra_vars)))
        .collect();

    let auth = flags.auth.as_deref().map(|s| {
        let colon = s.find(':').with_context(|| format!("--auth '{}': expected USER:PASS", s))?;
        Ok::<_, anyhow::Error>(http::BasicAuth { user: s[..colon].to_string(), pass: s[colon + 1..].to_string() })
    }).transpose()?;

    let params: Vec<(String, String)> = flags.params.iter().map(|p| {
        let eq = p.find('=').with_context(|| format!("--param '{}': expected KEY=VALUE", p))?;
        Ok((p[..eq].to_string(), http::substitute_vars(&p[eq + 1..], env, extra_vars)))
    }).collect::<Result<_>>()?;

    let body = build_body(flags, &mut headers)?;

    Ok(http::RequestOptions {
        method: flags.method.to_uppercase(),
        url,
        headers,
        body,
        params,
        auth,
        bearer: flags.bearer.clone(),
        timeout_secs: flags.timeout,
        insecure: flags.insecure,
        follow_redirects: !flags.no_follow,
    })
}
