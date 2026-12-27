//! Honor package knowledge base (`Data/HonorPackageDb.json`).
//! External file first; when missing or unreadable, falls back to the database
//! embedded at compile time so the app always has a working knowledge base.

use crate::models::{KnowledgeDatabase, KnowledgeEntry};
use crate::services::log_service::LogService;
use crate::services::paths::AppPaths;
use std::collections::HashMap;
use std::path::Path;

const EMBEDDED: &[u8] = include_bytes!("../../Data/HonorPackageDb.json");

pub struct KnowledgeService {
    map: HashMap<String, KnowledgeEntry>,
    pub source: String,
}

impl KnowledgeService {
    pub fn load(paths: &AppPaths, log: &LogService) -> Self {
        let external = paths.knowledge_file();
        if external.is_file() {
            match std::fs::read_to_string(&external)
                .map_err(anyhow::Error::from)
                .and_then(|json| Self::parse(&json))
            {
                Ok(map) => {
                    let count = map.len();
                    log.info(format!(
                        "知识库已加载：{}（{} 条）",
                        external.display(),
                        count
                    ));
                    return Self {
                        map,
                        source: format!("外部({count}条)"),
                    };
                }
                Err(err) => {
                    log.error(format!("外部知识库解析失败，回退内置：{err}"));
                }
            }
        }
        match Self::parse_bytes(EMBEDDED) {
            Ok(map) => {
                let count = map.len();
                log.info(format!("内嵌知识库已加载（{count} 条）"));
                Self {
                    map,
                    source: format!("内置({count}条)"),
                }
            }
            Err(err) => {
                log.error(format!("内嵌知识库解析失败：{err}"));
                Self {
                    map: HashMap::new(),
                    source: "内置(0条)".to_string(),
                }
            }
        }
    }

    fn parse(json: &str) -> anyhow::Result<HashMap<String, KnowledgeEntry>> {
        let db: KnowledgeDatabase = serde_json::from_str(json)?;
        Ok(Self::into_map(db))
    }

    fn parse_bytes(bytes: &[u8]) -> anyhow::Result<HashMap<String, KnowledgeEntry>> {
        let db: KnowledgeDatabase = serde_json::from_slice(bytes)?;
        Ok(Self::into_map(db))
    }

    fn into_map(db: KnowledgeDatabase) -> HashMap<String, KnowledgeEntry> {
        db.packages
            .into_iter()
            .map(|(k, v)| (k.to_lowercase(), v))
            .collect()
    }

    pub fn count(&self) -> usize {
        self.map.len()
    }

    /// Import and merge another knowledge database; same-name entries are overwritten.
    pub fn import(&mut self, path: &Path, log: &LogService) -> anyhow::Result<usize> {
        let json = std::fs::read_to_string(path)?;
        let db: KnowledgeDatabase = serde_json::from_str(&json)
            .map_err(|e| anyhow::anyhow!("JSON 结构无效（需要 Packages 字典）：{e}"))?;
        let mut added = 0usize;
        for (k, v) in db.packages {
            let key = k.to_lowercase();
            if self.map.insert(key, v).is_none() {
                added += 1;
            }
        }
        self.source = format!("导入合并({}条)", self.count());
        log.info(format!(
            "知识库导入合并完成：{}，当前共 {} 条（新增 {added} 条）",
            path.display(),
            self.count()
        ));
        Ok(added)
    }

    pub fn match_pkg(&self, package_name: &str) -> Option<&KnowledgeEntry> {
        self.map.get(&package_name.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_database_parses() {
        let map = KnowledgeService::parse_bytes(EMBEDDED).unwrap();
        assert!(map.len() > 1000, "embedded knowledge base looks too small");
        assert!(map.contains_key("com.tencent.mobileqq") || map.contains_key("com.hihonor.wallet"));
    }
}
