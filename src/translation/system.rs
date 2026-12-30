//! The languages that the system or the browser prefers.

use super::Language;

/// The OS's preferred languages, most preferred first.
pub fn os_languages() -> Vec<Language> {
    #[cfg(windows)]
    {
        sys_locale::get_locales()
            .filter_map(|tag| Language::parse(&tag).ok())
            .collect()
    }
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .into_iter()
            .flat_map(|window| window.navigator().languages())
            .filter_map(|tag| Language::parse(&tag.as_string()?).ok())
            .collect()
    }
    #[cfg(not(any(windows, target_arch = "wasm32")))]
    {
        linux_languages(|key| std::env::var(key).ok())
    }
}

/// Reads the preferred languages from the variables `LANGUAGE`, `LC_ALL`,
/// `LC_MESSAGES` and `LANG`, in this order. `env` looks a variable up.
pub fn linux_languages(env: impl Fn(&str) -> Option<String>) -> Vec<Language> {
    let list = env("LANGUAGE").unwrap_or_default();
    let locales = ["LC_ALL", "LC_MESSAGES", "LANG"].map(env);
    list.split(':')
        .chain(locales.iter().flatten().map(String::as_str))
        .filter_map(|locale| {
            let tag = locale.split(['.', '@']).next()?;
            match tag {
                "" | "C" | "POSIX" => None,
                _ => Language::parse(&tag.replace('_', "-")).ok(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang(tag: &str) -> Language {
        tag.parse().unwrap()
    }

    #[test]
    fn linux_preferences_in_priority_order() {
        let preferred = linux_languages(|key| {
            Some(
                match key {
                    "LANGUAGE" => "ru:en",
                    "LC_ALL" => "fr_FR.UTF-8@euro",
                    "LC_MESSAGES" => "de_DE@euro",
                    "LANG" => "zh_CN.UTF-8",
                    _ => return None,
                }
                .into(),
            )
        });
        assert_eq!(preferred, ["ru", "en", "fr-FR", "de-DE", "zh-CN"].map(lang));
        assert_eq!(
            linux_languages(|key| match key {
                "LANGUAGE" => Some("C::!bad:POSIX:es".into()),
                "LC_ALL" => Some("C.UTF-8".into()),
                "LANG" => Some("ja_JP".into()),
                _ => None,
            }),
            [lang("es"), lang("ja-JP")]
        );
        assert!(linux_languages(|_| None).is_empty());
    }

    #[test]
    fn os_languages_smoke() {
        let preferred = os_languages();
        #[cfg(windows)]
        assert!(!preferred.is_empty());
        #[cfg(not(windows))]
        assert_eq!(preferred, linux_languages(|key| std::env::var(key).ok()));
        for id in preferred {
            assert_eq!(lang(id.as_str()), id);
        }
    }
}
