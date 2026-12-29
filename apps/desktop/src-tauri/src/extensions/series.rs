//! Series information of the information provider (#91). It is stored apart
//! from the library's own metadata and never written over it, so what
//! recognition or an administrator recorded stays.
use std::path::Path;

use media_core::extensions::{Kind, Series};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use super::{Extensions, explain, rows, sql};
use crate::{
    library::{Name, parse_name},
    parental::Access,
};

/// How long an answer is used before the provider is asked again.
const MATCH_AGE: &str = "-7 days";
const NO_MATCH_AGE: &str = "-1 day";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesInfo {
    /// The extension that provided it.
    pub extension: String,
    pub title: String,
    pub summary: Option<String>,
    pub artwork_url: Option<String>,
    pub cast: Vec<String>,
    pub episode_title: Option<String>,
    pub episode_summary: Option<String>,
    pub attribution: String,
    pub attribution_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SeriesAnswer {
    pub info: Option<SeriesInfo>,
    /// Why the provider could not be asked; `info` is then the last answer.
    pub error: Option<String>,
}

impl SeriesInfo {
    fn new(extension: String, series: Series, season: u16, number: u16) -> Self {
        let episode = series
            .episodes
            .into_iter()
            .find(|e| e.season == u32::from(season) && e.episode == u32::from(number));
        let (episode_title, episode_summary) = match episode {
            Some(episode) => (Some(episode.title), episode.summary),
            None => (None, None),
        };
        Self {
            extension,
            title: series.title,
            summary: series.summary,
            artwork_url: series.artwork_url,
            cast: series
                .cast
                .into_iter()
                .take(10)
                .map(|member| match member.character {
                    Some(character) => format!("{} as {character}", member.name),
                    None => member.name,
                })
                .collect(),
            episode_title,
            episode_summary,
            attribution: series.attribution.text,
            attribution_url: series.attribution.url,
        }
    }
}

impl Extensions {
    /// What the information provider says of the series of the episode at
    /// `path`; `None` for anything else.
    pub fn series_info(&self, path: &str) -> Result<SeriesAnswer, String> {
        let nothing = SeriesAnswer {
            info: None,
            error: None,
        };
        let profile = self.0.library.active_profile().unwrap_or(0);
        let conn = self.conn()?;
        let allowed = Access::load(&conn, profile)
            .and_then(|access| access.allows_path(&conn, path))
            .map_err(sql)?;
        // Only names of library files leave the machine.
        if !allowed || !self.0.library.contains_file(path) {
            return Ok(nothing);
        }
        let Some(Name::Episode {
            title,
            season,
            episode,
        }) = parse_name(Path::new(path))
        else {
            return Ok(nothing);
        };
        let key = title.to_lowercase();
        let cached: Option<(String, Option<String>, bool)> = conn
            .query_row(
                "SELECT extension_id, payload, fetched_at > strftime('%Y-%m-%dT%H:%M:%SZ', 'now',
                    CASE WHEN payload IS NULL THEN ?3 ELSE ?2 END)
                 FROM extension_series WHERE series_key = ?1",
                params![key, MATCH_AGE, NO_MATCH_AGE],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(sql)?;
        let parse = |extension: &str, payload: Option<&str>| {
            let series: Series = serde_json::from_str(payload?).ok()?;
            if let Some(url) = &series.artwork_url {
                self.shown(extension, url);
            }
            Some(SeriesInfo::new(extension.into(), series, season, episode))
        };
        if let Some((extension, payload, true)) = &cached {
            return Ok(SeriesAnswer {
                info: parse(extension, payload.as_deref()),
                error: None,
            });
        }
        let previous = cached
            .as_ref()
            .and_then(|(extension, payload, _)| parse(extension, payload.as_deref()));
        // One provider answers: the first enabled one, by name.
        let provider = rows(&conn)?.into_iter().find(|row| {
            row.enabled
                && self
                    .read_installed(&row.install_path)
                    .is_ok_and(|(m, _)| m.kind == Kind::InformationProvider)
        });
        let Some(provider) = provider else {
            return Ok(SeriesAnswer {
                info: previous,
                error: None,
            });
        };
        let outcome = self.0.runtime.metadata_series(&provider.id, &title, None);
        let stopped = self.account(&provider.id)?;
        match outcome {
            Ok(series) => {
                let payload = series
                    .as_ref()
                    .map(serde_json::to_string)
                    .transpose()
                    .map_err(|e| e.to_string())?;
                conn.execute(
                    "INSERT OR REPLACE INTO extension_series (series_key, extension_id, payload)
                     VALUES (?1, ?2, ?3)",
                    params![key, provider.id, payload],
                )
                .map_err(sql)?;
                Ok(SeriesAnswer {
                    info: parse(&provider.id, payload.as_deref()),
                    error: None,
                })
            }
            Err(error) => Ok(SeriesAnswer {
                info: previous,
                error: Some(stopped.unwrap_or_else(|| explain(&provider.name, &error))),
            }),
        }
    }
}
