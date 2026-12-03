//! The game's graphics settings (`graphicSettings.lsx`), set before each start.
//!
//! The game runs on the integrated GPU, fullscreen at the screen's resolution, rendered at a fraction of it and
//! upscaled by AMD FSR 2.2, with the costly effects off. The values are the ones the game itself writes when those
//! options are chosen in its menu. When the frame rate stays under 30, the bot moves one step down the [`ladder`]
//! (lower textures, then a lower resolution); the step reached is kept in the bot's state folder.
//!
//! The file is XML: a `ConfigEntry` per setting (`MapKey`, `Type`: 0 integer, 1 string, 2 float, and `Value`). The
//! bot rewrites the entries it sets and keeps the rest, and the file's head and tail, as the game wrote them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::base::home;

/// One setting's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Setting {
    /// a whole number (type 0)
    Int(i64),
    /// a string (type 1)
    Str(String),
    /// a float (type 2)
    Float(f64),
}

impl Setting {
    /// The `Type` the file gives it.
    fn type_code(&self) -> i64 {
        match self {
            Setting::Int(_) => 0,
            Setting::Str(_) => 1,
            Setting::Float(_) => 2,
        }
    }
    /// The `Value` attribute's type and value.
    fn attribute(&self) -> (&'static str, String) {
        match self {
            Setting::Int(n) => ("int32", n.to_string()),
            Setting::Str(s) => ("LSString", s.clone()),
            Setting::Float(f) => ("float", format!("{f:.8}")),
        }
    }
}

/// The settings file.
pub fn path() -> PathBuf {
    home().join(".local/share/Larian Studios/Baldur's Gate 3/graphicSettings.lsx")
}

/// The baseline: FSR 2.2 at Ultra Performance (a third of the resolution), low models, shadows, clouds, fog and
/// distances, medium textures, and no ambient occlusion, depth of field or crowds. 43 frames a second in the
/// Nautiloid on a Radeon 860M at 2560x1600.
pub fn baseline() -> Vec<(&'static str, Setting)> {
    use Setting::*;
    vec![
        ("AnimationLODDetail", Int(2)),
        ("CASEnabled", Int(0)),
        ("CloudsQuality", Int(3)),
        ("CurrentSettings", Str("Custom".into())),
        ("DOF", Int(0)),
        ("DetailDistance", Int(2)),
        ("DynamicCrowds", Int(0)),
        ("FSR2Mode", Int(3)),
        ("FogQuality", Int(3)),
        ("InstanceDistance", Int(2)),
        ("ModelDetail", Int(2)),
        ("ResolutionUpscaleType", Int(2)),
        ("SSAOEnabled", Int(0)),
        ("SSSS", Int(0)),
        ("ShadowQuality", Int(2)),
        ("TerrainTextureDetail", Int(2)),
        ("TextureDetail", Int(2)),
        ("TextureFiltering", Int(3)),
        ("UpscaleSharpness", Float(0.8)),
        ("VSync", Int(0)),
    ]
}

/// The steps below the baseline, for when the frame rate stays under 30.
pub const STEPS: usize = 4;

/// The settings at `step` of the ladder (0 is the baseline; each step adds to the one before).
pub fn ladder(step: usize) -> Vec<(&'static str, Setting)> {
    use Setting::*;
    let mut out = baseline();
    let mut set = |k: &'static str, v: Setting| {
        out.retain(|(n, _)| *n != k);
        out.push((k, v));
    };
    if step >= 1 {
        set("TextureDetail", Int(3));
        set("TerrainTextureDetail", Int(3));
    }
    let resolution = match step {
        0 | 1 => None,
        2 => Some((1920, 1200)),
        3 => Some((1680, 1050)),
        _ => Some((1280, 800)),
    };
    if let Some((w, h)) = resolution {
        set("ScreenWidth", Int(w));
        set("ScreenHeight", Int(h));
    }
    out
}

/// The entries of a settings file, by key.
fn entries(text: &str) -> BTreeMap<String, Setting> {
    let mut out = BTreeMap::new();
    for block in text.split("<node id=\"ConfigEntry\">").skip(1) {
        let block = block.split("</node>").next().unwrap_or("");
        let attr = |id: &str| -> Option<(String, String)> {
            let at = block.find(&format!("id=\"{id}\""))?;
            let rest = &block[at..];
            let ty = rest.split("type=\"").nth(1)?.split('"').next()?.to_string();
            let val = rest.split("value=\"").nth(1)?.split('"').next()?.to_string();
            Some((ty, val))
        };
        let (Some((_, key)), Some((ty, val))) = (attr("MapKey"), attr("Value")) else { continue };
        let setting = match ty.as_str() {
            "float" => Setting::Float(val.parse().unwrap_or(0.0)),
            "LSString" | "FixedString" => Setting::Str(val),
            _ => Setting::Int(val.parse().unwrap_or(0)),
        };
        out.insert(key, setting);
    }
    out
}

/// Escapes a value for an XML attribute.
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The file's text with `wanted` set (other entries kept; the head and tail kept, or a fresh file's).
pub fn rewrite(text: &str, wanted: &[(&str, Setting)]) -> String {
    let mut all = entries(text);
    for (k, v) in wanted {
        all.insert(k.to_string(), v.clone());
    }
    let (head, tail) = match (text.find("<children>"), text.rfind("</children>")) {
        (Some(a), Some(b)) if a < b => (text[..a + "<children>".len()].to_string(), text[b..].to_string()),
        _ => (
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<save>\n    <version major=\"4\" minor=\"8\" revision=\"0\" build=\"700\"/>\n    <region id=\"Config\">\n        <node id=\"root\">\n            <children>".to_string(),
            "</children>\n        </node>\n    </region>\n</save>\n".to_string(),
        ),
    };
    let mut body = String::new();
    for (k, v) in &all {
        let (ty, val) = v.attribute();
        body.push_str(&format!(
            "\n                <node id=\"ConfigEntry\">\n                    <attribute id=\"MapKey\" type=\"FixedString\" value=\"{}\"/>\n                    <attribute id=\"Type\" type=\"int32\" value=\"{}\"/>\n                    <attribute id=\"Value\" type=\"{ty}\" value=\"{}\"/>\n                </node>",
            xml(k),
            v.type_code(),
            xml(&val)
        ));
    }
    format!("{head}{body}\n            {tail}")
}

/// Sets the ladder's `step` in the file at `file` (made if missing); answers whether anything changed.
pub fn apply(file: &Path, step: usize) -> std::io::Result<bool> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let wanted = ladder(step);
    let current = entries(&text);
    if wanted.iter().all(|(k, v)| current.get(*k) == Some(v)) {
        return Ok(false);
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, rewrite(&text, &wanted))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file as the game writes it, with two entries.
    const GAME_FILE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<save>
    <version major="4" minor="8" revision="0" build="700"/>
    <region id="Config">
        <node id="root">
            <attribute id="Version64" type="int64" value="36169534507319298"/>
            <children>
                <node id="ConfigEntry">
                    <attribute id="MapKey" type="FixedString" value="ScreenWidth"/>
                    <attribute id="Type" type="int32" value="0"/>
                    <attribute id="Value" type="int32" value="2560"/>
                </node>
                <node id="ConfigEntry">
                    <attribute id="MapKey" type="FixedString" value="UpscaleSharpness"/>
                    <attribute id="Type" type="int32" value="2"/>
                    <attribute id="Value" type="float" value="0.34999999"/>
                </node>
            </children>
        </node>
    </region>
</save>
"#;

    #[test]
    fn the_game_s_entries_are_read() {
        let e = entries(GAME_FILE);
        assert_eq!(e.get("ScreenWidth"), Some(&Setting::Int(2560)));
        assert_eq!(e.get("UpscaleSharpness"), Some(&Setting::Float(0.34999999)));
    }

    #[test]
    fn rewriting_sets_the_wanted_and_keeps_the_rest() {
        let out = rewrite(GAME_FILE, &ladder(0));
        let e = entries(&out);
        assert_eq!(e.get("ScreenWidth"), Some(&Setting::Int(2560)), "kept");
        assert_eq!(e.get("FSR2Mode"), Some(&Setting::Int(3)));
        assert_eq!(e.get("CurrentSettings"), Some(&Setting::Str("Custom".into())));
        assert!(out.contains("Version64"), "the head is the game's");
        assert!(out.trim_end().ends_with("</save>"));
        assert_eq!(entries(&rewrite(&out, &ladder(0))), e, "stable");
    }

    #[test]
    fn the_ladder_goes_down() {
        assert!(!ladder(0).iter().any(|(k, _)| *k == "ScreenWidth"));
        assert!(ladder(1).contains(&("TextureDetail", Setting::Int(3))));
        assert!(ladder(2).contains(&("ScreenWidth", Setting::Int(1920))));
        assert!(ladder(STEPS).contains(&("ScreenHeight", Setting::Int(800))));
    }

    #[test]
    fn applying_twice_changes_nothing_the_second_time() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("graphicSettings.lsx");
        std::fs::write(&f, GAME_FILE).unwrap();
        assert!(apply(&f, 0).unwrap());
        assert!(!apply(&f, 0).unwrap());
        assert!(apply(&dir.path().join("fresh.lsx"), 1).unwrap(), "a missing file is made");
    }
}
