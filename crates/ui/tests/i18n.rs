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
fn both_languages_translate_the_same_keys_with_the_same_placeholders() {
    let english = translations(include_str!("../locales/en.yml"));
    let chinese = translations(include_str!("../locales/zh-CN.yml"));
    assert!(!english.is_empty());
    assert_eq!(english, chinese);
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
