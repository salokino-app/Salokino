//! The data of `extensions/api/messages.schema.json`, which is enforced on
//! every message.
use super::Failure;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::LazyLock};

const SCHEMA: &str = include_str!("../../../../extensions/api/messages.schema.json");

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    PermissionDenied,
    InvalidRequest,
    NotFound,
    Unsupported,
    NoSession,
    Network,
    LimitExceeded,
    Unavailable,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct HostError {
    pub code: ErrorCode,
    pub message: String,
}

impl HostError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into().chars().take(500).collect(),
        }
    }

    pub(super) fn denied(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::PermissionDenied, message)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Attribution {
    pub text: String,
    pub url: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct SourceItem {
    pub id: String,
    pub title: String,
    pub year: Option<u16>,
    pub description: Option<String>,
    pub artwork_url: Option<String>,
    pub age_rating: Option<u8>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct SourcePage {
    pub items: Vec<SourceItem>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct MediaLink {
    pub title: String,
    pub url: String,
    pub mime_type: Option<String>,
    pub age_rating: Option<u8>,
    pub attribution: Attribution,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Series {
    pub provider_id: String,
    pub title: String,
    pub year: Option<u16>,
    pub summary: Option<String>,
    pub artwork_url: Option<String>,
    pub age_rating: Option<u8>,
    #[serde(default)]
    pub cast: Vec<CastMember>,
    #[serde(default)]
    pub episodes: Vec<Episode>,
    pub attribution: Attribution,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct CastMember {
    pub name: String,
    pub character: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Episode {
    pub season: u32,
    pub episode: u32,
    pub title: String,
    pub summary: Option<String>,
    pub air_date: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Tile {
    pub title: String,
    pub body: TileBody,
    #[serde(default)]
    pub actions: Vec<TileAction>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum TileBody {
    Text { text: String },
    Value { label: String, value: String },
    List { items: Vec<String> },
    Image { url: String, alt: String },
    Countdown { label: String, remaining_ms: u64 },
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct TileAction {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackEventKind {
    Started,
    Paused,
    Resumed,
    Stopped,
    Ended,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlaybackEvent {
    pub event: PlaybackEventKind,
    pub session: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackStatus {
    Idle,
    Playing,
    Paused,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PlaybackState {
    pub session: Option<String>,
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct LibraryItem {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub year: Option<u16>,
    pub age_rating: Option<u8>,
    /// The explicit flag of music, which has no age level. For the host's check
    /// only: a guest never sees it.
    #[serde(skip)]
    pub explicit: Option<bool>,
}

struct Schema {
    defs: serde_json::Map<String, Value>,
    validators: HashMap<String, jsonschema::Validator>,
}

static MESSAGES: LazyLock<Schema> = LazyLock::new(|| {
    let schema: Value = serde_json::from_str(SCHEMA).expect("bundled schema");
    let defs = schema["$defs"].as_object().expect("bundled schema").clone();
    let validators = defs
        .keys()
        .filter(|name| {
            name.ends_with(".result") || name.ends_with("Request") || *name == "errorResponse"
        })
        .map(|name| {
            let root = json!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "$ref": format!("#/$defs/{name}"),
                "$defs": defs,
            });
            let validator = jsonschema::validator_for(&root).expect("bundled schema");
            (name.clone(), validator)
        })
        .collect();
    Schema { defs, validators }
});

pub(super) fn is_valid(definition: &str, instance: &Value) -> bool {
    MESSAGES
        .validators
        .get(definition)
        .is_some_and(|validator| validator.is_valid(instance))
}

pub(super) fn has_host_op(op: &str) -> bool {
    MESSAGES.defs.contains_key(&format!("host.{op}.params"))
}

/// A guest response is the typed result or its error; anything else breaks the ABI.
pub(super) fn read_response<T: DeserializeOwned>(
    op: &str,
    mut response: Value,
) -> Result<Result<T, HostError>, Option<Failure>> {
    let broken = || Some(Failure::Abi(format!("invalid response to {op}")));
    if is_valid("errorResponse", &response) {
        return serde_json::from_value(response["error"].take())
            .map(Err)
            .map_err(|_| broken());
    }
    match response.as_object_mut() {
        Some(object) if object.len() == 1 => {
            let result = object.remove("ok").ok_or_else(broken)?;
            if !is_valid(&format!("guest.{op}.result"), &result) {
                return Err(broken());
            }
            serde_json::from_value(result).map(Ok).map_err(|_| broken())
        }
        _ => Err(broken()),
    }
}
