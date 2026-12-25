use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Credential {
    pub accesskey: String,
    pub password: String,
    pub address: String,
    pub context: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemConfig {
    pub host: String,
    pub credential: Credential,
    #[serde(default)]
    pub peers: HashMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub port: u16,
    pub home: String,
    pub system: SystemConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            port: 6550,
            home: "public".to_string(),
            system: SystemConfig {
                host: "ws://77.216.162.239:5000".to_string(),
                credential: Credential {
                    accesskey: "SH256".to_string(),
                    password: "428bc0dc-ed6d-11f1-9f41-00155dSHA256".to_string(),
                    address: "sha256.mining.compute.maya.4da".to_string(),
                    context: json!({}),
                },
                peers: HashMap::new(),
            },
        }
    }
}