use assert_cmd::Command;
use predicates::str::contains;
use std::fs;
use tempfile::TempDir;

fn cmd(tmp: &TempDir) -> Command {
    let mut c = Command::cargo_bin("reqx").unwrap();
    c.env("REQX_DATA_DIR", tmp.path());
    c
}

fn tmp() -> TempDir {
    TempDir::new().unwrap()
}

#[test]
fn help_flag() {
    Command::cargo_bin("reqx").unwrap().arg("--help").assert().success();
}

#[test]
fn version_flag() {
    Command::cargo_bin("reqx").unwrap()
        .arg("--version")
        .assert()
        .success()
        .stdout(contains("reqx"));
}

#[test]
fn list_empty() {
    let t = tmp();
    cmd(&t).arg("list").assert().success().stdout(contains("No saved requests"));
}

#[test]
fn history_empty() {
    let t = tmp();
    cmd(&t).arg("history").assert().success().stdout(contains("No request history yet"));
}

#[test]
fn env_list_empty() {
    let t = tmp();
    cmd(&t).args(["env", "list"]).assert().success().stdout(contains("No environments"));
}

#[test]
fn auth_list_empty() {
    let t = tmp();
    cmd(&t).args(["auth", "list"]).assert().success().stdout(contains("No auth profiles"));
}

#[test]
fn save_and_list_request() {
    let t = tmp();
    cmd(&t)
        .args(["save", "get-users", "GET", "https://api.example.com/users"])
        .assert()
        .success()
        .stdout(contains("get-users"));

    cmd(&t)
        .arg("list")
        .assert()
        .success()
        .stdout(contains("get-users"));
}

#[test]
fn save_and_show_request() {
    let t = tmp();
    cmd(&t)
        .args(["save", "my-req", "POST", "https://api.example.com/posts",
               "-H", "Content-Type: application/json",
               "-d", r#"{"title":"hello"}"#])
        .assert()
        .success();

    cmd(&t)
        .args(["show", "my-req"])
        .assert()
        .success()
        .stdout(contains("my-req"))
        .stdout(contains("POST"))
        .stdout(contains("https://api.example.com/posts"));
}

#[test]
fn save_with_collection_and_description() {
    let t = tmp();
    cmd(&t)
        .args([
            "save", "get-posts", "GET", "https://api.example.com/posts",
            "--collection", "Blog API",
            "--desc", "Fetch all posts",
        ])
        .assert()
        .success();

    cmd(&t)
        .args(["show", "get-posts"])
        .assert()
        .success()
        .stdout(contains("Blog API"))
        .stdout(contains("Fetch all posts"));
}

#[test]
fn list_filter_by_collection() {
    let t = tmp();
    cmd(&t).args(["save", "req-a", "GET", "https://example.com/a", "--collection", "Alpha"]).assert().success();
    cmd(&t).args(["save", "req-b", "GET", "https://example.com/b", "--collection", "Beta"]).assert().success();

    let out = cmd(&t).args(["list", "--collection", "Alpha"]).assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("req-a"));
    assert!(!stdout.contains("req-b"));
}

#[test]
fn delete_request() {
    let t = tmp();
    cmd(&t).args(["save", "to-delete", "GET", "https://example.com"]).assert().success();
    cmd(&t).args(["delete", "to-delete"]).assert().success().stdout(contains("to-delete"));
    cmd(&t).arg("list").assert().success().stdout(contains("No saved requests"));
}

#[test]
fn delete_alias_rm() {
    let t = tmp();
    cmd(&t).args(["save", "rm-me", "GET", "https://example.com"]).assert().success();
    cmd(&t).args(["rm", "rm-me"]).assert().success();
    cmd(&t).arg("list").assert().success().stdout(contains("No saved requests"));
}

#[test]
fn delete_nonexistent_request_fails() {
    let t = tmp();
    cmd(&t).args(["delete", "ghost"]).assert().failure();
}

#[test]
fn show_nonexistent_request_fails() {
    let t = tmp();
    cmd(&t).args(["show", "ghost"]).assert().failure();
}

#[test]
fn export_saved_request_as_curl() {
    let t = tmp();
    cmd(&t)
        .args(["save", "export-me", "POST", "https://api.example.com/data",
               "-H", "Content-Type: application/json",
               "-d", r#"{"key":"value"}"#])
        .assert()
        .success();

    cmd(&t)
        .args(["export", "export-me"])
        .assert()
        .success()
        .stdout(contains("curl"))
        .stdout(contains("https://api.example.com/data"))
        .stdout(contains("Content-Type"));
}

#[test]
fn export_nonexistent_fails() {
    let t = tmp();
    cmd(&t).args(["export", "ghost"]).assert().failure();
}

#[test]
fn import_curl_basic() {
    let t = tmp();
    cmd(&t)
        .args(["import", "curl https://example.com"])
        .assert()
        .success()
        .stdout(contains("https://example.com"));
}

#[test]
fn import_curl_and_save() {
    let t = tmp();
    cmd(&t)
        .args(["import", "curl -X POST https://api.example.com/items -H 'Content-Type: application/json'",
               "--save", "imported-req"])
        .assert()
        .success()
        .stdout(contains("imported-req"));

    cmd(&t).args(["show", "imported-req"]).assert().success().stdout(contains("POST"));
}

#[test]
fn import_curl_invalid_no_url_fails() {
    let t = tmp();
    cmd(&t).args(["import", "curl -X GET"]).assert().failure();
}

#[test]
fn env_new_and_show() {
    let t = tmp();
    cmd(&t).args(["env", "new", "dev"]).assert().success().stdout(contains("dev"));
    cmd(&t).args(["env", "show", "dev"]).assert().success().stdout(contains("dev"));
}

#[test]
fn env_set_and_show_variable() {
    let t = tmp();
    cmd(&t).args(["env", "new", "dev"]).assert().success();
    cmd(&t).args(["env", "set", "dev", "BASE_URL=https://dev.example.com"]).assert().success();
    cmd(&t)
        .args(["env", "show", "dev"])
        .assert()
        .success()
        .stdout(contains("BASE_URL"))
        .stdout(contains("https://dev.example.com"));
}

#[test]
fn env_set_multiple_variables() {
    let t = tmp();
    cmd(&t).args(["env", "new", "staging"]).assert().success();
    cmd(&t).args(["env", "set", "staging", "HOST=staging.example.com"]).assert().success();
    cmd(&t).args(["env", "set", "staging", "TOKEN=staging-secret"]).assert().success();
    let out = cmd(&t).args(["env", "show", "staging"]).assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("HOST"));
    assert!(stdout.contains("TOKEN"));
}

#[test]
fn env_unset_variable() {
    let t = tmp();
    cmd(&t).args(["env", "new", "dev"]).assert().success();
    cmd(&t).args(["env", "set", "dev", "TOKEN=abc"]).assert().success();
    cmd(&t).args(["env", "unset", "dev", "TOKEN"]).assert().success();
    let out = cmd(&t).args(["env", "show", "dev"]).assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(!stdout.contains("TOKEN"));
}

#[test]
fn env_use_and_clear() {
    let t = tmp();
    cmd(&t).args(["env", "new", "prod"]).assert().success();
    cmd(&t).args(["env", "use", "prod"]).assert().success().stdout(contains("prod"));
    cmd(&t).args(["env", "clear"]).assert().success();
}

#[test]
fn env_delete() {
    let t = tmp();
    cmd(&t).args(["env", "new", "temp"]).assert().success();
    cmd(&t).args(["env", "delete", "temp"]).assert().success().stdout(contains("temp"));
    cmd(&t).args(["env", "list"]).assert().success().stdout(contains("No environments"));
}

#[test]
fn env_list_shows_all() {
    let t = tmp();
    cmd(&t).args(["env", "new", "alpha"]).assert().success();
    cmd(&t).args(["env", "new", "beta"]).assert().success();
    let out = cmd(&t).args(["env", "list"]).assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("alpha"));
    assert!(stdout.contains("beta"));
}

#[test]
fn env_new_duplicate_fails() {
    let t = tmp();
    cmd(&t).args(["env", "new", "dev"]).assert().success();
    cmd(&t).args(["env", "new", "dev"]).assert().failure();
}

#[test]
fn auth_new_bearer() {
    let t = tmp();
    cmd(&t)
        .args(["auth", "new", "github", "bearer", r#"{"token":"ghp_xxx"}"#])
        .assert()
        .success()
        .stdout(contains("github"));
}

#[test]
fn auth_new_basic() {
    let t = tmp();
    cmd(&t)
        .args(["auth", "new", "internal", "basic", r#"{"user":"admin","pass":"secret"}"#])
        .assert()
        .success();
}

#[test]
fn auth_list_shows_profiles() {
    let t = tmp();
    cmd(&t).args(["auth", "new", "p1", "bearer", r#"{"token":"t1"}"#]).assert().success();
    cmd(&t).args(["auth", "new", "p2", "basic", r#"{"user":"u","pass":"p"}"#]).assert().success();
    let out = cmd(&t).args(["auth", "list"]).assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("p1"));
    assert!(stdout.contains("p2"));
}

#[test]
fn auth_show_profile() {
    let t = tmp();
    cmd(&t).args(["auth", "new", "gh", "bearer", r#"{"token":"ghp_abc"}"#]).assert().success();
    cmd(&t).args(["auth", "show", "gh"]).assert().success().stdout(contains("gh"));
}

#[test]
fn auth_delete_profile() {
    let t = tmp();
    cmd(&t).args(["auth", "new", "temp-auth", "bearer", r#"{"token":"x"}"#]).assert().success();
    cmd(&t).args(["auth", "delete", "temp-auth"]).assert().success().stdout(contains("temp-auth"));
    cmd(&t).args(["auth", "list"]).assert().success().stdout(contains("No auth profiles"));
}

#[test]
fn auth_delete_nonexistent_fails() {
    let t = tmp();
    cmd(&t).args(["auth", "delete", "ghost"]).assert().failure();
}

#[test]
fn history_clear() {
    let t = tmp();
    cmd(&t).args(["history", "--clear"]).assert().success();
    cmd(&t).args(["history"]).assert().success().stdout(contains("No request history yet"));
}

#[test]
fn import_collection_from_json() {
    let t = tmp();
    let json = serde_json::json!({
        "info": {
            "name": "Test Collection",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": [
            {
                "name": "get-items",
                "request": {
                    "method": "GET",
                    "header": [{"key": "Accept", "value": "application/json"}],
                    "body": null,
                    "url": {"raw": "https://api.example.com/items", "query": []}
                },
                "item": []
            },
            {
                "name": "create-item",
                "request": {
                    "method": "POST",
                    "header": [{"key": "Content-Type", "value": "application/json"}],
                    "body": {"mode": "raw", "raw": "{\"name\":\"test\"}"},
                    "url": {"raw": "https://api.example.com/items", "query": []}
                },
                "item": []
            }
        ]
    });

    let collection_path = t.path().join("collection.json");
    fs::write(&collection_path, json.to_string()).unwrap();

    cmd(&t)
        .args(["import-collection", collection_path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(contains("Imported 2 requests"));

    cmd(&t).arg("list").assert().success()
        .stdout(contains("get-items"))
        .stdout(contains("create-item"));
}

#[test]
fn save_with_bearer_shorthand() {
    let t = tmp();
    cmd(&t)
        .args(["save", "auth-req", "GET", "https://api.example.com/me",
               "--bearer", "mytoken123"])
        .assert()
        .success();

    cmd(&t).args(["show", "auth-req"]).assert().success().stdout(contains("auth-req"));
}

#[test]
fn save_with_query_params() {
    let t = tmp();
    cmd(&t)
        .args(["save", "search", "GET", "https://api.example.com/search",
               "-P", "q=rust", "-P", "limit=10"])
        .assert()
        .success();

    cmd(&t).args(["show", "search"]).assert().success().stdout(contains("search"));
}

#[test]
fn save_updates_existing_request() {
    let t = tmp();
    cmd(&t).args(["save", "my-req", "GET", "https://example.com/v1"]).assert().success();
    cmd(&t)
        .args(["save", "my-req", "POST", "https://example.com/v2"])
        .assert()
        .success()
        .stdout(contains("Updated"));

    cmd(&t).args(["show", "my-req"]).assert().success()
        .stdout(contains("POST"))
        .stdout(contains("https://example.com/v2"));
}

#[test]
fn env_active_shown_in_list() {
    let t = tmp();
    cmd(&t).args(["env", "new", "prod"]).assert().success();
    cmd(&t).args(["env", "use", "prod"]).assert().success();
    cmd(&t).args(["save", "r", "GET", "https://example.com"]).assert().success();
    cmd(&t).arg("list").assert().success().stdout(contains("prod"));
}
