#[test]
fn status_strings_are_text() {
    for (key, want) in [("status_on", "On"), ("status_off", "Off"), ("status_no", "No")] {
        assert_eq!(chip8::i18n::localize(key), want);
    }
}
