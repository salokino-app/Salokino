//! What the interface is told about extensions.
use std::collections::HashSet;

use media_core::extensions::{
    Manifest, Permission, SettingKind, Tile,
    package::{CatalogEntry, Package},
};
use serde::Serialize;
use serde_json::Value;

use super::Row;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub sha256: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub permissions: Vec<String>,
    /// Requested but not yet accepted; all of them for a first installation.
    pub new_permissions: Vec<String>,
    pub installed_version: Option<String>,
}

impl Preview {
    pub(super) fn new(
        package: &Package,
        installed_version: Option<String>,
        granted: &HashSet<Permission>,
    ) -> Self {
        let manifest = &package.manifest;
        Self {
            sha256: package.sha256.clone(),
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            author: manifest.author.clone(),
            description: manifest.description.clone(),
            permissions: manifest
                .permissions
                .iter()
                .map(ToString::to_string)
                .collect(),
            new_permissions: manifest
                .permissions
                .iter()
                .filter(|p| !granted.contains(p))
                .map(ToString::to_string)
                .collect(),
            installed_version,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItem {
    pub file: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub installed_version: Option<String>,
}

impl CatalogItem {
    pub(super) fn new(entry: CatalogEntry, installed_version: Option<String>) -> Self {
        Self {
            file: entry.file,
            id: entry.id,
            name: entry.name,
            version: entry.version,
            description: entry.description,
            installed_version,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingField {
    pub key: String,
    pub label: String,
    /// `boolean`, `text` or `choice`.
    pub kind: &'static str,
    pub choices: Vec<String>,
    pub value: Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    /// `user` or `failures` while disabled.
    pub disabled_reason: Option<String>,
    pub permissions: Vec<String>,
    pub settings: Vec<SettingField>,
    /// Why it cannot run, if it cannot.
    pub problem: Option<String>,
}

impl Installed {
    pub(super) fn new(
        row: Row,
        manifest: Result<Manifest, String>,
        granted: &HashSet<Permission>,
        problem: Option<String>,
    ) -> Self {
        let mut permissions: Vec<_> = granted.iter().map(ToString::to_string).collect();
        permissions.sort();
        let (description, settings, unreadable) = match manifest {
            Ok(manifest) => {
                let fields = manifest
                    .settings
                    .iter()
                    .map(|setting| {
                        let (kind, choices) = match &setting.kind {
                            SettingKind::Boolean => ("boolean", Vec::new()),
                            SettingKind::Text => ("text", Vec::new()),
                            SettingKind::Choice { choices } => ("choice", choices.clone()),
                        };
                        SettingField {
                            key: setting.key.clone(),
                            label: setting.label.clone(),
                            kind,
                            choices,
                            value: row
                                .settings
                                .get(&setting.key)
                                .unwrap_or(&setting.default)
                                .clone(),
                        }
                    })
                    .collect();
                (manifest.description, fields, None)
            }
            Err(error) => (String::new(), Vec::new(), Some(error)),
        };
        Self {
            id: row.id,
            name: row.name,
            version: row.version,
            description,
            enabled: row.enabled,
            disabled_reason: row.disabled_reason,
            permissions,
            settings,
            problem: problem.or(unreadable),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Source {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct Widget {
    pub id: String,
    pub name: String,
    pub tile: Option<Tile>,
    pub error: Option<String>,
}
