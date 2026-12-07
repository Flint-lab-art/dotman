use std::process::Command;

use crate::core::error::DotError;

pub fn edit(path: &std::path::Path) -> Result<(), DotError> {
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".into());
    let status = Command::new(editor).arg(path).status()?;
    if !status.success() {
        return Err(DotError::Message(format!(
            "{}: {status}",
            crate::i18n::tr("editor exited with an error", "编辑器异常退出")
        )));
    }
    Ok(())
}
