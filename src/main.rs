#[macro_use]
extern crate tracing;

use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::Router;
use shelfstack::config::Config;
use shelfstack::problem::Problem;
use shelfstack::state::{InnerState, StatefulRouter};
use shelfstack::{db, routes};
use std::process::exit;
use tower_http::cors::CorsLayer;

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

    let config = Config::from_env().unwrap_or_else(|err| {
        error!(%err, "Failed to setup configuration");
        exit(2);
    });
    info!("loaded configuration");
    info!("base url set to {}", config.base_url);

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

    let origins = [
        "http://localhost:3000".parse().unwrap(),
        "https://library.astrial.org/".parse().unwrap()
    ];

    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE])
        .allow_credentials(true);

    let port = config.port; // get clone before placing into InnerState
    let state = InnerState { config, db: pool };

    let api_routes: StatefulRouter = Router::new()
        .merge(routes::misc::router()) // nesting at root is not supported
        .nest("/docs", routes::docs::router())
        .nest("/auth", routes::auth::router())
        .nest("/members", routes::member::router())
        .nest("/library", routes::library::router())
        .nest("/autocomplete", routes::autocomplete::router());
    let app = Router::new()
        .nest("/api", api_routes)
        .fallback(not_found_handler)
        .layer(cors)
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
