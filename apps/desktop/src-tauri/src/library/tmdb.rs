//! TMDB v3 requests run serially on the recognition worker. The response cache
//! key is the request URL before credentials are attached.
use super::filename::Name;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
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
    #[serde(alias = "first_air_date")]
    release_date: Option<String>,
    overview: Option<String>,
}

/// The two TMDB catalogues a video can come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Catalogue {
    Movie,
    Tv,
}

impl Catalogue {
    fn segment(self) -> &'static str {
        match self {
            Self::Movie => "movie",
            Self::Tv => "tv",
        }
    }
}

/// A title an admin can choose for a file.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub tmdb_id: i64,
    pub title: String,
    pub year: Option<i32>,
    pub overview: Option<String>,
}

fn year_of(date: Option<&str>) -> Option<i32> {
    date.and_then(|d| d.get(..4)).and_then(|y| y.parse().ok())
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
    pub(super) fn with_base_urls(
        key: Option<&str>,
        api_base: &str,
        image_base: &str,
    ) -> Option<Self> {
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

    fn find(
        &mut self,
        conn: &Connection,
        catalogue: Catalogue,
        title: &str,
        year: Option<&str>,
    ) -> Result<Vec<Hit>> {
        let mut query = vec![("query", title)];
        if let Some(year) = year {
            query.push(("year", year));
        }
        let hits: Search = self.fetch(conn, &format!("/search/{}", catalogue.segment()), &query)?;
        Ok(hits.results)
    }

    /// Every title TMDB proposes, for an admin to choose from.
    pub fn candidates(
        &mut self,
        conn: &Connection,
        catalogue: Catalogue,
        title: &str,
        year: Option<i32>,
    ) -> Result<Vec<Candidate>> {
        let year = year.map(|y| y.to_string());
        Ok(self
            .find(conn, catalogue, title, year.as_deref())?
            .into_iter()
            .map(|hit| Candidate {
                tmdb_id: hit.id,
                year: year_of(hit.release_date.as_deref()),
                title: hit.title,
                overview: hit.overview,
            })
            .collect())
    }

    /// Recognises a file from its name, keeping only an exact title.
    pub fn recognise(
        &mut self,
        conn: &Connection,
        file: &super::VideoFile,
        name: Name,
        region: &str,
        posters: &Path,
    ) -> Result<()> {
        let (catalogue, title, year, episode) = match &name {
            Name::Film { title, year } => (Catalogue::Movie, title, Some(year.to_string()), None),
            Name::Episode {
                title,
                season,
                episode,
            } => (Catalogue::Tv, title, None, Some((*season, *episode))),
        };
        let expected = title.to_lowercase();
        let matches = |s: &str| s.to_lowercase() == expected;
        let Some(hit) = self
            .find(conn, catalogue, title, year.as_deref())?
            .into_iter()
            .find(|h| matches(&h.title) || h.original_title.as_deref().is_some_and(matches))
        else {
            return Ok(());
        };
        self.apply(conn, file, hit.id, episode, region, posters, false)
    }

    /// Stores the details of one TMDB title for a file: a film, or with
    /// `episode` (season, number) an episode of a series. Unless `chosen` by an
    /// admin, a corrected file is left untouched.
    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &mut self,
        conn: &Connection,
        file: &super::VideoFile,
        tmdb_id: i64,
        episode: Option<(u16, u16)>,
        region: &str,
        posters: &Path,
        chosen: bool,
    ) -> Result<()> {
        let (search, append) = if episode.is_some() {
            ("tv", "content_ratings")
        } else {
            ("movie", "release_dates")
        };
        let base = format!("/{search}/{tmdb_id}");
        let details: Details = self.fetch(conn, &base, &[("append_to_response", append)])?;
        let rating = details.rating(region);
        let (kind, display, item) = match episode {
            Some((season, episode)) => {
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
            None => ("movie", details.title.clone(), None),
        };
        let item = item.as_ref().unwrap_or(&details);
        let year = year_of(item.release_date.as_deref());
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
             WHERE m.id=?10 AND s.id=?11 AND s.path=?12 AND m.path=?13
             AND (?14 OR NOT EXISTS (SELECT 1 FROM media_correction c WHERE c.file_id=m.id))",
            params![
                item.id, kind, display, year, item.overview,
                rating.map(|r| r.0), rating.map(|r| r.1),
                poster.as_ref().ok().and_then(|p| p.as_ref()),
                rating.and_then(|(country, label)| age_rating(country, label)),
                file.id, file.source_id, file.root, file.relative, chosen,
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
