use regex::Regex;
use std::{path::Path, sync::LazyLock};

static FILM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?)[ ._-]+\(((?:18|19|20)[0-9]{2})\)(?:[ ._-].*)?$").unwrap());
static EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:^|[ ._-]+)(?:s([0-9]{1,2})e([0-9]{1,3})|([0-9]{1,2})x([0-9]{1,3}))(?:$|[ ._-])",
    )
    .unwrap()
});
static SEASON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^season[ ._-]*([0-9]{1,2})$").unwrap());
static EPISODE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^episode[ ._-]*([0-9]{1,3})(?:$|[ ._-])").unwrap());

#[derive(Debug, PartialEq)]
pub enum Name {
    Film {
        title: String,
        year: u16,
    },
    Episode {
        title: String,
        season: u16,
        episode: u16,
    },
}

fn title(raw: &str) -> Option<String> {
    let name = raw
        .trim_matches([' ', '-', '.', '_'])
        .replace(['.', '_'], " ");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty()).then_some(name)
}

pub fn parse(path: &Path) -> Option<Name> {
    let stem = path.file_stem()?.to_str()?;
    let mut parent = path.parent()?;
    let mut episode_name = stem;
    if let Some(folder) = parent.file_name().and_then(|s| s.to_str())
        && EPISODE_NAME.is_match(folder)
    {
        episode_name = folder;
        parent = parent.parent()?;
    }
    let folder = parent.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let season_folder = SEASON.captures(folder);
    let series = || {
        if season_folder.is_some() {
            title(parent.parent()?.file_name()?.to_str()?)
        } else {
            title(folder)
        }
    };
    if let Some(c) = EPISODE.captures(stem) {
        return Some(Name::Episode {
            title: title(&stem[..c.get(0)?.start()]).or_else(series)?,
            season: c.get(1).or_else(|| c.get(3))?.as_str().parse().ok()?,
            episode: c.get(2).or_else(|| c.get(4))?.as_str().parse().ok()?,
        });
    }
    if let (Some(s), Some(e)) = (&season_folder, EPISODE_NAME.captures(episode_name)) {
        return Some(Name::Episode {
            title: series()?,
            season: s[1].parse().ok()?,
            episode: e[1].parse().ok()?,
        });
    }
    let film = FILM.captures(stem)?;
    Some(Name::Film {
        title: title(&film[1])?,
        year: film[2].parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_filename_corpus() {
        for line in include_str!("../../tests/fixtures/filenames.tsv").lines() {
            let fields: Vec<_> = line.split('\t').collect();
            let expected = match fields.as_slice() {
                [_, title, year] => Some(Name::Film {
                    title: title.to_string(),
                    year: year.parse().unwrap(),
                }),
                [_, title, season, episode] => Some(Name::Episode {
                    title: title.to_string(),
                    season: season.parse().unwrap(),
                    episode: episode.parse().unwrap(),
                }),
                [_] => None,
                _ => panic!("bad fixture: {line}"),
            };
            assert_eq!(parse(Path::new(fields[0])), expected, "{line}");
        }
    }
}
