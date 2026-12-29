//! Appearance of the subtitles, applied to the running libmpv instance. The
//! size, colour and background are saved per profile; the timing offset only
//! lasts until another file is opened.

use libmpv2::Mpv;
use serde::{Deserialize, Serialize};

/// Largest timing offset accepted, in either direction.
pub const MAX_DELAY_MS: i64 = 60_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
    ExtraLarge,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Colour {
    #[default]
    White,
    Yellow,
    Cyan,
    Green,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Background {
    /// mpv's outline only.
    #[default]
    None,
    Shaded,
    Black,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleStyle {
    pub size: Size,
    pub color: Colour,
    pub background: Background,
}

impl SubtitleStyle {
    /// The mpv properties of this style. Colours are `#AARRGGBB`.
    fn properties(self) -> [(&'static str, &'static str); 4] {
        let scale = match self.size {
            Size::Small => "0.75",
            Size::Medium => "1.0",
            Size::Large => "1.5",
            Size::ExtraLarge => "2.0",
        };
        let color = match self.color {
            Colour::White => "#FFFFFFFF",
            Colour::Yellow => "#FFFFFF00",
            Colour::Cyan => "#FF00FFFF",
            Colour::Green => "#FF00FF00",
        };
        let (back, shadow) = match self.background {
            Background::None => ("#00000000", "0"),
            Background::Shaded => ("#99000000", "4"),
            Background::Black => ("#FF000000", "4"),
        };
        [
            ("sub-scale", scale),
            ("sub-color", color),
            ("sub-back-color", back),
            // The padding of the background box.
            ("sub-shadow-offset", shadow),
        ]
    }

    /// Applies the style; mpv redraws the current subtitle at once.
    pub fn apply(self, mpv: &Mpv) -> Result<(), String> {
        for (name, value) in self.properties() {
            mpv.set_property(name, value)
                .map_err(|e| format!("{name}: {e}"))?;
        }
        // mpv 0.38 and later draw the box only with this option; earlier
        // versions do not have it and draw it from the colour alone.
        let border = match self.background {
            Background::None => "outline-and-shadow",
            _ => "background-box",
        };
        let _ = mpv.set_property("sub-border-style", border);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::Path,
        thread,
        time::{Duration, Instant},
    };

    #[test]
    fn serializes_the_names_used_by_the_interface() {
        let style = SubtitleStyle {
            size: Size::ExtraLarge,
            color: Colour::Yellow,
            background: Background::Shaded,
        };
        let json = serde_json::to_string(&style).unwrap();
        assert_eq!(
            json,
            r#"{"size":"extra-large","color":"yellow","background":"shaded"}"#
        );
        assert_eq!(serde_json::from_str::<SubtitleStyle>(&json).unwrap(), style);
    }

    /// A headless libmpv: no window, no sound, screenshots rendered in software.
    fn headless() -> Mpv {
        // SAFETY: as in `attach`; libmpv only needs the C number format.
        #[cfg(unix)]
        unsafe {
            libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
        }
        Mpv::with_initializer(|init| {
            init.set_option("vo", "null")?;
            init.set_option("ao", "null")?;
            init.set_option("pause", "yes")?;
            init.set_option("keep-open", "yes")?;
            init.set_option("sub-auto", "no")?;
            init.set_option("hwdec", "no")?;
            Ok(())
        })
        .unwrap()
    }

    fn wait_until(what: &str, ready: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !ready() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Pixels of the current frame with its subtitles, as RGB.
    fn pixels(mpv: &Mpv, directory: &Path) -> Vec<[u8; 3]> {
        let file = directory.join("frame.png");
        mpv.command("screenshot-to-file", &[file.to_str().unwrap(), "subtitles"])
            .unwrap();
        let mut decoder =
            png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&file).unwrap()));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buffer).unwrap();
        let channels = info.color_type.samples();
        buffer[..info.buffer_size()]
            .chunks(channels)
            .map(|p| [p[0], p[1], p[2]])
            .collect()
    }

    fn count(pixels: &[[u8; 3]], colour: impl Fn([u8; 3]) -> bool) -> usize {
        pixels.iter().filter(|p| colour(**p)).count()
    }

    fn yellow([r, g, b]: [u8; 3]) -> bool {
        r > 200 && g > 200 && b < 80
    }

    fn black([r, g, b]: [u8; 3]) -> bool {
        r < 20 && g < 20 && b < 20
    }

    /// Real rendering of one subtitle track through libmpv, with the style and
    /// the offset changed while the file stays loaded.
    fn renders_and_restyles(mpv: &Mpv, directory: &Path) {
        let mut style = SubtitleStyle {
            color: Colour::Yellow,
            ..SubtitleStyle::default()
        };
        style.apply(mpv).unwrap();
        let small = count(&pixels(mpv, directory), yellow);
        assert!(small > 50, "no yellow subtitle: {small} pixels");

        style.size = Size::ExtraLarge;
        style.apply(mpv).unwrap();
        let large = count(&pixels(mpv, directory), yellow);
        assert!(large > small * 2, "size not applied: {small} then {large}");

        let outlined = count(&pixels(mpv, directory), black);
        style.background = Background::Black;
        style.apply(mpv).unwrap();
        let boxed = count(&pixels(mpv, directory), black);
        assert!(
            boxed > outlined + 500,
            "no background: {outlined} then {boxed}"
        );

        // The only cue ends after three seconds: five seconds late, none yet.
        mpv.set_property("sub-delay", 5.0).unwrap();
        assert_eq!(count(&pixels(mpv, directory), yellow), 0);
        mpv.set_property("sub-delay", 0.0).unwrap();
        assert!(count(&pixels(mpv, directory), yellow) > 0);
    }

    fn open(mpv: &Mpv, path: &str) {
        mpv.command("loadfile", &[path, "replace"]).unwrap();
        wait_until("the file", || {
            mpv.get_property::<String>("video-out-params/pixelformat")
                .is_ok()
        });
    }

    #[test]
    fn restyles_sidecar_and_embedded_subtitles_without_reloading() {
        let directory = tempfile::tempdir().unwrap();

        // A generated blue picture with a SubRip file next to it.
        let sidecar = directory.path().join("cue.srt");
        std::fs::write(&sidecar, "1\n00:00:00,000 --> 00:00:03,000\nSALOKINO\n").unwrap();
        let mpv = headless();
        open(&mpv, "av://lavfi:color=c=blue:s=640x360:d=10");
        mpv.command("sub-add", &[sidecar.to_str().unwrap(), "select"])
            .unwrap();
        renders_and_restyles(&mpv, directory.path());

        // The same cue inside a Matroska file (tests/fixtures/README.md).
        let embedded = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/subtitled.mkv");
        let mpv = headless();
        mpv.set_property("sid", "1").unwrap();
        open(&mpv, embedded);
        renders_and_restyles(&mpv, directory.path());
    }
}
