use caldav_aggregator::config::Config;
use caldav_aggregator::local_calendars::{CalendarAccess, CalendarConfig, CalendarsConfig};
use caldav_aggregator::storage::Storage;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

fn load_calendars_config(config: &Config) -> Vec<CalendarConfig> {
    let config_path = match config.get_config_path() {
        Some(path) => path,
        None => {
            tracing::info!("No config path specified, skipping calendars");
            return vec![];
        }
    };

    let config_path = config_path.join("calendars.toml");

    if !config_path.exists() {
        tracing::info!("No calendars config found at {:?}", config_path);
        return vec![];
    }

    match std::fs::read_to_string(&config_path) {
        Ok(content) => {
            match toml::from_str::<CalendarsConfig>(&content) {
                Ok(cfg) => {
                    tracing::info!("Loaded {} calendars from config", cfg.calendars.len());
                    cfg.calendars
                }
                Err(e) => {
                    tracing::error!("Failed to parse calendars config: {}", e);
                    vec![]
                }
            }
        }
        Err(e) => {
            tracing::error!("Failed to read calendars config: {}", e);
            vec![]
        }
    }
}

fn main() {
    dotenv::dotenv().ok();
    
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,caldav_aggregator=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Starting CalDAV Aggregator Server");

    let config = Config::default();
    tracing::info!("Config: data_path={:?}, config_path={:?}", config.get_data_path(), config.get_config_path());

    let storage = Arc::new(RwLock::new(
        Storage::new(config.get_data_path()).expect("Failed to initialize storage"),
    ));

    let local_calendar_credentials: Arc<RwLock<HashMap<String, (String, String)>>> = Arc::new(RwLock::new(HashMap::new()));
    
    let calendars_config = load_calendars_config(&config);
    
    for cal in &calendars_config {
        let is_local = matches!(cal.access, CalendarAccess::Local { .. });
        
        let calendar = caldav_aggregator::storage::Calendar {
            id: cal.id.clone(),
            name: cal.name.clone(),
            description: cal.description.clone(),
            color: cal.color.clone(),
            is_local,
        };
        
        if let Err(e) = storage.write().unwrap().add_calendar(calendar) {
            tracing::error!("Failed to add calendar {}: {}", cal.id, e);
        } else {
            tracing::info!("Added calendar: {} ({}) type={}", cal.name, cal.id, if is_local { "local" } else { "remote" });
        }

        if let CalendarAccess::Local { username, password } = &cal.access {
            if let Ok(mut creds) = local_calendar_credentials.write() {
                creds.insert(cal.id.clone(), (username.clone(), password.clone()));
            }
        }
    }

    let caldav_router = caldav_aggregator::create_router(storage.clone(), local_calendar_credentials.clone());

    let caldav_app = caldav_router.layer(TraceLayer::new_for_http());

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

            tokio::select! {
                _ = caldav_handle => {}
            }
        });
}
