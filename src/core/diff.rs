use crate::core::{config, error::DotError, file, store::Entry};

pub fn show(entry: &Entry) -> Result<(), DotError> {
    let source = std::fs::read_to_string(file::source_path(&entry.source)?)?;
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
