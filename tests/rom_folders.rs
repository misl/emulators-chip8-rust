//! Every `roms/chip8/<name>/` folder holds `<name>.ch8`, `<name>.yaml` and
//! `<name>.png`, and the details file has the fields the app reads.

use std::fs;
use std::path::Path;

#[test]
fn every_rom_folder_is_complete() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("roms/chip8");
    let mut count = 0;
    for dir in fs::read_dir(&root).unwrap().flatten().filter(|e| e.path().is_dir()) {
        let name = dir.file_name().to_string_lossy().to_string();
        let file = |ext: &str| dir.path().join(format!("{name}.{ext}"));
        assert!(!fs::read(file("ch8")).unwrap().is_empty(), "{name}: empty ROM");
        assert!(file("png").is_file(), "{name}: no picture");

        let yaml = fs::read_to_string(file("yaml")).unwrap_or_else(|_| panic!("{name}: no yaml"));
        let details: serde_json::Value =
            serde_saphyr::from_str(&yaml).unwrap_or_else(|e| panic!("{name}: bad yaml: {e}"));
        for field in ["name", "description"] {
            assert!(details[field].is_string(), "{name}: missing {field}");
        }
        for control in details["controls"].as_array().expect("controls list") {
            let pad = control["pad"].as_str().expect("pad is text");
            assert!(u8::from_str_radix(pad, 16).is_ok_and(|p| p < 16), "{name}: bad pad {pad}");
            assert!(control["key"].is_string(), "{name}: control without key");
        }
        count += 1;
    }
    assert_eq!(count, 11);
}
