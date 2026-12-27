//! Malicious / suspicious package signature database
//! (`Data/MaliciousPackageDb.json`). Exact names win, then prefix/contains
//! rules ordered by pattern length (longest first).

use crate::models::{MaliciousDatabase, MaliciousEntry};
use crate::services::log_service::LogService;
use crate::services::paths::AppPaths;
use std::collections::HashMap;

const EMBEDDED: &[u8] = include_bytes!("../../Data/MaliciousPackageDb.json");

pub struct MaliciousService {
    map: HashMap<String, MaliciousEntry>,
    rules: Vec<(String, MaliciousEntry)>,
    pub disclaimer: String,
    pub source: String,
}

impl MaliciousService {
    pub fn load(paths: &AppPaths, log: &LogService) -> Self {
        let external = paths.malicious_file();
        if external.is_file() {
            match std::fs::read_to_string(&external)
                .map_err(anyhow::Error::from)
                .and_then(|json| Self::parse(&json))
            {
                Ok(svc) => {
                    log.info(format!(
                        "恶意应用特征库已加载：{}（{} 条）",
                        external.display(),
                        svc.count()
                    ));
                    return svc;
                }
                Err(err) => {
                    log.error(format!("外部恶意应用库解析失败，回退内置：{err}"));
                }
            }
        }
        match Self::parse_bytes(EMBEDDED) {
            Ok(mut svc) => {
                svc.source = format!("内置({}条)", svc.count());
                log.info(format!("内嵌恶意应用特征库已加载（{} 条）", svc.count()));
                svc
            }
            Err(err) => {
                log.error(format!("内嵌恶意应用库解析失败：{err}"));
                Self {
                    map: HashMap::new(),
                    rules: Vec::new(),
                    disclaimer: String::new(),
                    source: "内置(0条)".to_string(),
                }
            }
        }
    }

    fn parse(json: &str) -> anyhow::Result<Self> {
        let db: MaliciousDatabase = serde_json::from_str(json)?;
        Ok(Self::from_db(db))
    }

    fn parse_bytes(bytes: &[u8]) -> anyhow::Result<Self> {
        let db: MaliciousDatabase = serde_json::from_slice(bytes)?;
        Ok(Self::from_db(db))
    }

    fn from_db(db: MaliciousDatabase) -> Self {
        let map: HashMap<String, MaliciousEntry> = db
            .packages
            .into_iter()
            .map(|(k, v)| (k.to_lowercase(), v))
            .collect();
        let mut rules: Vec<(String, MaliciousEntry)> = map
            .iter()
            .filter(|(_, v)| !v.match_mode.eq_ignore_ascii_case("Exact"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        rules.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        let source = format!("内置({}条)", map.len());
        Self {
            map,
            rules,
            disclaimer: db.disclaimer,
            source,
        }
    }

    pub fn count(&self) -> usize {
        self.map.len()
    }

    pub fn match_pkg(&self, package_name: &str) -> Option<&MaliciousEntry> {
        if package_name.trim().is_empty() {
            return None;
        }
        let lower = package_name.to_lowercase();
        if let Some(exact) = self.map.get(&lower) {
            return Some(exact);
        }
        for (pattern, entry) in &self.rules {
            let hit = match entry.match_mode.as_str() {
                "Prefix" => lower.starts_with(pattern.as_str()),
                "Contains" => lower.contains(pattern.as_str()),
                _ => false,
            };
            if hit {
                return Some(entry);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_database_matches_exact_and_rules() {
        let svc = MaliciousService::parse_bytes(EMBEDDED).unwrap();
        assert!(svc.count() >= 20);
        // Exact entry
        assert!(svc.match_pkg("com.android.system.update").is_some());
        // Case-insensitive
        assert!(svc.match_pkg("COM.ANDROID.SYSTEM.UPDATE").is_some());
        // Non-existing
        assert!(svc.match_pkg("com.hihonor.wallet").is_none());
    }
}
