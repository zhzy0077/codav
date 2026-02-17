use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub server_host: String,
    pub server_port: u16,
    pub admin_port: u16,
    pub database_path: String,
    pub data_path: Option<String>,
    pub config_path: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server_host: "0.0.0.0".to_string(),
            server_port: 8080,
            admin_port: 8081,
            database_path: "caldav.db".to_string(),
            data_path: std::env::var("CALDAV_DATA_PATH").ok(),
            config_path: std::env::var("CALDAV_CONFIG_PATH").ok(),
        }
    }
}

impl Config {
    pub fn get_data_path(&self) -> PathBuf {
        self.data_path
            .clone()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn get_config_path(&self) -> Option<PathBuf> {
        self.config_path.clone().map(PathBuf::from)
    }

    pub fn get_database_path(&self) -> String {
        let mut path = self.get_data_path();
        path.push(&self.database_path);
        path.to_string_lossy().to_string()
    }
}
