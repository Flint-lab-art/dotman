#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    Chinese,
}

pub fn language() -> Language {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|value| value.to_string_lossy().into_owned())
        .find(|value| !value.is_empty())
        .map(|locale| parse_locale(&locale))
        .unwrap_or(Language::English)
}

fn parse_locale(locale: &str) -> Language {
    if locale.to_ascii_lowercase().starts_with("zh") {
        Language::Chinese
    } else {
        Language::English
    }
}

pub fn is_chinese() -> bool {
    language() == Language::Chinese
}

pub fn tr<'a>(english: &'a str, chinese: &'a str) -> &'a str {
    if is_chinese() { chinese } else { english }
}

pub fn error_message(error: &crate::core::error::DotError) -> String {
    use crate::core::error::DotError;

    match error {
        DotError::Message(message) => message.clone(),
        DotError::EntryNotFound(name) => format!("{}: {name}", tr("entry not found", "未找到条目")),
        DotError::InvalidPath(path) => {
            format!("{}: {}", tr("invalid path", "路径无效"), path.display())
        }
        DotError::Io(error) => format!("{}: {error}", tr("I/O error", "文件操作失败")),
        DotError::TomlDecode(error) => {
            format!(
                "{}: {error}",
                tr("invalid TOML configuration", "TOML 配置无效")
            )
        }
        DotError::TomlEncode(error) => {
            format!(
                "{}: {error}",
                tr("could not encode TOML configuration", "无法编码 TOML 配置")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Language, parse_locale};

    #[test]
    fn locale_prefixes_select_chinese_and_other_locales_fall_back_to_english() {
        assert_eq!(parse_locale("zh_CN.UTF-8"), Language::Chinese);
        assert_eq!(parse_locale("zh-Hant"), Language::Chinese);
        assert_eq!(parse_locale("en_US.UTF-8"), Language::English);
        assert_eq!(parse_locale("C"), Language::English);
    }
}
