use super::release_version::ReleaseVersion;

/// The platform one released engine is built for.
///
/// This is the whole list of engines a release publishes for `setup` and
/// `update`; `.github/workflows/release.yml` builds exactly these.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EngineTarget {
    triple: &'static str,
    extension: &'static str,
}

impl EngineTarget {
    /// The target for `std::env::consts::OS` and `ARCH`, or none when no
    /// release publishes an engine for that platform.
    pub fn for_platform(os: &str, arch: &str) -> Option<Self> {
        let (triple, extension) = match (os, arch) {
            ("linux", "x86_64") => ("x86_64-unknown-linux-gnu", ""),
            ("linux", "aarch64") => ("aarch64-unknown-linux-gnu", ""),
            ("macos", "aarch64") => ("aarch64-apple-darwin", ""),
            ("macos", "x86_64") => ("x86_64-apple-darwin", ""),
            ("windows", "x86_64") => ("x86_64-pc-windows-msvc", ".exe"),
            _ => return None,
        };
        Some(Self { triple, extension })
    }

    /// The name of the release asset that carries this engine.
    pub fn asset_name(self, version: &ReleaseVersion) -> String {
        format!(
            "kmp-mcp-v{}-{}{}",
            version.engine_version(),
            self.triple,
            self.extension
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_published_platform_names_its_release_asset() {
        let version = ReleaseVersion::parse("1.2.0").expect("version");
        for (os, arch, asset) in [
            ("linux", "x86_64", "kmp-mcp-v1.2.0-x86_64-unknown-linux-gnu"),
            (
                "linux",
                "aarch64",
                "kmp-mcp-v1.2.0-aarch64-unknown-linux-gnu",
            ),
            ("macos", "aarch64", "kmp-mcp-v1.2.0-aarch64-apple-darwin"),
            ("macos", "x86_64", "kmp-mcp-v1.2.0-x86_64-apple-darwin"),
            (
                "windows",
                "x86_64",
                "kmp-mcp-v1.2.0-x86_64-pc-windows-msvc.exe",
            ),
        ] {
            let target = EngineTarget::for_platform(os, arch).expect("published platform");
            assert_eq!(target.asset_name(&version), asset);
        }
    }

    #[test]
    fn a_platform_without_a_published_engine_has_no_target() {
        assert_eq!(EngineTarget::for_platform("windows", "aarch64"), None);
        assert_eq!(EngineTarget::for_platform("freebsd", "x86_64"), None);
    }
}
