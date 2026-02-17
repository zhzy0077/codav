use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use caldav_aggregator::{caldav_server::create_router, CalDavClient, NewCalDavSource, Storage, SyncResult};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Clone)]
pub struct AppState {
    pub storage: Arc<Storage>,
    pub caldav_client: Arc<CalDavClient>,
}

async fn add_source(
    State(state): State<AppState>,
    Json(source): Json<NewCalDavSource>,
) -> Result<impl IntoResponse, StatusCode> {
    match state.storage.add_source(source) {
        Ok(source) => Ok((StatusCode::CREATED, Json(source))),
        Err(e) => {
            tracing::error!("Failed to add source: {}", e);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

async fn list_sources(State(state): State<AppState>) -> impl IntoResponse {
    match state.storage.get_sources() {
        Ok(sources) => Json(sources),
        Err(e) => {
            tracing::error!("Failed to list sources: {}", e);
            Json(Vec::<caldav_aggregator::CalDavSource>::new())
        }
    }
}

async fn list_events(State(state): State<AppState>) -> impl IntoResponse {
    match state.storage.get_all_events() {
        Ok(events) => Json(events),
        Err(e) => {
            tracing::error!("Failed to list events: {}", e);
            Json(Vec::<caldav_aggregator::CalendarEvent>::new())
        }
    }
}

async fn delete_source(
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<impl IntoResponse, StatusCode> {
    match state.storage.delete_source(id) {
        Ok(_) => Ok(StatusCode::NO_CONTENT),
        Err(e) => {
            tracing::error!("Failed to delete source: {}", e);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

async fn sync_source(
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<impl IntoResponse, StatusCode> {
    let source = state.storage.get_source(id).map_err(|_| StatusCode::NOT_FOUND)?;

    match state.caldav_client.sync_source(&source).await {
        Ok((added, updated)) => {
            let result = SyncResult {
                source_id: source.id,
                source_name: source.name,
                events_added: added,
                events_updated: updated,
                events_deleted: 0,
                errors: vec![],
            };
            Ok(Json(result))
        }
        Err(e) => {
            tracing::error!("Failed to sync source: {}", e);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

async fn sync_all(State(state): State<AppState>) -> Result<impl IntoResponse, StatusCode> {
    let sources = state.storage.get_sources().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut results = Vec::new();

    for source in sources {
        if source.enabled {
            match state.caldav_client.sync_source(&source).await {
                Ok((added, updated)) => {
                    results.push(SyncResult {
                        source_id: source.id,
                        source_name: source.name,
                        events_added: added,
                        events_updated: updated,
                        events_deleted: 0,
                        errors: vec![],
                    });
                }
                Err(e) => {
                    results.push(SyncResult {
                        source_id: source.id,
                        source_name: source.name,
                        events_added: 0,
                        events_updated: 0,
                        events_deleted: 0,
                        errors: vec![e.to_string()],
                    });
                }
            }
        }
    }

    Ok(Json(results))
}

fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,caldav_aggregator=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Starting CalDAV Aggregator Server");

    let storage = Arc::new(
        Storage::new("caldav.db").expect("Failed to initialize database"),
    );

    let caldav_client = Arc::new(CalDavClient::new(storage.clone()));

    let app_state = AppState {
        storage: storage.clone(),
        caldav_client: caldav_client.clone(),
    };

    let caldav_router = create_router(storage.clone());

    let admin_router = Router::new()
        .route("/sources", post(add_source).get(list_sources))
        .route("/sources/:id", delete(delete_source))
        .route("/sync/:id", post(sync_source))
        .route("/sync", post(sync_all))
        .route("/events", get(list_events))
        .with_state(app_state);

    let caldav_app = caldav_router.layer(TraceLayer::new_for_http());
    let admin_app = admin_router.layer(TraceLayer::new_for_http());

    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(async {
            let caldav_handle = tokio::spawn(async move {
                let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
                tracing::info!("CalDAV server listening on {}", addr);
                let listener = tokio::net::TcpListener::bind(addr).await.expect("Failed to bind");
                axum::serve(listener, caldav_app)
                    .await
                    .expect("CalDAV server error");
            });

            let admin_handle = tokio::spawn(async move {
                let addr = SocketAddr::from(([0, 0, 0, 0], 8081));
                tracing::info!("Admin API listening on {}", addr);
                let listener = tokio::net::TcpListener::bind(addr).await.expect("Failed to bind");
                axum::serve(listener, admin_app)
                    .await
                    .expect("Admin server error");
            });

            tokio::select! {
                _ = caldav_handle => {}
                _ = admin_handle => {}
            }
        });
}
