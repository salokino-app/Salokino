//! Data-only theme definitions (ADR-011, docs/architecture/themes.md).
//! Rust validates a theme before any value of it reaches the interface.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../../themes/theme.schema.json");
/// A theme is a few hundred bytes of data; anything far larger is not one.
const MAX_BYTES: usize = 16 * 1024;

/// The designs shipped with the application; the first is the installation
/// default until an administrator chooses another.
pub const BUNDLED: [&str; 2] = [
    include_str!("../../../../themes/dark.json"),
    include_str!("../../../../themes/light.json"),
];

static VALIDATOR: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
    let schema = serde_json::from_str(SCHEMA).expect("the bundled theme schema is JSON");
    jsonschema::validator_for(&schema).expect("the bundled theme schema is valid")
});

/// Foreground, background and minimum WCAG contrast ratio.
const CONTRAST: &[(&str, &str, f64)] = &[
    ("text", "background", 4.5),
    ("text", "surface", 4.5),
    ("text", "surfaceFocus", 4.5),
    ("textSecondary", "background", 4.5),
    ("textSecondary", "surface", 4.5),
    ("accent", "background", 4.5),
    ("onAccent", "accent", 4.5),
    ("error", "background", 4.5),
    ("error", "surface", 4.5),
    ("focus", "background", 3.0),
    ("focus", "surface", 3.0),
    ("line", "background", 3.0),
    ("line", "surface", 3.0),
];

/// A validated theme. The fields the application reads are typed; the rest is
/// passed to the interface as it was validated.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub color_scheme: String,
    pub colors: Value,
    pub typography: Value,
    pub layout: Value,
    pub focus: Value,
    pub motion: Value,
}

/// Parses and validates a theme. The error says what is wrong with it.
pub fn parse(json: &str) -> Result<Theme, String> {
    if json.len() > MAX_BYTES {
        return Err(format!("the theme is larger than {MAX_BYTES} bytes"));
    }
    let value: Value = serde_json::from_str(json).map_err(|e| format!("not JSON: {e}"))?;
    VALIDATOR
        .validate(&value)
        .map_err(|e| format!("{} at \"{}\"", e, e.instance_path()))?;
    for &(foreground, background, minimum) in CONTRAST {
        let ratio = contrast(
            value["colors"][foreground].as_str().unwrap_or_default(),
            value["colors"][background].as_str().unwrap_or_default(),
        );
        if ratio < minimum {
            return Err(format!(
                "contrast of {foreground} on {background} is {ratio:.1}:1, under {minimum}:1"
            ));
        }
    }
    serde_json::from_value(value).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
pub struct ThemeChoice {
    pub id: String,
    pub name: String,
}

/// What the interface applies, and why it differs from what was asked.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    /// `None` only if no definition is valid: the interface keeps its built-in style.
    pub theme: Option<Theme>,
    pub themes: Vec<ThemeChoice>,
    pub default_id: Option<String>,
    pub warning: Option<String>,
}

/// Picks the profile's theme, else the installation default, else the first
/// valid definition, and explains every fallback.
pub fn select(sources: &[&str], preference: Option<&str>, default: Option<&str>) -> Selection {
    let mut warnings = Vec::new();
    let mut valid = Vec::new();
    for source in sources {
        match parse(source) {
            Ok(theme) => valid.push(theme),
            Err(reason) => warnings.push(format!("A theme could not be loaded: {reason}.")),
        }
    }
    let find = |id: &str| valid.iter().find(|theme| theme.id == id);
    let default_theme = default.and_then(find).or(valid.first()).cloned();
    let wanted = preference.or(default);
    let theme = match wanted.and_then(find) {
        Some(theme) => Some(theme.clone()),
        None => {
            if let (Some(id), Some(used)) = (wanted, &default_theme) {
                warnings.push(format!(
                    "The theme \"{id}\" is not available. Using {}.",
                    used.name
                ));
            }
            default_theme.clone()
        }
    };
    Selection {
        theme,
        themes: valid
            .iter()
            .map(|t| ThemeChoice {
                id: t.id.clone(),
                name: t.name.clone(),
            })
            .collect(),
        default_id: default_theme.map(|t| t.id),
        warning: (!warnings.is_empty()).then(|| warnings.join(" ")),
    }
}

/// WCAG 2.x contrast ratio of two `#RRGGBB` colours.
fn contrast(a: &str, b: &str) -> f64 {
    let luminance = |hex: &str| {
        let channel = |at: usize| {
            let byte = hex
                .get(at..at + 2)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .unwrap_or_default();
            let c = f64::from(byte) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn examples(kind: &str) -> Vec<(String, String)> {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../themes/examples")
            .join(kind);
        fs::read_dir(directory)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                (
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    fs::read_to_string(&path).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn accepts_the_two_bundled_designs_with_different_layouts() {
        let [dark, light] = BUNDLED.map(|json| parse(json).unwrap());
        assert_eq!((dark.id.as_str(), light.id.as_str()), ("dark", "light"));
        assert_ne!(dark.layout["home"], light.layout["home"]);
        assert_ne!(
            dark.typography["fontFamily"],
            light.typography["fontFamily"]
        );
    }

    #[test]
    fn accepts_the_valid_examples() {
        for (name, json) in examples("valid") {
            assert!(parse(&json).is_ok(), "{name}: {:?}", parse(&json));
        }
    }

    #[test]
    fn rejects_every_invalid_example() {
        let examples = examples("invalid");
        assert!(examples.len() > 8);
        for (name, json) in examples {
            assert!(parse(&json).is_err(), "{name} was accepted");
        }
    }

    #[test]
    fn selects_the_preference_then_the_default() {
        let chosen = select(&BUNDLED, Some("light"), None);
        assert_eq!(chosen.theme.unwrap().id, "light");
        assert_eq!(chosen.default_id.as_deref(), Some("dark"));
        assert!(chosen.warning.is_none());
        let inherited = select(&BUNDLED, None, Some("light"));
        assert_eq!(inherited.theme.unwrap().id, "light");
    }

    #[test]
    fn falls_back_safely_and_says_why() {
        let missing = select(&BUNDLED, Some("gone"), None);
        assert_eq!(missing.theme.unwrap().id, "dark");
        assert!(
            missing
                .warning
                .unwrap()
                .contains("\"gone\" is not available")
        );

        let broken = select(&["{}", BUNDLED[1]], Some("dark"), None);
        assert_eq!(broken.theme.unwrap().id, "light");
        assert!(broken.warning.unwrap().contains("could not be loaded"));

        let nothing = select(&["{}"], None, None);
        assert!(nothing.theme.is_none() && nothing.warning.is_some());
    }

    #[test]
    fn explains_what_is_wrong() {
        let low = BUNDLED[0].replace("\"text\": \"#F2F2F2\"", "\"text\": \"#3A3F47\"");
        assert!(parse(&low).unwrap_err().contains("contrast of text"));
        let extra = BUNDLED[0].replacen('{', "{\"script\": \"x\",", 1);
        assert!(parse(&extra).unwrap_err().contains("script"));
        assert!(
            parse(&" ".repeat(MAX_BYTES + 1))
                .unwrap_err()
                .contains("larger")
        );
    }
}
