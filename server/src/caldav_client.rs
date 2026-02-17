use crate::models::{Calendar, CalendarEvent, CalDavSource};
use crate::storage::Storage;
use chrono::{DateTime, Utc};
use rsdav::client::DAVClient;
use rsdav::types::{DAVCredential, DAVObject};
use std::sync::Arc;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CalDavError {
    #[error("DAV error: {0}")]
    Dav(#[from] rsdav::request::DAVError),
    #[error("Calendar not found")]
    CalendarNotFound,
    #[error("Storage error: {0}")]
    Storage(#[from] crate::storage::StorageError),
}

pub struct CalDavClient {
    storage: Arc<Storage>,
}

impl CalDavClient {
    pub fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }

    pub async fn sync_source(&self, source: &CalDavSource) -> Result<(i64, i64), CalDavError> {
        tracing::info!("Syncing source: {} at {}", source.name, source.url);
        
        let client = DAVClient::new(&source.url, DAVCredential::basic(&source.username, &source.password))
            .map_err(|e| CalDavError::Dav(e))?;

        tracing::debug!("Getting calendars from URL...");
        let calendars = client
            .get_calendars_from_url(&source.url, None)
            .await
            .map_err(|e| CalDavError::Dav(e))?;
        
        tracing::info!("Found {} calendars", calendars.len());

        let base_url = client.base_url().clone();

        let mut total_added = 0i64;
        let mut total_updated = 0i64;

        for cal in calendars {
            let calendar_name = cal.display_name.clone().unwrap_or_else(|| "Calendar".to_string());
            tracing::debug!("Processing calendar: {:?} at {}", calendar_name, cal.url);
            
            // Join relative URL with base URL if needed
            // If calendar URL starts with / it's from server root, not relative to base
            let calendar_url = if cal.url.starts_with('/') {
                // Get scheme and host from base URL
                let base = base_url.as_str();
                let root = base.split('/').take(3).collect::<Vec<_>>().join("/");
                let full = format!("{}{}", root.trim_end_matches('/'), cal.url);
                tracing::debug!("Calendar URL starts with /, constructed: {}", full);
                full
            } else {
                let full = base_url.join(&cal.url).map_err(|e| CalDavError::Dav(rsdav::request::DAVError::Url(e)))?.to_string();
                tracing::debug!("Calendar URL joined: {}", full);
                full
            };
            
            let calendar_id = format!("{}_{}", source.id, cal.id.as_ref().unwrap_or(&calendar_url));
            let full_calendar = Calendar {
                id: calendar_id.clone(),
                name: calendar_name.clone(),
                description: cal.description,
                color: cal.calendar_color,
                source_id: Some(source.id),
            };

            if let Err(e) = self.storage.add_calendar(&full_calendar) {
                tracing::warn!("Failed to add calendar: {}", e);
            }

            tracing::debug!("Fetching events from calendar: {}", calendar_url);
            let event_refs = client
                .get_calendar_events(&calendar_url)
                .await
                .map_err(|e| CalDavError::Dav(e))?;
            
            tracing::info!("Found {} events in calendar {}", event_refs.len(), calendar_name);

            for event_ref in event_refs {
                // Fetch full event content
                if let Some(event_url) = &event_ref.url {
                    // Event URLs can be relative, construct full URL if needed
                    let full_event_url = if event_url.starts_with('/') {
                        let root = base_url.as_str().split('/').take(3).collect::<Vec<_>>().join("/");
                        format!("{}{}", root.trim_end_matches('/'), event_url)
                    } else {
                        event_url.clone()
                    };
                    
                    match client.get_object(&full_event_url).await {
                        Ok(event) => {
                            if let Some(full_event) = self.process_event(&event, source.id, &calendar_id) {
                                match self.storage.upsert_event(&full_event) {
                                    Ok(true) => total_added += 1,
                                    Ok(false) => total_updated += 1,
                                    Err(e) => tracing::warn!("Failed to upsert event: {}", e),
                                }
                            }
                        }
                        Err(e) => tracing::warn!("Failed to fetch event {}: {}", full_event_url, e),
                    }
                }
            }
        }

        Ok((total_added, total_updated))
    }

    fn process_event(&self, event: &DAVObject, source_caldav_id: i64, calendar_id: &str) -> Option<CalendarEvent> {
        let ical_content = &event.data;
        let etag = event.etag.as_ref();

        let mut uid = None;
        let mut summary = None;
        let mut description = None;
        let mut dtstart = None;
        let mut dtend = None;
        let mut location = None;

        for line in ical_content.lines() {
            let line = line.trim();
            if line.starts_with("UID:") {
                uid = Some(line[4..].trim().to_string());
            } else if line.starts_with("SUMMARY:") {
                summary = Some(line[8..].trim().to_string());
            } else if line.starts_with("DESCRIPTION:") {
                description = Some(line[12..].trim().to_string());
            } else if line.starts_with("DTSTART") {
                dtstart = Self::parse_ical_datetime(line);
            } else if line.starts_with("DTEND") {
                dtend = Self::parse_ical_datetime(line);
            } else if line.starts_with("LOCATION:") {
                location = Some(line[9..].trim().to_string());
            }
        }

        uid.map(|uid| CalendarEvent {
            uid,
            summary: summary.unwrap_or_default(),
            description,
            start: dtstart,
            end: dtend,
            location,
            source_caldav_id,
            calendar_id: calendar_id.to_string(),
            etag: etag.map(String::from),
            ical_content: ical_content.to_string(),
        })
    }

    fn parse_ical_datetime(line: &str) -> Option<DateTime<Utc>> {
        let value = line.split(':').nth(1)?.trim();

        let dt = if value.len() == 8 {
            chrono::NaiveDate::parse_from_str(value, "%Y%m%d")
                .ok()?
                .and_hms_opt(0, 0, 0)?
        } else if value.len() == 15 && value.contains('T') {
            let date_part = &value[..8];
            let time_part = &value[9..];
            let naive_date = chrono::NaiveDate::parse_from_str(date_part, "%Y%m%d").ok()?;
            let naive_time = chrono::NaiveTime::parse_from_str(time_part, "%H%M%S").ok()?;
            naive_date.and_time(naive_time)
        } else if value.len() >= 15 {
            let date_part = &value[..8];
            let time_part = &value[9..15];
            let naive_date = chrono::NaiveDate::parse_from_str(date_part, "%Y%m%d").ok()?;
            let naive_time = chrono::NaiveTime::parse_from_str(time_part, "%H%M%S").ok()?;
            naive_date.and_time(naive_time)
        } else {
            return None;
        };

        Some(DateTime::from_naive_utc_and_offset(dt, Utc))
    }
}
