use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarConfig {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub description: Option<String>,
    #[serde(flatten)]
    pub access: CalendarAccess,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum CalendarAccess {
    #[serde(rename = "local")]
    Local { username: String, password: String },
    #[serde(rename = "remote")]
    Remote {
        url: String,
        username: String,
        password: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CalendarsConfig {
    pub calendars: Vec<CalendarConfig>,
}
