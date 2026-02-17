use crate::models::{Calendar, CalendarEvent, CalDavSource, NewCalDavSource};
use chrono::Utc;
use rusqlite::{params, Connection, Result as SqliteResult};
use std::path::Path;
use std::sync::Mutex;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Source not found")]
    SourceNotFound,
    #[error("Event not found")]
    EventNotFound,
}

pub struct Storage {
    conn: Mutex<Connection>,
}

impl Storage {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, StorageError> {
        let conn = Connection::open(path)?;
        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.init_tables()?;
        Ok(storage)
    }

    fn init_tables(&self) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();

        conn.execute(
            "CREATE TABLE IF NOT EXISTS caldav_sources (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL,
                username TEXT NOT NULL,
                password TEXT NOT NULL,
                name TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL
            )",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS calendars (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                color TEXT,
                source_id INTEGER,
                FOREIGN KEY (source_id) REFERENCES caldav_sources(id)
            )",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS events (
                uid TEXT NOT NULL,
                summary TEXT NOT NULL,
                description TEXT,
                start_time TEXT,
                end_time TEXT,
                location TEXT,
                source_caldav_id INTEGER NOT NULL,
                calendar_id TEXT NOT NULL,
                etag TEXT,
                ical_content TEXT NOT NULL,
                PRIMARY KEY (uid, source_caldav_id),
                FOREIGN KEY (source_caldav_id) REFERENCES caldav_sources(id),
                FOREIGN KEY (calendar_id) REFERENCES calendars(id)
            )",
            [],
        )?;

        Ok(())
    }

    pub fn add_source(&self, source: NewCalDavSource) -> Result<CalDavSource, StorageError> {
        let conn = self.conn.lock().unwrap();
        let created_at = Utc::now().to_rfc3339();

        conn.execute(
            "INSERT INTO caldav_sources (url, username, password, name, enabled, created_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5)",
            params![source.url, source.username, source.password, source.name, created_at],
        )?;

        let id = conn.last_insert_rowid();

        Ok(CalDavSource {
            id,
            url: source.url,
            username: source.username,
            password: source.password,
            name: source.name,
            enabled: true,
            created_at: Utc::now(),
        })
    }

    pub fn get_sources(&self) -> Result<Vec<CalDavSource>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, url, username, password, name, enabled, created_at FROM caldav_sources",
        )?;

        let sources = stmt
            .query_map([], |row| {
                Ok(CalDavSource {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    username: row.get(2)?,
                    password: row.get(3)?,
                    name: row.get(4)?,
                    enabled: row.get::<_, i32>(5)? == 1,
                    created_at: chrono::DateTime::parse_from_rfc3339(&row.get::<_, String>(6)?)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<SqliteResult<Vec<_>>>()?;

        Ok(sources)
    }

    pub fn get_source(&self, id: i64) -> Result<CalDavSource, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, url, username, password, name, enabled, created_at
             FROM caldav_sources WHERE id = ?1",
        )?;

        let source = stmt.query_row([id], |row| {
            Ok(CalDavSource {
                id: row.get(0)?,
                url: row.get(1)?,
                username: row.get(2)?,
                password: row.get(3)?,
                name: row.get(4)?,
                enabled: row.get::<_, i32>(5)? == 1,
                created_at: chrono::DateTime::parse_from_rfc3339(&row.get::<_, String>(6)?)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
            })
        })?;

        Ok(source)
    }

    pub fn delete_source(&self, id: i64) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM events WHERE source_caldav_id = ?1", [id])?;
        conn.execute("DELETE FROM calendars WHERE source_id = ?1", [id])?;
        conn.execute("DELETE FROM caldav_sources WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn add_calendar(&self, calendar: &Calendar) -> Result<(), StorageError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO calendars (id, name, description, color, source_id)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                calendar.id,
                calendar.name,
                calendar.description,
                calendar.color,
                calendar.source_id
            ],
        )?;
        Ok(())
    }

    pub fn get_calendars(&self) -> Result<Vec<Calendar>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, color, source_id FROM calendars",
        )?;

        let calendars = stmt
            .query_map([], |row| {
                Ok(Calendar {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    color: row.get(3)?,
                    source_id: row.get(4)?,
                })
            })?
            .collect::<SqliteResult<Vec<_>>>()?;

        Ok(calendars)
    }

    pub fn get_calendar(&self, id: &str) -> Result<Calendar, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, color, source_id FROM calendars WHERE id = ?1",
        )?;

        let calendar = stmt.query_row([id], |row| {
            Ok(Calendar {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                color: row.get(3)?,
                source_id: row.get(4)?,
            })
        })?;

        Ok(calendar)
    }

    pub fn upsert_event(&self, event: &CalendarEvent) -> Result<bool, StorageError> {
        let conn = self.conn.lock().unwrap();

        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM events WHERE uid = ?1 AND source_caldav_id = ?2",
                params![event.uid, event.source_caldav_id],
                |_| Ok(true),
            )
            .unwrap_or(false);

        let start_time = event.start.map(|dt| dt.to_rfc3339());
        let end_time = event.end.map(|dt| dt.to_rfc3339());

        conn.execute(
            "INSERT OR REPLACE INTO events
             (uid, summary, description, start_time, end_time, location, source_caldav_id, calendar_id, etag, ical_content)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                event.uid,
                event.summary,
                event.description,
                start_time,
                end_time,
                event.location,
                event.source_caldav_id,
                event.calendar_id,
                event.etag,
                event.ical_content
            ],
        )?;

        Ok(!exists)
    }

    pub fn get_events_in_range(
        &self,
        calendar_id: &str,
        start: Option<&str>,
        end: Option<&str>,
    ) -> Result<Vec<CalendarEvent>, StorageError> {
        let conn = self.conn.lock().unwrap();

        let query = if start.is_some() && end.is_some() {
            "SELECT uid, summary, description, start_time, end_time, location,
                    source_caldav_id, calendar_id, etag, ical_content
             FROM events WHERE calendar_id = ?1
             AND (start_time <= ?2 AND end_time >= ?3)"
        } else {
            "SELECT uid, summary, description, start_time, end_time, location,
                    source_caldav_id, calendar_id, etag, ical_content
             FROM events WHERE calendar_id = ?1"
        };

        let mut stmt = conn.prepare(query)?;

        let events = if let (Some(start), Some(end)) = (start, end) {
            stmt.query_map(params![calendar_id, end, start], |row| {
                Ok(CalendarEvent {
                    uid: row.get(0)?,
                    summary: row.get(1)?,
                    description: row.get(2)?,
                    start: row
                        .get::<_, Option<String>>(3)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|dt| dt.with_timezone(&Utc)),
                    end: row
                        .get::<_, Option<String>>(4)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|dt| dt.with_timezone(&Utc)),
                    location: row.get(5)?,
                    source_caldav_id: row.get(6)?,
                    calendar_id: row.get(7)?,
                    etag: row.get(8)?,
                    ical_content: row.get(9)?,
                })
            })?
            .collect::<SqliteResult<Vec<_>>>()?
        } else {
            stmt.query_map(params![calendar_id], |row| {
                Ok(CalendarEvent {
                    uid: row.get(0)?,
                    summary: row.get(1)?,
                    description: row.get(2)?,
                    start: row
                        .get::<_, Option<String>>(3)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|dt| dt.with_timezone(&Utc)),
                    end: row
                        .get::<_, Option<String>>(4)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|dt| dt.with_timezone(&Utc)),
                    location: row.get(5)?,
                    source_caldav_id: row.get(6)?,
                    calendar_id: row.get(7)?,
                    etag: row.get(8)?,
                    ical_content: row.get(9)?,
                })
            })?
            .collect::<SqliteResult<Vec<_>>>()?
        };

        Ok(events)
    }

    pub fn get_all_events(&self) -> Result<Vec<CalendarEvent>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT uid, summary, description, start_time, end_time, location,
                    source_caldav_id, calendar_id, etag, ical_content
             FROM events",
        )?;

        let events = stmt
            .query_map([], |row| {
                Ok(CalendarEvent {
                    uid: row.get(0)?,
                    summary: row.get(1)?,
                    description: row.get(2)?,
                    start: row
                        .get::<_, Option<String>>(3)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|dt| dt.with_timezone(&Utc)),
                    end: row
                        .get::<_, Option<String>>(4)?
                        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                        .map(|dt| dt.with_timezone(&Utc)),
                    location: row.get(5)?,
                    source_caldav_id: row.get(6)?,
                    calendar_id: row.get(7)?,
                    etag: row.get(8)?,
                    ical_content: row.get(9)?,
                })
            })?
            .collect::<SqliteResult<Vec<_>>>()?;

        Ok(events)
    }

    pub fn get_event(&self, calendar_id: &str, uid: &str) -> Result<CalendarEvent, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT uid, summary, description, start_time, end_time, location,
                    source_caldav_id, calendar_id, etag, ical_content
             FROM events WHERE calendar_id = ?1 AND uid = ?2",
        )?;

        let event = stmt.query_row(params![calendar_id, uid], |row| {
            Ok(CalendarEvent {
                uid: row.get(0)?,
                summary: row.get(1)?,
                description: row.get(2)?,
                start: row
                    .get::<_, Option<String>>(3)?
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                    .map(|dt| dt.with_timezone(&Utc)),
                end: row
                    .get::<_, Option<String>>(4)?
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                    .map(|dt| dt.with_timezone(&Utc)),
                location: row.get(5)?,
                source_caldav_id: row.get(6)?,
                calendar_id: row.get(7)?,
                etag: row.get(8)?,
                ical_content: row.get(9)?,
            })
        })?;

        Ok(event)
    }
}
