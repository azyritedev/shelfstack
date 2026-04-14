use figment::Figment;
use figment::providers::Env;
use serde::Deserialize;
use axum::http::Uri;

fn default_port() -> u16 {
    3111
}

fn default_auth_cookie_name() -> String {
    "shelf_auth".to_string()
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
    #[serde(default = "default_auth_cookie_name")]
    pub auth_cookie_name: String,
}

/// Global application configuration
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub base_url: Uri,
    pub auth_cookie_name: String,
}

impl Config {
    #[allow(clippy::result_large_err)] // if this function errors, the program crashes, not passed around
    pub fn from_env() -> Result<Self, figment::Error> {
        let raw: RawConfig = Figment::new().merge(Env::raw()).extract()?;

        // smarter defaults
        let base_url = raw.base_url.unwrap_or_else(|| {
            format!("http://localhost:{}", raw.port).parse().unwrap() // should never fail
        });

        Ok(Self {
            port: raw.port,
            database_url: raw.database_url,
            base_url,
            auth_cookie_name: raw.auth_cookie_name,
        })
    }
}
