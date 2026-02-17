use crate::storage::Storage;
use crate::models::CalendarEvent;
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, Method, StatusCode, header::HeaderMap},
    response::Response,
    routing::get,
    Router,
};
use quick_xml::events::Event;
use quick_xml::Reader;
use serde::Deserialize;
use std::sync::Arc;

#[derive(Clone)]
pub struct CalDavState {
    pub storage: Arc<Storage>,
}

pub fn create_router(storage: Arc<Storage>) -> Router {
    let state = CalDavState { storage };

    Router::new()
        .route("/", get(root_handler))
        .route("/calendars", get(calendars_handler))
        .route("/calendars/", get(calendars_handler))
        .route("/calendars/:id", get(calendar_handler))
        .route("/calendars/:id/", get(calendar_handler))
        .route("/calendars/:id/:uid.ics", get(get_event))
        .with_state(state)
}

#[derive(Debug, Deserialize)]
pub struct PropfindQuery {
    depth: Option<String>,
}

async fn root_handler(
    State(state): State<CalDavState>,
    Query(query): Query<PropfindQuery>,
    method: Method,
    _headers: HeaderMap,
) -> Response {
    let depth = query.depth.as_deref().unwrap_or("0");
    
    if method.as_str() == "PROPFIND" || method == Method::GET {
        let calendars = state.storage.get_calendars().unwrap_or_default();
        let all_events = state.storage.get_all_events().unwrap_or_default();
        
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

fn build_root_response(calendars: &[crate::models::Calendar], all_events: &[CalendarEvent], depth: &str) -> String {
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
    State(state): State<CalDavState>,
    Query(query): Query<PropfindQuery>,
) -> Response {
    let depth = query.depth.as_deref().unwrap_or("1");
    let calendars = state.storage.get_calendars().unwrap_or_default();
    let all_events = state.storage.get_all_events().unwrap_or_default();
    
    let body = build_calendars_response(&calendars, &all_events, depth);

    Response::builder()
        .status(StatusCode::MULTI_STATUS)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .header(header::CONTENT_LENGTH, body.len())
        .body(Body::from(body))
        .unwrap()
}

fn build_calendars_response(calendars: &[crate::models::Calendar], all_events: &[CalendarEvent], _depth: &str) -> String {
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
    State(state): State<CalDavState>,
    Path(calendar_id): Path<String>,
    method: Method,
    Query(query): Query<PropfindQuery>,
    body: String,
) -> Response {
    let calendar_id = calendar_id.trim_end_matches('/');
    
    if method.as_str() == "PROPFIND" {
        let depth = query.depth.as_deref().unwrap_or("0");
        
        let (name, description) = if calendar_id == "all" {
            ("All Events".to_string(), Some("All synced events from all calendars".to_string()))
        } else {
            match state.storage.get_calendar(calendar_id) {
                Ok(cal) => (cal.name, cal.description),
                Err(_) => {
                    return Response::builder()
                        .status(StatusCode::NOT_FOUND)
                        .body(Body::empty())
                        .unwrap();
                }
            }
        };

        let body = build_calendar_propfind_response(calendar_id, &name, description.as_deref(), depth);

        return Response::builder()
            .status(StatusCode::MULTI_STATUS)
            .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
            .header(header::CONTENT_LENGTH, body.len())
            .body(Body::from(body))
            .unwrap();
    }

    let (start, end) = parse_calendar_query(&body);

    let events = if calendar_id == "all" {
        state.storage.get_all_events().unwrap_or_default()
    } else {
        state.storage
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

fn build_calendar_propfind_response(calendar_id: &str, name: &str, description: Option<&str>, _depth: &str) -> String {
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
    State(state): State<CalDavState>,
    Path((calendar_id, uid)): Path<(String, String)>,
) -> Response {
    let calendar_id = calendar_id.trim_end_matches('/');
    let uid = uid.trim_end_matches(".ics");

    if calendar_id == "all" {
        match state.storage.get_all_events().unwrap_or_default().into_iter().find(|e| e.uid == uid) {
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
        match state.storage.get_event(calendar_id, uid) {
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

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
