use figment::Figment;
use figment::providers::Env;
use serde::Deserialize;
use std::sync::Arc;

fn default_port() -> u16 {
    3111
}

/// Global configuration
#[derive(Deserialize)]
pub struct Config {
    #[serde(default = "default_port")]
    pub port: u16,
    pub database_url: String,
}

impl Config {
    pub fn from_env() -> Result<Self, figment::Error> {
        Figment::new().merge(Env::raw()).extract()
    }
}

pub type ArcConfig = Arc<Config>;
