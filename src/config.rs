use figment::Figment;
use figment::providers::Env;
use serde::Deserialize;
use std::sync::Arc;
use axum::http::Uri;

fn default_port() -> u16 {
    3111
}

/// Configuration that is actually [Deserialize]d from the environment
///
/// This is required to provide some more advanced Defaulting behaviour
#[derive(Deserialize)]
struct RawConfig {
    #[serde(default = "default_port")]
    pub port: u16,
    pub database_url: String,
    #[serde(with = "http_serde::option::uri")]
    pub base_url: Option<Uri>,
}

/// Global application configuration
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub base_url: Uri,
}

impl Config {
    pub fn from_env() -> Result<Self, figment::Error> {
        let raw: RawConfig = Figment::new().merge(Env::raw()).extract()?;

        // smarter defaults
        let base_url = raw.base_url.unwrap_or_else(|| {
            format!("http://localhost:{}", raw.port).parse().unwrap() // should never fail
        });

        Ok(Self {
            port: raw.port,
            database_url: raw.database_url,
            base_url
        })
    }
}

pub type ArcConfig = Arc<Config>;
