use anyhow::Result;
use axum::{
    extract::DefaultBodyLimit,
    routing::get,
    Router,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod config;
mod error;
mod handlers;
mod services;
mod templates;

pub use config::Config;

pub struct AppState {
    pub config: Config,
}

#[tokio::main]
async fn main() -> Result<()> {
    // NOTE: ログ設定の初期化
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "today_tamagawa=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // NOTE: データ保存用ディレクトリの作成保証
    tokio::fs::create_dir_all("data").await?;

    let config = Config::load().expect("Failed to load configuration from data/config.toml");
    let state = Arc::new(AppState { config });

    // NOTE: ルーティングの設定
    let app = Router::new()
        .route("/", get(handlers::html_index))
        .route("/upload", get(handlers::html_upload_form).post(handlers::upload_handler))
        .route("/{year}/{month}", get(handlers::html_calendar))
        .route("/{year}/{month}/{day}", get(handlers::html_day))
        // NOTE: 静的ファイル配信の設定
        .nest_service("/data", ServeDir::new("data"))
        // NOTE: アップロード制限の設定 (250MB)
        .layer(DefaultBodyLimit::max(250 * 1024 * 1024))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], 3000));
    tracing::info!("Listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}


