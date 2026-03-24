#[macro_use]
extern crate tracing;

use axum::http::StatusCode;
use axum::Router;
use shelfstack::config::Config;
use shelfstack::problem::Problem;
use shelfstack::state::{InnerState, StatefulRouter};
use shelfstack::{db, routes};
use std::process::exit;
use std::sync::Arc;
use tower_cookies::CookieManagerLayer;

async fn not_found_handler() -> Problem {
    Problem::new(StatusCode::NOT_FOUND).with_title("Not Found")
}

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

    info!("connecting to database...");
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

    let port = config.port.clone(); // get clone before placing into InnerState
    let state = InnerState { config, db: pool };

    let api_routes: StatefulRouter = Router::new()
        .merge(routes::misc::router()) // nesting at root is not supported
        .nest("/docs", routes::docs::router())
        .nest("/auth", routes::auth::router());
    let app = Router::new()
        .layer(CookieManagerLayer::new())
        .nest("/api", api_routes)
        .fallback(not_found_handler)
        .with_state(state.into());

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port))
        .await
        .unwrap_or_else(|err| {
            error!(%err, "Failed to bind listener");
            exit(1);
        });

    let app_span = info_span!("app");
    let _enter = app_span.enter();

    info!(
        "listening on {}",
        listener
            .local_addr()
            .expect("Failed to get listener address")
    );
    if let Err(e) = axum::serve(listener, app).await {
        error!("server error: {}", e);
    }
}
