//! TMDB v3 requests run serially on the recognition worker. The response cache
//! key is the request URL before credentials are attached.
use super::filename::Name;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use std::{
    error::Error,
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};
use url::Url;

pub(super) type Result<T> = std::result::Result<T, Box<dyn Error>>;

const API_BASE: &str = "https://api.themoviedb.org/3";
const IMAGE_BASE: &str = "https://image.tmdb.org/t/p/w342";

pub(super) struct Client {
    agent: ureq::Agent,
    api_base: String,
    image_base: String,
    key: String,
    next_request: Instant,
}

#[derive(Deserialize)]
struct Search {
    results: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    id: i64,
    #[serde(alias = "name")]
    title: String,
    #[serde(alias = "original_name")]
    original_title: Option<String>,
}

#[derive(Deserialize)]
struct Details {
    id: i64,
    #[serde(alias = "name")]
    title: String,
    #[serde(alias = "air_date")]
    release_date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    release_dates: Option<Results<Release>>,
    content_ratings: Option<Results<Rating>>,
}

#[derive(Deserialize)]
struct Results<T> {
    results: Vec<T>,
}

#[derive(Deserialize)]
struct Release {
    iso_3166_1: String,
    release_dates: Vec<Certification>,
}

#[derive(Deserialize)]
struct Certification {
    certification: Option<String>,
}

#[derive(Deserialize)]
struct Rating {
    iso_3166_1: String,
    rating: Option<String>,
}

impl Details {
    fn rating(&self, region: &str) -> Option<(&str, &str)> {
        for country in [region, "US"] {
            if let Some(releases) = &self.release_dates {
                for release in releases.results.iter().filter(|r| r.iso_3166_1 == country) {
                    if let Some(value) = release
                        .release_dates
                        .iter()
                        .filter_map(|r| r.certification.as_deref())
                        .find(|s| !s.trim().is_empty())
                    {
                        return Some((&release.iso_3166_1, value));
                    }
                }
            }
            if let Some(ratings) = &self.content_ratings {
                for r in ratings.results.iter().filter(|r| r.iso_3166_1 == country) {
                    if let Some(value) = r.rating.as_deref().filter(|s| !s.trim().is_empty()) {
                        return Some((&r.iso_3166_1, value));
                    }
                }
            }
        }
        None
    }
}

/// Salokino's five parental-control bands (ADR-017). Keep unknown labels unrated.
fn age_rating(country: &str, label: &str) -> Option<u8> {
    match (country, label.trim()) {
        ("US", "G" | "TV-G" | "TV-Y") | ("FR", "U" | "TP") => Some(0),
        ("US", "PG" | "TV-PG" | "TV-Y7" | "TV-Y7-FV") => Some(7),
        ("US", "PG-13" | "TV-14") | ("FR", "12") => Some(12),
        ("US", "R") | ("FR", "16") => Some(16),
        ("US", "NC-17" | "TV-MA") | ("FR", "18") => Some(18),
        // Numeric minimum ages from other regions are rounded up.
        (_, value) => match value.trim_end_matches('+').parse::<u8>().ok()? {
            0 => Some(0),
            1..=7 => Some(7),
            8..=12 => Some(12),
            13..=16 => Some(16),
            17..=18 => Some(18),
            _ => None,
        },
    }
}

impl Client {
    pub fn from_env() -> Option<Self> {
        Self::with_key(std::env::var("TMDB_API_KEY").ok().as_deref())
    }

    fn with_key(key: Option<&str>) -> Option<Self> {
        Self::with_base_urls(key, API_BASE, IMAGE_BASE)
    }

    /// Bases have no trailing slash. Tests point them at a local mock server.
    fn with_base_urls(key: Option<&str>, api_base: &str, image_base: &str) -> Option<Self> {
        let key = key?.trim();
        if key.is_empty() {
            return None;
        }
        Some(Self {
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(8)))
                .build()
                .into(),
            api_base: api_base.to_owned(),
            image_base: image_base.to_owned(),
            key: key.to_owned(),
            next_request: Instant::now(),
        })
    }

    fn pace(&mut self) {
        thread::sleep(self.next_request.saturating_duration_since(Instant::now()));
        self.next_request = Instant::now() + Duration::from_millis(250);
    }

    fn fetch<T: serde::de::DeserializeOwned>(
        &mut self,
        conn: &Connection,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T> {
        let mut url = Url::parse(&format!("{}{path}", self.api_base))?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query.iter().copied());
        }
        let cached: Option<String> = conn
            .query_row(
                "SELECT body FROM tmdb_response WHERE request = ?1",
                [url.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(body) = cached {
            return Ok(serde_json::from_str(&body)?);
        }
        self.pace();
        let body = self
            .agent
            .get(url.as_str())
            .query("api_key", self.key.as_str())
            .call()?
            .body_mut()
            .read_to_string()?;
        let data = serde_json::from_str(&body)?;
        conn.execute(
            "INSERT OR REPLACE INTO tmdb_response (request,body) VALUES (?1,?2)",
            params![url.as_str(), body],
        )?;
        Ok(data)
    }

    fn poster(&mut self, dir: &Path, remote: &str) -> Result<String> {
        let name = remote
            .strip_prefix('/')
            .filter(|s| valid_poster(s))
            .ok_or("invalid poster name")?;
        let path = dir.join(name);
        if !path.is_file() {
            fs::create_dir_all(dir)?;
            self.pace();
            let bytes = self
                .agent
                .get(format!("{}/{name}", self.image_base))
                .call()?
                .body_mut()
                .read_to_vec()?;
            if bytes.is_empty() {
                return Err("empty poster".into());
            }
            let tmp = path.with_extension("part");
            fs::write(&tmp, bytes)?;
            fs::rename(tmp, path)?;
        }
        Ok(name.to_owned())
    }

    pub fn recognise(
        &mut self,
        conn: &Connection,
        file: &super::VideoFile,
        name: Name,
        region: &str,
        posters: &Path,
    ) -> Result<()> {
        let (search, title, year) = match &name {
            Name::Film { title, year } => ("movie", title, Some(year.to_string())),
            Name::Episode { title, .. } => ("tv", title, None),
        };
        let mut query = vec![("query", title.as_str())];
        if let Some(year) = &year {
            query.push(("year", year));
        }
        let hits: Search = self.fetch(conn, &format!("/search/{search}"), &query)?;
        let expected = title.to_lowercase();
        let matches = |s: &str| s.to_lowercase() == expected;
        let Some(hit) = hits
            .results
            .into_iter()
            .find(|h| matches(&h.title) || h.original_title.as_deref().is_some_and(matches))
        else {
            return Ok(());
        };
        let base = format!("/{search}/{}", hit.id);
        let append = if search == "tv" {
            "content_ratings"
        } else {
            "release_dates"
        };
        let details: Details = self.fetch(conn, &base, &[("append_to_response", append)])?;
        let rating = details.rating(region);
        let (kind, display, item) = match name {
            Name::Episode {
                season, episode, ..
            } => {
                let item: Details = self.fetch(
                    conn,
                    &format!("{base}/season/{season}/episode/{episode}"),
                    &[],
                )?;
                (
                    "episode",
                    format!(
                        "{} S{season:02}E{episode:02} · {}",
                        details.title, item.title
                    ),
                    Some(item),
                )
            }
            Name::Film { .. } => ("movie", details.title.clone(), None),
        };
        let item = item.as_ref().unwrap_or(&details);
        let year = item
            .release_date
            .as_deref()
            .and_then(|d| d.get(..4))
            .and_then(|y| y.parse::<i32>().ok());
        // A failed image request leaves the text available and is retried on rescan.
        let poster = details
            .poster_path
            .as_deref()
            .map(|p| self.poster(posters, p))
            .transpose();
        conn.execute(
            "INSERT OR REPLACE INTO media_metadata
             (file_id, tmdb_id, media_type, title, year, summary, certification_region, certification, poster_name, age_rating)
             SELECT m.id, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9 FROM media_file m JOIN source s ON s.id=m.source_id
             WHERE m.id=?10 AND s.id=?11 AND s.path=?12 AND m.path=?13",
            params![
                item.id, kind, display, year, item.overview,
                rating.map(|r| r.0), rating.map(|r| r.1),
                poster.as_ref().ok().and_then(|p| p.as_ref()),
                rating.and_then(|(country, label)| age_rating(country, label)),
                file.id, file.source_id, file.root, file.relative,
            ],
        )?;
        poster?;
        Ok(())
    }
}

pub(super) fn valid_poster(name: &str) -> bool {
    name.strip_suffix(".jpg").is_some_and(|stem| {
        !stem.is_empty()
            && stem
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

#[cfg(test)]
mod tests;
