use crate::models::{AuthProfile, Config, Environment, HistoryEntry, SavedRequest};
use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

pub struct Storage {
    base_dir: PathBuf,
}

impl Storage {
    pub fn new() -> Result<Self> {
        let base_dir = if let Ok(dir) = std::env::var("REQX_DATA_DIR") {
            std::path::PathBuf::from(dir)
        } else {
            dirs::home_dir()
                .context("Could not find home directory")?
                .join(".reqx")
        };
        fs::create_dir_all(&base_dir)?;
        fs::create_dir_all(base_dir.join("environments"))?;
        Ok(Self { base_dir })
    }

    #[cfg(test)]
    pub fn new_at(base_dir: std::path::PathBuf) -> Result<Self> {
        fs::create_dir_all(&base_dir)?;
        fs::create_dir_all(base_dir.join("environments"))?;
        Ok(Self { base_dir })
    }

    fn requests_path(&self) -> PathBuf { self.base_dir.join("requests.json") }
    fn history_path(&self) -> PathBuf { self.base_dir.join("history.json") }
    fn config_path(&self) -> PathBuf { self.base_dir.join("config.json") }
    fn auth_profiles_path(&self) -> PathBuf { self.base_dir.join("auth_profiles.json") }
    fn env_path(&self, name: &str) -> PathBuf {
        self.base_dir.join("environments").join(format!("{}.json", name))
    }

    pub fn load_requests(&self) -> Result<Vec<SavedRequest>> {
        let path = self.requests_path();
        if !path.exists() { return Ok(vec![]); }
        Ok(serde_json::from_str(&fs::read_to_string(&path)?)?)
    }

    fn save_requests(&self, requests: &[SavedRequest]) -> Result<()> {
        fs::write(self.requests_path(), serde_json::to_string_pretty(requests)?)?;
        Ok(())
    }

    pub fn get_request(&self, name: &str) -> Result<Option<SavedRequest>> {
        Ok(self.load_requests()?.into_iter().find(|r| r.name == name))
    }

    pub fn upsert_request(&self, req: SavedRequest) -> Result<bool> {
        let mut requests = self.load_requests()?;
        let existed = if let Some(pos) = requests.iter().position(|r| r.name == req.name) {
            requests[pos] = req;
            true
        } else {
            requests.push(req);
            false
        };
        self.save_requests(&requests)?;
        Ok(existed)
    }

    pub fn delete_request(&self, name: &str) -> Result<bool> {
        let mut requests = self.load_requests()?;
        let before = requests.len();
        requests.retain(|r| r.name != name);
        if requests.len() < before {
            self.save_requests(&requests)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn load_history(&self) -> Result<Vec<HistoryEntry>> {
        let path = self.history_path();
        if !path.exists() { return Ok(vec![]); }
        Ok(serde_json::from_str(&fs::read_to_string(&path)?)?)
    }

    pub fn push_history(&self, entry: HistoryEntry) -> Result<()> {
        let mut history = self.load_history()?;
        history.insert(0, entry);
        history.truncate(500);
        fs::write(self.history_path(), serde_json::to_string_pretty(&history)?)?;
        Ok(())
    }

    pub fn clear_history(&self) -> Result<()> {
        fs::write(self.history_path(), "[]")?;
        Ok(())
    }

    pub fn load_environment(&self, name: &str) -> Result<Option<Environment>> {
        let path = self.env_path(name);
        if !path.exists() { return Ok(None); }
        Ok(Some(serde_json::from_str(&fs::read_to_string(&path)?)?))
    }

    pub fn save_environment(&self, env: &Environment) -> Result<()> {
        fs::write(self.env_path(&env.name), serde_json::to_string_pretty(env)?)?;
        Ok(())
    }

    pub fn list_environment_names(&self) -> Result<Vec<String>> {
        let env_dir = self.base_dir.join("environments");
        let mut names = vec![];
        for entry in fs::read_dir(&env_dir)? {
            let entry = entry?;
            if let Some(file_name) = entry.file_name().to_str() {
                if file_name.ends_with(".json") {
                    names.push(file_name.trim_end_matches(".json").to_string());
                }
            }
        }
        names.sort();
        Ok(names)
    }

    pub fn delete_environment(&self, name: &str) -> Result<bool> {
        let path = self.env_path(name);
        if path.exists() {
            fs::remove_file(path)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn load_config(&self) -> Result<Config> {
        let path = self.config_path();
        if !path.exists() { return Ok(Config::default()); }
        Ok(serde_json::from_str(&fs::read_to_string(&path)?)?)
    }

    pub fn save_config(&self, config: &Config) -> Result<()> {
        fs::write(self.config_path(), serde_json::to_string_pretty(config)?)?;
        Ok(())
    }

    pub fn load_auth_profiles(&self) -> Result<Vec<AuthProfile>> {
        let path = self.auth_profiles_path();
        if !path.exists() { return Ok(vec![]); }
        Ok(serde_json::from_str(&fs::read_to_string(&path)?)?)
    }

    fn save_auth_profiles(&self, profiles: &[AuthProfile]) -> Result<()> {
        fs::write(self.auth_profiles_path(), serde_json::to_string_pretty(profiles)?)?;
        Ok(())
    }

    pub fn get_auth_profile(&self, name: &str) -> Result<Option<AuthProfile>> {
        Ok(self.load_auth_profiles()?.into_iter().find(|p| p.name == name))
    }

    pub fn upsert_auth_profile(&self, profile: AuthProfile) -> Result<bool> {
        let mut profiles = self.load_auth_profiles()?;
        let existed = if let Some(pos) = profiles.iter().position(|p| p.name == profile.name) {
            profiles[pos] = profile;
            true
        } else {
            profiles.push(profile);
            false
        };
        self.save_auth_profiles(&profiles)?;
        Ok(existed)
    }

    pub fn delete_auth_profile(&self, name: &str) -> Result<bool> {
        let mut profiles = self.load_auth_profiles()?;
        let before = profiles.len();
        profiles.retain(|p| p.name != name);
        if profiles.len() < before {
            self.save_auth_profiles(&profiles)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AuthProfile, AuthType, Environment, SavedRequest};
    use std::collections::HashMap;
    use tempfile::TempDir;

    fn setup() -> (Storage, TempDir) {
        let dir = TempDir::new().unwrap();
        let storage = Storage::new_at(dir.path().to_path_buf()).unwrap();
        (storage, dir)
    }

    fn make_request(name: &str, method: &str, url: &str) -> SavedRequest {
        SavedRequest::new(
            name.to_string(),
            method.to_string(),
            url.to_string(),
            HashMap::new(),
            None,
            None,
            None,
        )
    }

    #[test]
    fn load_requests_returns_empty_when_no_file() {
        let (storage, _dir) = setup();
        let requests = storage.load_requests().unwrap();
        assert!(requests.is_empty());
    }

    #[test]
    fn upsert_and_get_request() {
        let (storage, _dir) = setup();
        let req = make_request("get-users", "GET", "https://api.example.com/users");
        let existed = storage.upsert_request(req).unwrap();
        assert!(!existed);

        let found = storage.get_request("get-users").unwrap();
        assert!(found.is_some());
        let found = found.unwrap();
        assert_eq!(found.name, "get-users");
        assert_eq!(found.method, "GET");
        assert_eq!(found.url, "https://api.example.com/users");
    }

    #[test]
    fn upsert_request_updates_existing() {
        let (storage, _dir) = setup();
        storage.upsert_request(make_request("req", "GET", "https://example.com/v1")).unwrap();
        let existed = storage.upsert_request(make_request("req", "POST", "https://example.com/v2")).unwrap();
        assert!(existed);

        let found = storage.get_request("req").unwrap().unwrap();
        assert_eq!(found.method, "POST");
        assert_eq!(found.url, "https://example.com/v2");
    }

    #[test]
    fn get_request_returns_none_for_missing() {
        let (storage, _dir) = setup();
        let found = storage.get_request("does-not-exist").unwrap();
        assert!(found.is_none());
    }

    #[test]
    fn delete_request_removes_it() {
        let (storage, _dir) = setup();
        storage.upsert_request(make_request("to-delete", "GET", "https://example.com")).unwrap();
        let deleted = storage.delete_request("to-delete").unwrap();
        assert!(deleted);
        assert!(storage.get_request("to-delete").unwrap().is_none());
    }

    #[test]
    fn delete_request_returns_false_for_missing() {
        let (storage, _dir) = setup();
        let deleted = storage.delete_request("not-here").unwrap();
        assert!(!deleted);
    }

    #[test]
    fn load_requests_returns_all_saved() {
        let (storage, _dir) = setup();
        storage.upsert_request(make_request("r1", "GET", "https://example.com/1")).unwrap();
        storage.upsert_request(make_request("r2", "POST", "https://example.com/2")).unwrap();
        storage.upsert_request(make_request("r3", "DELETE", "https://example.com/3")).unwrap();
        let all = storage.load_requests().unwrap();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn push_history_and_load() {
        let (storage, _dir) = setup();
        let entry = crate::models::HistoryEntry {
            id: "test-id".to_string(),
            name: None,
            method: "GET".to_string(),
            url: "https://example.com".to_string(),
            headers: HashMap::new(),
            body: None,
            status_code: 200,
            response_body: r#"{"ok":true}"#.to_string(),
            response_headers: HashMap::new(),
            duration_ms: 42,
            timestamp: chrono::Utc::now(),
            environment: None,
        };
        storage.push_history(entry).unwrap();
        let history = storage.load_history().unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].id, "test-id");
        assert_eq!(history[0].status_code, 200);
    }

    #[test]
    fn push_history_newest_first() {
        let (storage, _dir) = setup();
        for i in 0..3u16 {
            let entry = crate::models::HistoryEntry {
                id: format!("id-{}", i),
                name: None,
                method: "GET".to_string(),
                url: "https://example.com".to_string(),
                headers: HashMap::new(),
                body: None,
                status_code: 200,
                response_body: String::new(),
                response_headers: HashMap::new(),
                duration_ms: 0,
                timestamp: chrono::Utc::now(),
                environment: None,
            };
            storage.push_history(entry).unwrap();
        }
        let history = storage.load_history().unwrap();
        assert_eq!(history[0].id, "id-2");
        assert_eq!(history[1].id, "id-1");
        assert_eq!(history[2].id, "id-0");
    }

    #[test]
    fn push_history_capped_at_500() {
        let (storage, _dir) = setup();
        for i in 0..510u32 {
            let entry = crate::models::HistoryEntry {
                id: format!("id-{}", i),
                name: None,
                method: "GET".to_string(),
                url: "https://example.com".to_string(),
                headers: HashMap::new(),
                body: None,
                status_code: 200,
                response_body: String::new(),
                response_headers: HashMap::new(),
                duration_ms: 0,
                timestamp: chrono::Utc::now(),
                environment: None,
            };
            storage.push_history(entry).unwrap();
        }
        let history = storage.load_history().unwrap();
        assert_eq!(history.len(), 500);
        assert_eq!(history[0].id, "id-509");
    }

    #[test]
    fn clear_history_empties_list() {
        let (storage, _dir) = setup();
        let entry = crate::models::HistoryEntry {
            id: "x".to_string(),
            name: None,
            method: "GET".to_string(),
            url: "https://example.com".to_string(),
            headers: HashMap::new(),
            body: None,
            status_code: 200,
            response_body: String::new(),
            response_headers: HashMap::new(),
            duration_ms: 0,
            timestamp: chrono::Utc::now(),
            environment: None,
        };
        storage.push_history(entry).unwrap();
        storage.clear_history().unwrap();
        assert!(storage.load_history().unwrap().is_empty());
    }

    #[test]
    fn load_history_returns_empty_when_no_file() {
        let (storage, _dir) = setup();
        assert!(storage.load_history().unwrap().is_empty());
    }

    #[test]
    fn save_and_load_environment() {
        let (storage, _dir) = setup();
        let mut env = Environment::new("dev".to_string());
        env.variables.insert("BASE_URL".to_string(), "https://dev.example.com".to_string());
        env.variables.insert("TOKEN".to_string(), "dev-secret".to_string());
        storage.save_environment(&env).unwrap();

        let loaded = storage.load_environment("dev").unwrap().unwrap();
        assert_eq!(loaded.name, "dev");
        assert_eq!(loaded.variables["BASE_URL"], "https://dev.example.com");
        assert_eq!(loaded.variables["TOKEN"], "dev-secret");
    }

    #[test]
    fn load_environment_returns_none_for_missing() {
        let (storage, _dir) = setup();
        assert!(storage.load_environment("missing").unwrap().is_none());
    }

    #[test]
    fn list_environment_names_sorted() {
        let (storage, _dir) = setup();
        for name in &["prod", "dev", "staging"] {
            storage.save_environment(&Environment::new(name.to_string())).unwrap();
        }
        let names = storage.list_environment_names().unwrap();
        assert_eq!(names, vec!["dev", "prod", "staging"]);
    }

    #[test]
    fn delete_environment_removes_file() {
        let (storage, _dir) = setup();
        storage.save_environment(&Environment::new("temp".to_string())).unwrap();
        assert!(storage.delete_environment("temp").unwrap());
        assert!(storage.load_environment("temp").unwrap().is_none());
    }

    #[test]
    fn delete_environment_returns_false_for_missing() {
        let (storage, _dir) = setup();
        assert!(!storage.delete_environment("nope").unwrap());
    }

    #[test]
    fn save_and_load_config() {
        let (storage, _dir) = setup();
        let config = Config { active_environment: Some("prod".to_string()) };
        storage.save_config(&config).unwrap();
        let loaded = storage.load_config().unwrap();
        assert_eq!(loaded.active_environment, Some("prod".to_string()));
    }

    #[test]
    fn load_config_defaults_when_no_file() {
        let (storage, _dir) = setup();
        let config = storage.load_config().unwrap();
        assert!(config.active_environment.is_none());
    }

    #[test]
    fn upsert_and_get_auth_profile() {
        let (storage, _dir) = setup();
        let creds = serde_json::json!({"token": "tok123"});
        let profile = AuthProfile::new("github".to_string(), AuthType::Bearer, creds);
        let existed = storage.upsert_auth_profile(profile).unwrap();
        assert!(!existed);

        let found = storage.get_auth_profile("github").unwrap().unwrap();
        assert_eq!(found.name, "github");
        assert!(matches!(found.auth_type, AuthType::Bearer));
    }

    #[test]
    fn upsert_auth_profile_updates_existing() {
        let (storage, _dir) = setup();
        storage.upsert_auth_profile(AuthProfile::new(
            "p".to_string(), AuthType::Bearer, serde_json::json!({"token": "old"})
        )).unwrap();
        let existed = storage.upsert_auth_profile(AuthProfile::new(
            "p".to_string(), AuthType::Bearer, serde_json::json!({"token": "new"})
        )).unwrap();
        assert!(existed);
        let found = storage.get_auth_profile("p").unwrap().unwrap();
        assert_eq!(found.credentials["token"], "new");
    }

    #[test]
    fn delete_auth_profile_removes_it() {
        let (storage, _dir) = setup();
        storage.upsert_auth_profile(AuthProfile::new(
            "to-delete".to_string(), AuthType::Basic, serde_json::json!({})
        )).unwrap();
        assert!(storage.delete_auth_profile("to-delete").unwrap());
        assert!(storage.get_auth_profile("to-delete").unwrap().is_none());
    }

    #[test]
    fn delete_auth_profile_returns_false_for_missing() {
        let (storage, _dir) = setup();
        assert!(!storage.delete_auth_profile("ghost").unwrap());
    }

    #[test]
    fn load_auth_profiles_returns_empty_when_no_file() {
        let (storage, _dir) = setup();
        assert!(storage.load_auth_profiles().unwrap().is_empty());
    }
}
