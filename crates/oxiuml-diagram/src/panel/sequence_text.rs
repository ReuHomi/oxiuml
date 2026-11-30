use std::borrow::Cow;

fn guard_spaces(line: &str) -> (bool, bool) {
    let setting = line.split_once('=').is_some_and(|(key, _)| {
        let mut chars = key.bytes();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
    });
    let prefix = setting || line.starts_with("//") || line.starts_with("--");
    let suffix = !prefix
        && line.len() > 2
        && ['_', '*', '/']
            .into_iter()
            .any(|m| line.starts_with(m) && line.ends_with(m));
    (prefix, suffix)
}

pub(crate) fn metric_line(line: &str) -> Cow<'_, str> {
    match guard_spaces(line) {
        (true, _) => Cow::Owned(format!(" {line}")),
        (_, true) => Cow::Owned(format!("{line} ")),
        _ => Cow::Borrowed(line),
    }
}

#[cfg(feature = "umlet-text")]
pub(crate) fn legacy_line(line: &str) -> String {
    metric_line(line)
        .replace("<<", "\\<<")
        .replace(">>", "\\>>")
}
