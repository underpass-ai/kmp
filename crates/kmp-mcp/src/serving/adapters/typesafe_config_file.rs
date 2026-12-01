//! Reading a store's `typesafe.json`, for every consumer of its opt-in: the
//! judgement model and `doctor`'s model check alike.

use std::path::Path;

use super::jev_opt_in::JevOptIn;
use super::typesafe_config::TypeSafeConfig;

/// The file beside the store that opts it into Jev.
const FILE: &str = "typesafe.json";
/// The most the file may hold.
const MAX_BYTES: usize = 8192;

/// The store's validated opt-in, `None` without `typesafe.json`.
pub(super) fn read_opt_in(data_dir: &Path) -> Result<Option<JevOptIn>, String> {
    read_config(data_dir)?
        .map(|config| config.validate())
        .transpose()
}

fn read_config(data_dir: &Path) -> Result<Option<TypeSafeConfig>, String> {
    let bytes = match std::fs::read(data_dir.join(FILE)) {
        Ok(bytes) if bytes.len() <= MAX_BYTES => bytes,
        Ok(_) => return Err("TypeSafe configuration exceeds 8192 bytes".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("cannot read TypeSafe configuration".into()),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        // serde names the field that is missing or of the wrong type; the
        // file holds no secret, so its words are safe to repeat.
        .map_err(|error| format!("invalid TypeSafe configuration: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_file_is_no_opt_in_and_a_bad_file_says_why_in_the_same_words() {
        let dir = tempfile::tempdir().expect("store");
        assert!(read_opt_in(dir.path()).expect("no file").is_none());
        std::fs::write(dir.path().join(FILE), "x".repeat(MAX_BYTES + 1)).expect("write");
        assert_eq!(
            read_opt_in(dir.path()).expect_err("too large"),
            "TypeSafe configuration exceeds 8192 bytes"
        );
        std::fs::write(dir.path().join(FILE), r#"{"model":"jev-1.14.0"}"#).expect("write");
        let error = read_opt_in(dir.path()).expect_err("incomplete");
        assert!(
            error.starts_with("invalid TypeSafe configuration: missing field `endpoint`"),
            "{error}"
        );
        std::fs::write(
            dir.path().join(FILE),
            r#"{"provider":"openrouter","endpoint":"https://openrouter.ai/api/v1/systemone","model":"jev-1.14","timeout_ms":20000}"#,
        )
        .expect("write");
        let opt_in = read_opt_in(dir.path()).expect("valid").expect("opted in");
        assert_eq!(opt_in.pin().as_str(), "jev-1.14");
    }
}
