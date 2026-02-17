use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Calendar not found")]
    CalendarNotFound,
    #[error("Event not found")]
    EventNotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Calendar {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
    pub is_local: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub uid: String,
    pub summary: String,
    pub description: Option<String>,
    pub start: Option<chrono::DateTime<chrono::Utc>>,
    pub end: Option<chrono::DateTime<chrono::Utc>>,
    pub location: Option<String>,
    pub calendar_id: String,
    pub etag: Option<String>,
    pub ical_content: String,
}

pub struct Storage {
    base_path: PathBuf,
    calendars: HashMap<String, Calendar>,
}

impl Storage {
    pub fn new(base_path: PathBuf) -> Result<Self, StorageError> {
        let mut storage = Self {
            base_path,
            calendars: HashMap::new(),
        };
        storage.init()?;
        Ok(storage)
    }

    fn init(&mut self) -> Result<(), StorageError> {
        fs::create_dir_all(&self.base_path)?;
        let calendars_dir = self.base_path.join("calendars");
        fs::create_dir_all(&calendars_dir)?;
        Ok(())
    }

    pub fn add_calendar(&mut self, calendar: Calendar) -> Result<(), StorageError> {
        let cal_dir = self.base_path.join("calendars").join(&calendar.id);
        fs::create_dir_all(&cal_dir)?;
        self.calendars.insert(calendar.id.clone(), calendar);
        Ok(())
    }

    pub fn get_calendars(&self) -> Vec<Calendar> {
        self.calendars.values().cloned().collect()
    }

    pub fn get_calendar(&self, id: &str) -> Result<Calendar, StorageError> {
        self.calendars
            .get(id)
            .cloned()
            .ok_or(StorageError::CalendarNotFound)
    }

    pub fn get_local_calendar(&self, id: &str) -> Result<Option<Calendar>, StorageError> {
        Ok(self.calendars.get(id).filter(|c| c.is_local).cloned())
    }

    pub fn get_events_in_range(
        &self,
        calendar_id: &str,
        _start: Option<&str>,
        _end: Option<&str>,
    ) -> Result<Vec<CalendarEvent>, StorageError> {
        self.get_all_events_for_calendar(calendar_id)
    }

    pub fn get_all_events(&self) -> Result<Vec<CalendarEvent>, StorageError> {
        let mut all_events = Vec::new();
        for cal in self.calendars.values() {
            if let Ok(events) = self.get_all_events_for_calendar(&cal.id) {
                all_events.extend(events);
            }
        }
        Ok(all_events)
    }

    fn get_all_events_for_calendar(
        &self,
        calendar_id: &str,
    ) -> Result<Vec<CalendarEvent>, StorageError> {
        let cal_dir = self.base_path.join("calendars").join(calendar_id);

        if !cal_dir.exists() {
            return Ok(Vec::new());
        }

        let mut events = Vec::new();

        for entry in fs::read_dir(&cal_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().map_or(false, |e| e == "ics") {
                let content = fs::read_to_string(&path)?;
                if let Some(event) = self.parse_ics_content(
                    &content,
                    calendar_id,
                    path.file_stem().and_then(|s| s.to_str()).unwrap_or(""),
                ) {
                    events.push(event);
                }
            }
        }

        Ok(events)
    }

    fn parse_ics_content(
        &self,
        ical_content: &str,
        calendar_id: &str,
        filename: &str,
    ) -> Option<CalendarEvent> {
        let mut uid = filename.to_string();
        let mut summary = "Untitled".to_string();
        let mut description = None;
        let mut start = None;
        let mut end = None;
        let mut location = None;

        for line in ical_content.lines() {
            let line = line.trim();
            if line.starts_with("UID:") {
                uid = line[4..].trim().to_string();
            } else if line.starts_with("SUMMARY:") {
                summary = line[8..].trim().to_string();
            } else if line.starts_with("DESCRIPTION:") {
                description = Some(line[12..].trim().to_string());
            } else if line.starts_with("DTSTART") {
                start = Self::parse_ical_datetime(line);
            } else if line.starts_with("DTEND") {
                end = Self::parse_ical_datetime(line);
            } else if line.starts_with("LOCATION:") {
                location = Some(line[9..].trim().to_string());
            }
        }

        Some(CalendarEvent {
            uid,
            summary,
            description,
            start,
            end,
            location,
            calendar_id: calendar_id.to_string(),
            etag: None,
            ical_content: ical_content.to_string(),
        })
    }

    fn parse_ical_datetime(line: &str) -> Option<chrono::DateTime<chrono::Utc>> {
        let colon_pos = line.find(':')?;
        let value = line[colon_pos + 1..].trim();

        if value.len() >= 15 {
            let year: i32 = value[0..4].parse().ok()?;
            let month: u32 = value[4..6].parse().ok()?;
            let day: u32 = value[6..8].parse().ok()?;
            let hour: u32 = value[9..11].parse().ok()?;
            let min: u32 = value[11..13].parse().ok()?;
            let sec: u32 = value[13..15].parse().ok()?;

            chrono::NaiveDate::from_ymd_opt(year, month, day)
                .and_then(|d| d.and_hms_opt(hour, min, sec))
                .map(|dt| chrono::DateTime::from_naive_utc_and_offset(dt, chrono::Utc))
        } else if value.len() >= 8 {
            let year: i32 = value[0..4].parse().ok()?;
            let month: u32 = value[4..6].parse().ok()?;
            let day: u32 = value[6..8].parse().ok()?;

            chrono::NaiveDate::from_ymd_opt(year, month, day)
                .map(|d| d.and_hms_opt(0, 0, 0))
                .flatten()
                .map(|dt| chrono::DateTime::from_naive_utc_and_offset(dt, chrono::Utc))
        } else {
            None
        }
    }

    pub fn get_event(&self, calendar_id: &str, uid: &str) -> Result<CalendarEvent, StorageError> {
        let ics_path = self
            .base_path
            .join("calendars")
            .join(calendar_id)
            .join(format!("{}.ics", uid));

        if !ics_path.exists() {
            return Err(StorageError::EventNotFound);
        }

        let content = fs::read_to_string(&ics_path)?;
        self.parse_ics_content(&content, calendar_id, uid)
            .ok_or(StorageError::EventNotFound)
    }

    pub fn upsert_event(&self, event: &CalendarEvent) -> Result<bool, StorageError> {
        let ics_path = self
            .base_path
            .join("calendars")
            .join(&event.calendar_id)
            .join(format!("{}.ics", event.uid));

        let exists = ics_path.exists();
        fs::write(&ics_path, &event.ical_content)?;
        Ok(!exists)
    }

    pub fn delete_event(&self, calendar_id: &str, uid: &str) -> Result<(), StorageError> {
        let ics_path = self
            .base_path
            .join("calendars")
            .join(calendar_id)
            .join(format!("{}.ics", uid));

        if ics_path.exists() {
            fs::remove_file(&ics_path)?;
        }
        Ok(())
    }
}
