use crate::storage::Storage;
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, StatusCode},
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
        .route("/", get(root_propfind).head(root_head))
        .route("/calendars/", get(list_calendars))
        .route("/calendars/:id/", get(calendar_propfind).post(calendar_report))
        .route("/calendars/:id/:uid.ics", get(get_event))
        .with_state(state)
}

#[derive(Debug, Deserialize)]
pub struct PropfindQuery {
    #[serde(rename = "PROPFIND")]
    propfind: Option<String>,
    depth: Option<String>,
}

async fn root_head(State(state): State<CalDavState>) -> Response {
    let calendars = state.storage.get_calendars().unwrap_or_default();

    if calendars.is_empty() {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap();
    }

    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/xml; charset=utf-8")
        .body(Body::empty())
        .unwrap()
}

fn build_propfind_response(calendars: &[crate::models::Calendar], depth: &str) -> String {
    let mut xml = String::from(r#"<?xml version="1.0" encoding="utf-8"?><multistatus xmlns="DAV:">"#);

    if depth == "1" {
        for cal in calendars {
            let href = format!("/calendars/{}/", cal.id);
            let name = &cal.name;
            let desc = cal.description.as_deref().unwrap_or("");

            xml.push_str(&format!(
                r#"<response><href>{}</href><propstat><prop><resourcetype><collection/></resourcetype><displayname>{}</displayname><description>{}</description></prop></propstat></response>"#,
                escape_xml(&href),
                escape_xml(name),
                escape_xml(desc)
            ));
        }
    }

    xml.push_str("</multistatus>");
    xml
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

async fn root_propfind(
    State(state): State<CalDavState>,
    Query(query): Query<PropfindQuery>,
) -> Response {
    let depth = query.depth.as_deref().unwrap_or("0");
    let calendars = state.storage.get_calendars().unwrap_or_default();
    let body = build_propfind_response(&calendars, depth);

    Response::builder()
        .status(StatusCode::MULTI_STATUS)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .header(header::CONTENT_LENGTH, body.len())
        .body(Body::from(body))
        .unwrap()
}

async fn list_calendars(State(state): State<CalDavState>) -> Response {
    let calendars = state.storage.get_calendars().unwrap_or_default();
    let body = build_propfind_response(&calendars, "1");

    Response::builder()
        .status(StatusCode::MULTI_STATUS)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .header(header::CONTENT_LENGTH, body.len())
        .body(Body::from(body))
        .unwrap()
}

async fn calendar_propfind(
    State(state): State<CalDavState>,
    Path(calendar_id): Path<String>,
) -> Response {
    match state.storage.get_calendar(&calendar_id) {
        Ok(calendar) => {
            let body = build_propfind_response(&[calendar], "0");

            Response::builder()
                .status(StatusCode::MULTI_STATUS)
                .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
                .header(header::CONTENT_LENGTH, body.len())
                .body(Body::from(body))
                .unwrap()
        }
        Err(_) => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap(),
    }
}

async fn calendar_report(
    State(state): State<CalDavState>,
    Path(calendar_id): Path<String>,
    body: String,
) -> Response {
    let (start, end) = parse_calendar_query(&body);

    let events = state
        .storage
        .get_events_in_range(&calendar_id, start.as_deref(), end.as_deref())
        .unwrap_or_default();

    let mut xml = String::from(r#"<?xml version="1.0" encoding="utf-8"?><multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">"#);

    for event in &events {
        let href = format!("/calendars/{}/{}.ics", calendar_id, event.uid);
        let etag = event.etag.as_deref().unwrap_or("");
        let ical = &event.ical_content;

        xml.push_str(&format!(
            r#"<response><href>{}</href><propstat><prop><getetag>{}</getetag><calendar-data>{}</calendar-data></prop></propstat></response>"#,
            escape_xml(&href),
            escape_xml(etag),
            escape_xml(ical)
        ));
    }

    xml.push_str("</multistatus>");

    let body = xml;

    Response::builder()
        .status(StatusCode::MULTI_STATUS)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .header(header::CONTENT_LENGTH, body.len())
        .body(Body::from(body))
        .unwrap()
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
    let uid = uid.trim_end_matches(".ics");

    match state.storage.get_event(&calendar_id, uid) {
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
