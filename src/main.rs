#[macro_use]
extern crate tracing;

use shelfstack::config::Config;
use shelfstack::db;
use std::process::exit;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    dotenvy::dotenv().ok();

    let init = info_span!("init");
    let _enter = init.enter();

    info!("hello shelfstack");

    let config = Arc::new(Config::from_env().unwrap_or_else(|err| {
        error!(%err, "Failed to setup configuration");
        exit(2);
    }));
    info!("loaded configuration");

    let pool = db::connect(&config.database_url)
        .await
        .unwrap_or_else(|err| {
            error!(% err, "Error connecting to database");
            exit(1);
        });
    info!("connected to database");

    info!("running migrations");
    if let Err(err) = db::migrate(&pool).await {
        error!(%err, "failed to perform migrations");
        exit(1);
    };
}
