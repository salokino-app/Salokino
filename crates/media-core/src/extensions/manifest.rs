//! `manifest.json`, validated against the published schema.
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{collections::HashSet, fmt, str::FromStr, sync::LazyLock};

const SCHEMA: &str = include_str!("../../../../extensions/api/manifest.schema.json");

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    ContentSource,
    InformationProvider,
    Widget,
    Service,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Hash)]
#[serde(try_from = "String")]
pub enum Permission {
    /// An exact hostname, or `*.` and a domain for its subdomains.
    Network(String),
    LibraryRead,
    PlaybackControl,
    PlaybackEvents,
    Storage,
    HomeWidget,
}

impl FromStr for Permission {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, String> {
        Ok(match value {
            "library.read" => Self::LibraryRead,
            "playback.control" => Self::PlaybackControl,
            "playback.events" => Self::PlaybackEvents,
            "storage" => Self::Storage,
            "ui.home-widget" => Self::HomeWidget,
            _ => match value.strip_prefix("network:") {
                Some(domain) if !domain.is_empty() => Self::Network(domain.to_owned()),
                _ => return Err(format!("unknown permission {value}")),
            },
        })
    }
}

impl TryFrom<String> for Permission {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        value.parse()
    }
}

/// The manifest spelling.
impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Network(domain) => return write!(f, "network:{domain}"),
            Self::LibraryRead => "library.read",
            Self::PlaybackControl => "playback.control",
            Self::PlaybackEvents => "playback.events",
            Self::Storage => "storage",
            Self::HomeWidget => "ui.home-widget",
        })
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Setting {
    pub key: String,
    pub label: String,
    #[serde(flatten)]
    pub kind: SettingKind,
    pub default: Value,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SettingKind {
    Boolean,
    Text,
    Choice { choices: Vec<String> },
}

impl Setting {
    fn accepts(&self, value: &Value) -> bool {
        match &self.kind {
            SettingKind::Boolean => value.is_boolean(),
            SettingKind::Text => value.as_str().is_some_and(|s| s.chars().count() <= 500),
            SettingKind::Choice { choices } => value
                .as_str()
                .is_some_and(|s| choices.iter().any(|c| c == s)),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub permissions: Vec<Permission>,
    pub entry: String,
    #[serde(default)]
    pub settings: Vec<Setting>,
}

impl Manifest {
    pub fn parse(json: &[u8]) -> Result<Self, String> {
        static VALIDATOR: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
            let schema: Value = serde_json::from_str(SCHEMA).expect("bundled schema");
            jsonschema::validator_for(&schema).expect("bundled schema")
        });
        let value: Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
        VALIDATOR.validate(&value).map_err(|e| e.to_string())?;
        let manifest: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        let mut keys = HashSet::new();
        for setting in &manifest.settings {
            if !keys.insert(&setting.key) || !setting.accepts(&setting.default) {
                return Err(format!("invalid setting {}", setting.key));
            }
        }
        Ok(manifest)
    }

    /// Checks configured values and fills in the defaults.
    pub fn resolve_settings(
        &self,
        values: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        if let Some(key) = values
            .keys()
            .find(|key| self.settings.iter().all(|s| &s.key != *key))
        {
            return Err(format!("unknown setting {key}"));
        }
        self.settings
            .iter()
            .map(|setting| {
                let value = values.get(&setting.key).unwrap_or(&setting.default);
                if setting.accepts(value) {
                    Ok((setting.key.clone(), value.clone()))
                } else {
                    Err(format!("invalid value for setting {}", setting.key))
                }
            })
            .collect()
    }
}
