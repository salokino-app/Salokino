//! Series information from TVmaze (#91). Its data is licensed CC BY-SA 4.0 and
//! must be credited with a link: <https://www.tvmaze.com/api#licensing>.
use salokino_guest::{Error, Value, encode, get_json, guest, json};

const CREDIT: &str = "Series information from TVmaze, licensed CC BY-SA 4.0";

/// Summaries are HTML fragments.
fn plain(value: &Value, limit: usize) -> String {
    let mut text = String::new();
    let mut tag = false;
    for c in value.as_str().unwrap_or_default().chars() {
        match c {
            '<' => tag = true,
            '>' if tag => {
                tag = false;
                text.push(' ');
            }
            _ if !tag => text.push(c),
            _ => {}
        }
    }
    let text = text
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(limit)
        .collect()
}

/// Titles compared without case, spacing or punctuation.
fn key(title: &str) -> String {
    title
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn text(value: &Value, limit: usize) -> Option<String> {
    let text: String = value.as_str()?.trim().chars().take(limit).collect();
    (!text.is_empty()).then_some(text)
}

fn year(show: &Value) -> Option<u64> {
    show["premiered"].as_str()?.get(..4)?.parse().ok()
}

/// Sets `object[name]` when there is something to say: the API has no nulls.
fn set(object: &mut Value, name: &str, value: Option<impl Into<Value>>) {
    if let Some(value) = value {
        object[name] = value.into();
    }
}

fn episode(source: &Value) -> Option<Value> {
    // Specials have no number.
    let mut episode = json!({
        "season": source["season"].as_u64()?,
        "episode": source["number"].as_u64()?,
        "title": text(&source["name"], 300)?,
    });
    let summary = plain(&source["summary"], 4000);
    set(
        &mut episode,
        "summary",
        (!summary.is_empty()).then_some(summary),
    );
    let date = source["airdate"].as_str().filter(|d| {
        d.len() == 10
            && d.bytes().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
    });
    set(&mut episode, "air_date", date);
    Some(episode)
}

fn member(source: &Value) -> Option<Value> {
    let mut member = json!({"name": text(&source["person"]["name"], 200)?});
    set(
        &mut member,
        "character",
        text(&source["character"]["name"], 200),
    );
    Some(member)
}

fn series(title: &str, wanted_year: Option<u64>) -> Result<Value, Error> {
    let url = format!(
        "https://api.tvmaze.com/singlesearch/shows?q={}&embed[]=cast&embed[]=episodes",
        encode(title)
    );
    let show = match get_json(&url) {
        Ok(show) => show,
        Err(error) if error.code == "not-found" => return Ok(Value::Null),
        Err(error) => return Err(error),
    };
    // The search is fuzzy: a near miss must not describe another series.
    let name = show["name"].as_str().unwrap_or_default();
    let other_year = wanted_year
        .zip(year(&show))
        .is_some_and(|(wanted, found)| wanted != found);
    if key(name) != key(title) || other_year {
        return Ok(Value::Null);
    }
    let (Some(id), Some(page)) = (
        show["id"].as_u64(),
        show["url"].as_str().filter(|u| u.starts_with("https://")),
    ) else {
        return Err(Error::new("unavailable", "unexpected answer"));
    };
    let list = |name: &str| {
        show["_embedded"][name]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let cast: Vec<Value> = list("cast").iter().filter_map(member).take(200).collect();
    let episodes: Vec<Value> = list("episodes")
        .iter()
        .filter_map(episode)
        .take(10_000)
        .collect();
    let mut series = json!({
        "provider_id": id.to_string(),
        "title": text(&show["name"], 300),
        "cast": cast,
        "episodes": episodes,
        "attribution": {"text": CREDIT, "url": page},
    });
    set(
        &mut series,
        "year",
        year(&show).filter(|y| (1800..=3000).contains(y)),
    );
    let summary = plain(&show["summary"], 8000);
    set(
        &mut series,
        "summary",
        (!summary.is_empty()).then_some(summary),
    );
    set(
        &mut series,
        "artwork_url",
        show["image"]["medium"]
            .as_str()
            .filter(|u| u.starts_with("https://")),
    );
    Ok(series)
}

fn handle(op: &str, params: &Value) -> Result<Value, Error> {
    match op {
        "metadata.series" => series(
            params["title"].as_str().unwrap_or_default(),
            params["year"].as_u64(),
        ),
        _ => Err(Error::unsupported()),
    }
}

guest!(handle);
