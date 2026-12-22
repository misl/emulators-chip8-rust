fn main() {
    // rust_i18n::i18n! embeds locales/ at compile time; rebuild when it changes.
    println!("cargo:rerun-if-changed=locales");
}
