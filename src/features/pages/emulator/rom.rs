//! The bundled ROM library.
//!
//! `roms/<system>/<name>/` holds the ROM (`<name>.ch8`), its details
//! (`<name>.yaml`) and a picture (`<name>.png`). The whole folder is embedded
//! in the binary and read once at startup.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use gpui_kit::{Image, ImageFormat};
use serde::Deserialize;

const LOG: &str = "gpui_starter::emulator::rom";
const SYSTEM: &str = "chip8";

#[derive(rust_embed::RustEmbed)]
#[folder = "roms"]
struct RomFiles;

/// Contents of `<name>.yaml`.
#[derive(Debug, Deserialize)]
struct RomDetails {
    name: String,
    description: String,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    year: Option<u16>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    controls: Vec<ControlDetails>,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ControlDetails {
    /// Hex keypad key, `0` to `F`.
    pad: String,
    /// Keyboard key that presses it, as GPUI names keys (`w`, `up`, `space`).
    key: String,
    #[serde(default)]
    action: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Control {
    /// Hex keypad key this binding presses, `0` to `F`.
    pub pad: usize,
    pub key: String,
    pub action: Option<String>,
}

pub struct Rom {
    pub name: String,
    pub description: String,
    pub author: Option<String>,
    pub year: Option<u16>,
    pub url: Option<String>,
    pub notes: Option<String>,
    pub controls: Vec<Control>,
    pub bytes: Vec<u8>,
    /// Picture of the ROM running, ready to draw.
    pub picture: Option<Arc<Image>>,
    keymap: HashMap<String, usize>,
}

impl Rom {
    /// The keypad key this ROM binds to a keyboard key, if it binds it.
    pub fn pad_for(&self, key: &str) -> Option<usize> {
        self.keymap.get(key).copied()
    }

    /// `"Author, 1979 · https://..."`, for display.
    pub fn credits(&self) -> Option<String> {
        let by = match (&self.author, self.year) {
            (Some(author), Some(year)) => Some(format!("{author}, {year}")),
            (Some(author), None) => Some(author.clone()),
            (None, Some(year)) => Some(year.to_string()),
            (None, None) => None,
        };
        let parts: Vec<String> = by.into_iter().chain(self.url.clone()).collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

/// The bundled ROMs, loaded on first use and shared by the home gallery and
/// the emulator page; a ROM's index here is its identity.
pub fn library() -> &'static [Rom] {
    static LIBRARY: OnceLock<Vec<Rom>> = OnceLock::new();
    LIBRARY.get_or_init(load_all)
}

/// Every ROM in `roms/<system>/`, sorted by name. A folder with a missing or
/// broken file is skipped with a warning instead of stopping the app.
pub fn load_all() -> Vec<Rom> {
    let mut roms: Vec<Rom> = RomFiles::iter()
        .filter_map(|path| {
            let rest = path.strip_prefix(&format!("{SYSTEM}/"))?;
            let (dir, file) = rest.split_once('/')?;
            (file == format!("{dir}.yaml")).then(|| dir.to_string())
        })
        .filter_map(|dir| match load(&dir) {
            Ok(rom) => Some(rom),
            Err(reason) => {
                tracing::warn!(target: LOG, rom = %dir, %reason, "skipping ROM");
                None
            }
        })
        .collect();
    roms.sort_by_key(|rom| rom.name.to_lowercase());
    roms
}

fn load(dir: &str) -> Result<Rom, String> {
    let file = |extension: &str| RomFiles::get(&format!("{SYSTEM}/{dir}/{dir}.{extension}"));
    let yaml = file("yaml").ok_or("no details file")?;
    let yaml = std::str::from_utf8(&yaml.data).map_err(|e| e.to_string())?;
    let details: RomDetails = serde_saphyr::from_str(yaml).map_err(|e| e.to_string())?;
    let bytes = file("ch8").ok_or("no ROM file")?.data.into_owned();

    let mut controls = Vec::new();
    let mut keymap = HashMap::new();
    for control in details.controls {
        let pad = usize::from_str_radix(&control.pad, 16)
            .ok()
            .filter(|pad| *pad < 16)
            .ok_or_else(|| format!("bad keypad key {:?}", control.pad))?;
        keymap.insert(control.key.clone(), pad);
        controls.push(Control {
            pad,
            key: control.key,
            action: control.action,
        });
    }

    Ok(Rom {
        name: details.name,
        description: details.description,
        author: details.author,
        year: details.year,
        url: details.url,
        notes: details.notes,
        controls,
        bytes,
        picture: file("png")
            .map(|f| Arc::new(Image::from_bytes(ImageFormat::Png, f.data.into_owned()))),
        keymap,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_rom_loads() {
        let roms = load_all();
        assert_eq!(roms.len(), 9);
        assert!(roms.iter().all(|rom| !rom.bytes.is_empty()));
        assert!(roms.iter().all(|rom| rom.picture.is_some()));
    }
}
