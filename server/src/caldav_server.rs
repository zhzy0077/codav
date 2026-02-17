use crate::storage::{CalendarEvent, Storage};
use axum::{
    body::Body,
    extract::{Path, Query, State as AxumState},
    http::{header, Method, StatusCode, header::HeaderMap},
    response::Response,
    routing::{get, any},
    Router,
};
use base64::Engine;
use quick_xml::events::Event;
use quick_xml::Reader;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use uuid::Uuid;

#[derive(Clone)]
pub struct CalDavState {
    pub storage: Arc<RwLock<Storage>>,
    pub local_calendar_credentials: Arc<RwLock<HashMap<String, (String, String)>>>,
}

pub fn create_router(storage: Arc<RwLock<Storage>>, local_calendar_credentials: Arc<RwLock<HashMap<String, (String, String)>>>) -> Router {
    let state = CalDavState { storage, local_calendar_credentials };

    Router::new()
        .route("/", any(root_handler))
        .route("/calendars", any(calendars_handler))
        .route("/calendars/", any(calendars_handler))
        .route("/calendars/:id", any(calendar_handler).put(put_calendar_handler).delete(delete_calendar_handler))
        .route("/calendars/:id/", any(calendar_handler).put(put_calendar_handler).delete(delete_calendar_handler))
        .route("/calendars/:id/:uid.ics", get(get_event).put(put_event).delete(delete_event))
        .with_state(state)
}

#[derive(Debug, Deserialize)]
pub struct PropfindQuery {
    depth: Option<String>,
}

fn extract_credentials(headers: &HeaderMap, calendar_id: &str, state: &CalDavState) -> Option<(String, String)> {
    if let Some(auth) = headers.get("authorization") {
        if let Ok(auth_str) = auth.to_str() {
            if auth_str.starts_with("Basic ") {
                if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(auth_str[6..].as_bytes()) {
                    if let Ok(cred_str) = String::from_utf8(decoded) {
                        if let Some((username, password)) = cred_str.split_once(':') {
                            if let Ok(creds) = state.local_calendar_credentials.read() {
                                if let Some((stored_user, stored_pass)) = creds.get(calendar_id) {
                                    if username == stored_user && password == stored_pass {
                                        return Some((username.to_string(), password.to_string()));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

async fn root_handler(
    AxumState(state): AxumState<CalDavState>,
    Query(query): Query<PropfindQuery>,
    method: Method,
    _headers: HeaderMap,
) -> Response {
    let depth = query.depth.as_deref().unwrap_or("0");
    
    if method.as_str() == "PROPFIND" || method == Method::GET {
        let calendars = state.storage.read().unwrap().get_calendars();
        let all_events = state.storage.read().unwrap().get_all_events().unwrap_or_default();
        
        let body = build_root_response(&calendars, &all_events, depth);

        return Response::builder()
            .status(StatusCode::MULTI_STATUS)
            .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
            .header(header::CONTENT_LENGTH, body.len())
            .body(Body::from(body))
            .unwrap();
    }

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(Body::from("<html><body>CalDAV Server</body></html>"))
        .unwrap()
}

fn build_root_response(calendars: &[crate::storage::Calendar], all_events: &[CalendarEvent], depth: &str) -> String {
    let mut xml = String::from(r#"<?xml version="1.0" encoding="utf-8"?><multistatus xmlns="DAV:">"#);

    xml.push_str(&build_resource_xml("/", "Root", "collection", None));

    if depth == "1" {
        xml.push_str(&build_resource_xml("/calendars/", "Calendars", "collection", None));
        
        for cal in calendars {
            let href = format!("/calendars/{}/", cal.id);
            let name = cal.name.clone();
            xml.push_str(&build_resource_xml(&href, &name, "calendar", None));
        }

        if !all_events.is_empty() {
            xml.push_str(&build_resource_xml("/calendars/all/", "All Events", "calendar", None));
        }
    }

    xml.push_str("</multistatus>");
    xml
}

fn build_resource_xml(href: &str, display_name: &str, resource_type: &str, etag: Option<&str>) -> String {
    let mut xml = String::new();
    xml.push_str("<response>");
    xml.push_str(&format!("<href>{}</href>", escape_xml(href)));
    xml.push_str("<propstat>");
    xml.push_str("<prop>");
    
    match resource_type {
        "collection" => {
            xml.push_str("<resourcetype><collection/></resourcetype>");
        }
        "calendar" => {
            xml.push_str("<resourcetype><collection/><calendar xmlns=\"urn:ietf:params:xml:ns:caldav\"/></resourcetype>");
        }
        _ => {}
    }
    
    xml.push_str(&format!("<displayname>{}</displayname>", escape_xml(display_name)));
    
    if let Some(e) = etag {
        xml.push_str(&format!("<getetag>{}</getetag>", escape_xml(e)));
    }
    
    xml.push_str("</prop>");
    xml.push_str("</propstat>");
    xml.push_str("</response>");
    xml
}

async fn calendars_handler(
    AxumState(state): AxumState<CalDavState>,
    Query(query): Query<PropfindQuery>,
) -> Response {
    let depth = query.depth.as_deref().unwrap_or("1");
    let calendars = state.storage.read().unwrap().get_calendars();
    let all_events = state.storage.read().unwrap().get_all_events().unwrap_or_default();
    
    let body = build_calendars_response(&calendars, &all_events, depth);

    Response::builder()
        .status(StatusCode::MULTI_STATUS)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .header(header::CONTENT_LENGTH, body.len())
        .body(Body::from(body))
        .unwrap()
}

fn build_calendars_response(calendars: &[crate::storage::Calendar], all_events: &[CalendarEvent], _depth: &str) -> String {
    let mut xml = String::from(r#"<?xml version="1.0" encoding="utf-8"?><multistatus xmlns="DAV:">"#);

    for cal in calendars {
        let href = format!("/calendars/{}/", cal.id);
        let name = cal.name.clone();
        let desc = cal.description.as_deref().unwrap_or("");
        
        xml.push_str("<response>");
        xml.push_str(&format!("<href>{}</href>", escape_xml(&href)));
        xml.push_str("<propstat>");
        xml.push_str("<prop>");
        xml.push_str("<resourcetype><collection/><calendar xmlns=\"urn:ietf:params:xml:ns:caldav\"/></resourcetype>");
        xml.push_str(&format!("<displayname>{}</displayname>", escape_xml(&name)));
        xml.push_str(&format!("<description>{}</description>", escape_xml(desc)));
        xml.push_str("</prop>");
        xml.push_str("</propstat>");
        xml.push_str("</response>");
    }

    if !all_events.is_empty() {
        xml.push_str("<response>");
        xml.push_str("<href>/calendars/all/</href>");
        xml.push_str("<propstat>");
        xml.push_str("<prop>");
        xml.push_str("<resourcetype><collection/><calendar xmlns=\"urn:ietf:params:xml:ns:caldav\"/></resourcetype>");
        xml.push_str("<displayname>All Events</displayname>");
        xml.push_str("<description>All synced events</description>");
        xml.push_str("</prop>");
        xml.push_str("</propstat>");
        xml.push_str("</response>");
    }

    xml.push_str("</multistatus>");
    xml
}

async fn calendar_handler(
    AxumState(state): AxumState<CalDavState>,
    Path(calendar_id): Path<String>,
    method: Method,
    Query(query): Query<PropfindQuery>,
    _headers: HeaderMap,
    body: String,
) -> Response {
    let calendar_id = calendar_id.trim_end_matches('/');
    
    if method.as_str() == "PROPFIND" {
        let depth = query.depth.as_deref().unwrap_or("0");
        
        let (name, description) = if calendar_id == "all" {
            ("All Events".to_string(), Some("All synced events from all calendars".to_string()))
        } else {
            match state.storage.read().unwrap().get_calendar(calendar_id) {
                Ok(cal) => (cal.name, cal.description),
                Err(_) => {
                    return Response::builder()
                        .status(StatusCode::NOT_FOUND)
                        .body(Body::empty())
                        .unwrap();
                }
            }
        };

        let events = state.storage.read()
            .unwrap()
            .get_events_in_range(calendar_id, None, None)
            .unwrap_or_default();
        
        let body = build_calendar_propfind_response(calendar_id, &name, description.as_deref(), depth, &events);

        return Response::builder()
            .status(StatusCode::MULTI_STATUS)
            .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
            .header(header::CONTENT_LENGTH, body.len())
            .body(Body::from(body))
            .unwrap();
    }

    let (start, end) = parse_calendar_query(&body);

    let events = if calendar_id == "all" {
        state.storage.read().unwrap().get_all_events().unwrap_or_default()
    } else {
        state.storage.read()
            .unwrap()
            .get_events_in_range(calendar_id, start.as_deref(), end.as_deref())
            .unwrap_or_default()
    };

    let xml = build_calendar_report_response(calendar_id, &events);

    Response::builder()
        .status(StatusCode::MULTI_STATUS)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .header(header::CONTENT_LENGTH, xml.len())
        .body(Body::from(xml))
        .unwrap()
}

async fn put_calendar_handler(
    AxumState(_state): AxumState<CalDavState>,
    Path(calendar_id): Path<String>,
    method: Method,
    _headers: HeaderMap,
    _body: String,
) -> Response {
    let _calendar_id = calendar_id.trim_end_matches('/');
    
    if method == Method::PUT {
        return Response::builder()
            .status(StatusCode::CREATED)
            .header(header::CONTENT_TYPE, "text/plain")
            .body(Body::from("Calendar resource created"))
            .unwrap();
    }

    Response::builder()
        .status(StatusCode::METHOD_NOT_ALLOWED)
        .body(Body::empty())
        .unwrap()
}

async fn delete_calendar_handler(
    AxumState(state): AxumState<CalDavState>,
    Path(calendar_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let calendar_id = calendar_id.trim_end_matches('/');
    
    if extract_credentials(&headers, calendar_id, &state).is_none() {
        return Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .header(header::WWW_AUTHENTICATE, "Basic realm=\"CalDAV\"")
            .body(Body::empty())
            .unwrap();
    }

    Response::builder()
        .status(StatusCode::FORBIDDEN)
        .body(Body::from("Cannot delete calendars via CalDAV"))
        .unwrap()
}

fn build_calendar_propfind_response(calendar_id: &str, name: &str, description: Option<&str>, depth: &str, events: &[CalendarEvent]) -> String {
    let href = format!("/calendars/{}/", calendar_id);
    let desc = description.unwrap_or("");
    
    let mut xml = String::from(r#"<?xml version="1.0" encoding="utf-8"?><multistatus xmlns="DAV:">"#);
    xml.push_str("<response>");
    xml.push_str(&format!("<href>{}</href>", escape_xml(&href)));
    xml.push_str("<propstat>");
    xml.push_str("<prop>");
    xml.push_str("<resourcetype><collection/><calendar xmlns=\"urn:ietf:params:xml:ns:caldav\"/></resourcetype>");
    xml.push_str(&format!("<displayname>{}</displayname>", escape_xml(name)));
    xml.push_str(&format!("<description>{}</description>", escape_xml(desc)));
    xml.push_str("<supported-calendar-component-set xmlns=\"urn:ietf:params:xml:ns:caldav\"><comp name=\"VEVENT\"/></supported-calendar-component-set>");
    xml.push_str("</prop>");
    xml.push_str("</propstat>");
    xml.push_str("</response>");
    
    if depth == "1" {
        for event in events {
            let event_href = format!("/calendars/{}/{}.ics", calendar_id, event.uid);
            let etag = event.etag.as_deref().unwrap_or("");
            xml.push_str("<response>");
            xml.push_str(&format!("<href>{}</href>", escape_xml(&event_href)));
            xml.push_str("<propstat>");
            xml.push_str("<prop>");
            xml.push_str(&format!("<getetag>{}</getetag>", escape_xml(etag)));
            xml.push_str("<getcontenttype>text/calendar; charset=utf-8; component=vevent</getcontenttype>");
            xml.push_str("</prop>");
            xml.push_str("</propstat>");
            xml.push_str("</response>");
        }
    }
    
    xml.push_str("</multistatus>");
    xml
}

fn build_calendar_report_response(calendar_id: &str, events: &[CalendarEvent]) -> String {
    let mut xml = String::from(r#"<?xml version="1.0" encoding="utf-8"?><multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">"#);

    for event in events {
        let href = format!("/calendars/{}/{}.ics", calendar_id, event.uid);
        let etag = event.etag.as_deref().unwrap_or("");
        let ical = &event.ical_content;

        xml.push_str("<response>");
        xml.push_str(&format!("<href>{}</href>", escape_xml(&href)));
        xml.push_str("<propstat>");
        xml.push_str("<prop>");
        xml.push_str(&format!("<getetag>{}</getetag>", escape_xml(etag)));
        xml.push_str("<calendar-data>");
        xml.push_str(&escape_xml(ical));
        xml.push_str("</calendar-data>");
        xml.push_str("</prop>");
        xml.push_str("</propstat>");
        xml.push_str("</response>");
    }

    xml.push_str("</multistatus>");
    xml
}

fn parse_calendar_query(body: &str) -> (Option<String>, Option<String>) {
    let mut reader = Reader::from_str(body);
    reader.trim_text(true);

    let mut buf = Vec::new();
    let mut start = None;
    let mut end = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "C:time-range" || name == "time-range" {
                    for attr in e.attributes().flatten() {
                        let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                        let value = String::from_utf8_lossy(&attr.value).to_string();
                        if key == "start" {
                            start = Some(value);
                        } else if key == "end" {
                            end = Some(value);
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            _ => {}
        }
        buf.clear();
    }

    (start, end)
}

async fn get_event(
    AxumState(state): AxumState<CalDavState>,
    Path((calendar_id, uid)): Path<(String, String)>,
) -> Response {
    let calendar_id = calendar_id.trim_end_matches('/');
    let uid = uid.trim_end_matches(".ics");

    if calendar_id == "all" {
        match state.storage.read().unwrap().get_all_events().unwrap_or_default().into_iter().find(|e| e.uid == uid) {
            Some(event) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/calendar; charset=utf-8")
                .header(header::CONTENT_LENGTH, event.ical_content.len())
                .body(Body::from(event.ical_content))
                .unwrap(),
            None => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::empty())
                .unwrap(),
        }
    } else {
        match state.storage.read().unwrap().get_event(calendar_id, uid) {
            Ok(event) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/calendar; charset=utf-8")
                .header(header::CONTENT_LENGTH, event.ical_content.len())
                .body(Body::from(event.ical_content))
                .unwrap(),
            Err(_) => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::empty())
                .unwrap(),
        }
    }
}

async fn put_event(
    AxumState(state): AxumState<CalDavState>,
    Path((calendar_id, uid)): Path<(String, String)>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let calendar_id = calendar_id.trim_end_matches('/');
    let uid = uid.trim_end_matches(".ics").to_string();
    
    let calendar = match state.storage.read().unwrap().get_local_calendar(calendar_id) {
        Ok(Some(cal)) => cal,
        _ => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::empty())
                .unwrap();
        }
    };

    if !calendar.is_local {
        return Response::builder()
            .status(StatusCode::FORBIDDEN)
            .body(Body::from("Cannot modify synced calendars"))
            .unwrap();
    }
    
    if extract_credentials(&headers, calendar_id, &state).is_none() {
        return Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .header(header::WWW_AUTHENTICATE, "Basic realm=\"CalDAV\"")
            .body(Body::empty())
            .unwrap();
    }

    let summary = extract_summary_from_ical(&body).unwrap_or_else(|| "Untitled".to_string());
    let (start, end) = extract_times_from_ical(&body);
    let description = extract_description_from_ical(&body);
    let location = extract_location_from_ical(&body);

    let event = CalendarEvent {
        uid: uid.clone(),
        summary,
        description,
        start,
        end,
        location,
        calendar_id: calendar_id.to_string(),
        etag: Some(format!("\"{}\"", Uuid::new_v4())),
        ical_content: body,
    };

    match state.storage.read().unwrap().upsert_event(&event) {
        Ok(_) => {
            let etag = event.etag.unwrap_or_default();
            Response::builder()
                .status(StatusCode::CREATED)
                .header(header::ETAG, &etag)
                .header(header::CONTENT_TYPE, "text/calendar")
                .body(Body::empty())
                .unwrap()
        }
        Err(e) => {
            tracing::error!("Failed to save event: {}", e);
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::empty())
                .unwrap()
        }
    }
}

async fn delete_event(
    AxumState(state): AxumState<CalDavState>,
    Path((calendar_id, uid)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let calendar_id = calendar_id.trim_end_matches('/');
    let uid = uid.trim_end_matches(".ics");
    
    let calendar = match state.storage.read().unwrap().get_local_calendar(calendar_id) {
        Ok(Some(cal)) => cal,
        _ => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::empty())
                .unwrap();
        }
    };

    if !calendar.is_local {
        return Response::builder()
            .status(StatusCode::FORBIDDEN)
            .body(Body::from("Cannot modify synced calendars"))
            .unwrap();
    }
    
    if extract_credentials(&headers, calendar_id, &state).is_none() {
        return Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .header(header::WWW_AUTHENTICATE, "Basic realm=\"CalDAV\"")
            .body(Body::empty())
            .unwrap();
    }

    match state.storage.read().unwrap().delete_event(calendar_id, uid) {
        Ok(_) => {
            Response::builder()
                .status(StatusCode::NO_CONTENT)
                .body(Body::empty())
                .unwrap()
        }
        Err(e) => {
            tracing::error!("Failed to delete event: {}", e);
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::empty())
                .unwrap()
        }
    }
}

fn extract_summary_from_ical(ical: &str) -> Option<String> {
    for line in ical.lines() {
        if line.starts_with("SUMMARY:") {
            return Some(line[8..].trim().to_string());
        }
    }
    None
}

fn extract_description_from_ical(ical: &str) -> Option<String> {
    for line in ical.lines() {
        if line.starts_with("DESCRIPTION:") {
            return Some(line[13..].trim().to_string());
        }
    }
    None
}

fn extract_location_from_ical(ical: &str) -> Option<String> {
    for line in ical.lines() {
        if line.starts_with("LOCATION:") {
            return Some(line[9..].trim().to_string());
        }
    }
    None
}

fn extract_times_from_ical(ical: &str) -> (Option<chrono::DateTime<chrono::Utc>>, Option<chrono::DateTime<chrono::Utc>>) {
    let mut start = None;
    let mut end = None;
    
    for line in ical.lines() {
        if line.starts_with("DTSTART") {
            if let Some(time) = parse_ical_time(line) {
                start = Some(time);
            }
        } else if line.starts_with("DTEND") {
            if let Some(time) = parse_ical_time(line) {
                end = Some(time);
            }
        }
    }
    
    (start, end)
}

fn parse_ical_time(line: &str) -> Option<chrono::DateTime<chrono::Utc>> {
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

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
