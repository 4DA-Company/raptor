use crate::config::{Credential, SystemConfig};
use maya::StandardSession;
use serde_json::Value;
use std::collections::HashMap;

pub struct System {
    pub config: SystemConfig,
}

impl System {
    pub fn new(config: SystemConfig) -> Self {
        Self { config }
    }

    pub fn host(&self) -> &str {
        &self.config.host
    }

    pub fn credential(&self) -> &Credential {
        &self.config.credential
    }

    pub fn address(&self) -> &str {
        &self.config.credential.address
    }

    pub fn peers(&self) -> &HashMap<String, Value> {
        &self.config.peers
    }

    pub fn on_connected(&self, session: &StandardSession) {
        if let Ok(cred_value) = serde_json::to_value(self.credential()) {
            if let Err(e) = session.signin(cred_value) {
                eprintln!("[tdpnet-sp] signin failed: {e}");
            } else {
                println!("[tdpnet-sp] signin sent as {}", self.address());
            }
        }
    }
}