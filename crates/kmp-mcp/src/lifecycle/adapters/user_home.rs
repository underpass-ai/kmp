use std::ffi::OsString;
use std::path::PathBuf;

/// The user's home: `HOME`, else `USERPROFILE`, which is the one a Windows
/// PowerShell or `cmd` session has. Blank is unset.
pub(crate) fn user_home() -> Option<PathBuf> {
    user_home_from(|name| std::env::var_os(name))
}

fn user_home_from(read: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    ["HOME", "USERPROFILE"]
        .into_iter()
        .filter_map(read)
        .find(|value| !value.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(pairs: &[(&str, &str)]) -> Option<PathBuf> {
        user_home_from(|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        })
    }

    #[test]
    fn a_windows_session_without_home_uses_its_user_profile() {
        assert_eq!(
            home(&[("USERPROFILE", r"C:\Users\reader")]),
            Some(PathBuf::from(r"C:\Users\reader"))
        );
        assert_eq!(
            home(&[("HOME", ""), ("USERPROFILE", r"C:\Users\reader")]),
            Some(PathBuf::from(r"C:\Users\reader"))
        );
    }

    #[test]
    fn home_wins_when_both_are_set_and_neither_is_no_home() {
        assert_eq!(
            home(&[("HOME", "/home/reader"), ("USERPROFILE", r"C:\Users\x")]),
            Some(PathBuf::from("/home/reader"))
        );
        assert_eq!(home(&[]), None);
    }
}
