fn main() {
    // rust-i18n embeds these files during macro expansion.
    println!("cargo:rerun-if-changed=locales");
}
