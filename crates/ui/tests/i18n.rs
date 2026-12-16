mod support;

use support::lock_language;

#[test]
fn text_follows_the_interface_language() {
    let _language = lock_language();
    onerust_ui::set_locale("zh-CN");
    assert_eq!(onerust_ui::text("sidebar.all_ready"), "没有待办");
    onerust_ui::set_locale("en");
    assert_eq!(onerust_ui::text("sidebar.all_ready"), "Nothing waiting");
}

#[test]
fn an_unknown_language_falls_back_to_english() {
    let _language = lock_language();
    onerust_ui::set_locale("fr");
    assert_eq!(onerust_ui::text("nav.dashboard"), "Dashboard");
}

#[test]
fn all_languages_translate_the_same_keys_with_the_same_placeholders() {
    let english = translations(include_str!("../locales/en.yml"));
    let chinese = translations(include_str!("../locales/zh-CN.yml"));
    assert!(!english.is_empty());
    assert_eq!(english, chinese);
    for source in [
        include_str!("../locales/zh-TW.yml"),
        include_str!("../locales/ja.yml"),
        include_str!("../locales/ko.yml"),
        include_str!("../locales/es.yml"),
    ] {
        assert_eq!(english, translations(source));
    }
}

/// The keys of a locale file, each mapped to the placeholders its text fills.
fn translations(source: &str) -> Vec<(String, Vec<String>)> {
    let mut keys: Vec<_> = source
        .lines()
        .filter(|line| !line.starts_with('_') && !line.trim().is_empty())
        .map(|line| {
            let (key, text) = line.split_once(':').expect("a line is `key: text`");
            let mut placeholders: Vec<String> = text
                .split("%{")
                .skip(1)
                .map(|rest| rest.split('}').next().unwrap_or("").to_string())
                .collect();
            placeholders.sort();
            (key.trim().to_string(), placeholders)
        })
        .collect();
    keys.sort();
    keys
}

#[test]
fn every_key_the_code_uses_is_translated() {
    let translated: Vec<String> = translations(include_str!("../locales/en.yml"))
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    let mut used = Vec::new();
    collect_keys(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut used,
    );
    assert!(!used.is_empty());
    for key in used {
        assert!(translated.contains(&key), "`{key}` has no translation");
    }
}

/// Every key passed to `t!` in the Rust files under `dir`.
fn collect_keys(dir: &std::path::Path, keys: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("the source directory can be read") {
        let path = entry.expect("a readable entry").path();
        if path.is_dir() {
            collect_keys(&path, keys);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let source = std::fs::read_to_string(&path).expect("a Rust file can be read");
            keys.extend(
                source
                    .match_indices("tr(\"")
                    // The suffix of push_str and other identifiers is not a translation call.
                    .filter(|(at, _)| {
                        !source[..*at].ends_with(|c: char| c.is_alphanumeric() || c == '_')
                    })
                    .filter_map(|(at, prefix)| {
                        source[at + prefix.len()..]
                            .split_once('"')
                            .map(|(key, _)| key.to_string())
                    }),
            );
            keys.extend(
                source
                    .match_indices("t!(")
                    // `format!(` ends with the same letters; a key follows the macro alone.
                    .filter(|(at, _)| {
                        !source[..*at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                    })
                    .filter_map(|(at, _)| {
                        // The key may sit on the next line, after any whitespace.
                        let rest = source[at + 3..].trim_start();
                        rest.strip_prefix('"')?
                            .split('"')
                            .next()
                            .map(|key| key.to_string())
                    }),
            );
        }
    }
}
