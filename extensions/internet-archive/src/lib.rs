//! Films of the Internet Archive (#90). Only the items below are offered: their
//! licence evidence is recorded in the demo library manifest
//! (`scripts/demo-library/manifest.json`, PD-006). Do not add an item without
//! such evidence.
use salokino_guest::{Error, Value, encode, get_json, guest, json};

struct Film {
    /// The identifier of the item on archive.org.
    item: &'static str,
    file: &'static str,
    title: &'static str,
    /// Absent when the manifest records none.
    year: Option<u16>,
    licence: &'static str,
    attribution: &'static str,
    evidence: &'static str,
}

const FILMS: [Film; 2] = [
    Film {
        item: "Tears-of-Steel",
        file: "tears_of_steel_1080p.webm",
        title: "Tears of Steel",
        year: Some(2012),
        licence: "CC BY 3.0",
        attribution: "Tears of Steel — (CC) Blender Foundation | mango.blender.org",
        evidence: "https://mango.blender.org/about/",
    },
    Film {
        item: "Caminandes1LlamaDrama",
        file: "01_llama_drama_1080p.mp4",
        title: "Caminandes: Llama Drama",
        year: None,
        licence: "CC BY 3.0",
        attribution: "Caminandes: Llama Drama by Pablo Vázquez, Beorn Leonard and \
                      Francesco Siddi. Music and sound by Jan Morgenstern.",
        evidence: "https://commons.wikimedia.org/wiki/File:Caminandes-_Llama_Drama_-_Short_Movie.ogv",
    },
];

/// The item's metadata, provided it still offers the listed file.
fn metadata(film: &Film) -> Result<Value, Error> {
    let mut answer = get_json(&format!("https://archive.org/metadata/{}", film.item))?;
    // An unknown or withdrawn item answers with an empty object.
    let listed = answer["files"]
        .as_array()
        .is_some_and(|files| files.iter().any(|f| f["name"] == film.file));
    if !listed {
        return Err(Error::new(
            "unavailable",
            format!("{} no longer offers {}", film.item, film.file),
        ));
    }
    Ok(answer["metadata"].take())
}

/// The provider's description, without markup.
fn plain(value: &Value) -> String {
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
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(2000)
        .collect()
}

fn list(query: &str) -> Result<Value, Error> {
    let query = query.to_lowercase();
    let mut items = Vec::new();
    let mut failure = None;
    for film in FILMS
        .iter()
        .filter(|f| f.title.to_lowercase().contains(&query))
    {
        match metadata(film) {
            Ok(metadata) => {
                let description = format!(
                    "Licence: {}. {}. {}",
                    film.licence,
                    film.attribution.trim_end_matches('.'),
                    plain(&metadata["description"])
                );
                let mut item = json!({
                    "id": film.item,
                    "title": film.title,
                    "description": description.trim_end(),
                    "artwork_url":
                        format!("https://archive.org/services/img/{}", encode(film.item)),
                });
                if let Some(year) = film.year {
                    item["year"] = year.into();
                }
                items.push(item);
            }
            Err(error) => failure = Some(error),
        }
    }
    match failure {
        Some(error) if items.is_empty() => Err(error),
        _ => Ok(json!({"items": items})),
    }
}

fn resolve(id: &str) -> Result<Value, Error> {
    let film = FILMS
        .iter()
        .find(|f| f.item == id)
        .ok_or_else(|| Error::new("not-found", "not one of the listed films"))?;
    metadata(film)?;
    Ok(json!({
        "title": film.title,
        "url": format!(
            "https://archive.org/download/{}/{}",
            encode(film.item),
            encode(film.file)
        ),
        "attribution": {
            "text": format!("{} ({}), from the Internet Archive", film.attribution, film.licence),
            "url": film.evidence,
        },
    }))
}

fn handle(op: &str, params: &Value) -> Result<Value, Error> {
    match op {
        "source.list" => list(params["query"].as_str().unwrap_or_default()),
        "source.resolve" => resolve(params["id"].as_str().unwrap_or_default()),
        _ => Err(Error::unsupported()),
    }
}

guest!(handle);
