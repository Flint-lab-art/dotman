use crate::core::{config, error::DotError, file, store::Entry};

pub fn show(entry: &Entry) -> Result<(), DotError> {
    let source_path = file::source_path(&entry.source)?;
    if source_path.is_dir() {
        return show_directory(entry, &source_path);
    }
    let source = std::fs::read_to_string(source_path)?;
    let target_path = config::expand(&entry.target)?;
    let target = match std::fs::read_to_string(&target_path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            println!(
                "{}: {}",
                crate::i18n::tr("target does not exist", "目标文件不存在"),
                target_path.display()
            );
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };
    let diff = similar::TextDiff::from_lines(&target, &source);
    for change in diff.iter_all_changes() {
        let sign = match change.tag() {
            similar::ChangeTag::Delete => '-',
            similar::ChangeTag::Insert => '+',
            similar::ChangeTag::Equal => ' ',
        };
        print!("{sign}{change}");
    }
    Ok(())
}

fn show_directory(entry: &Entry, source: &std::path::Path) -> Result<(), DotError> {
    let target = config::expand(&entry.target)?;
    if !target.is_dir() {
        println!(
            "{}: {}",
            crate::i18n::tr("target directory does not exist", "目标目录不存在"),
            target.display()
        );
        return Ok(());
    }
    for item in walkdir::WalkDir::new(source).follow_links(false) {
        let item = item.map_err(|error| DotError::Message(error.to_string()))?;
        if item.file_type().is_symlink() {
            return Err(DotError::Message(format!(
                "{}: {}",
                crate::i18n::tr("symbolic links are not supported", "暂不支持符号链接"),
                item.path().display()
            )));
        }
        if !item.file_type().is_file() {
            continue;
        }
        let relative = item
            .path()
            .strip_prefix(source)
            .map_err(|_| DotError::InvalidPath(item.path().to_path_buf()))?;
        let target_file = target.join(relative);
        let source_text = std::fs::read_to_string(item.path())?;
        let target_text = match std::fs::read_to_string(&target_file) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                println!(
                    "{} {}",
                    crate::i18n::tr("New file:", "新增文件："),
                    relative.display()
                );
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        let diff = similar::TextDiff::from_lines(&target_text, &source_text);
        if diff
            .iter_all_changes()
            .any(|change| change.tag() != similar::ChangeTag::Equal)
        {
            println!(
                "\n{} {}",
                crate::i18n::tr("File:", "文件："),
                relative.display()
            );
            for change in diff.iter_all_changes() {
                let sign = match change.tag() {
                    similar::ChangeTag::Delete => '-',
                    similar::ChangeTag::Insert => '+',
                    similar::ChangeTag::Equal => ' ',
                };
                print!("{sign}{change}");
            }
        }
    }
    Ok(())
}
